//! The sign-ins people started and have not finished reading, at most one per person. A device-code sign-in waits for its person to
//! enter the code, then seals the sign-in into their connection; the task that waits belongs to its entry and stops when the entry
//! goes: when the person cancels, when they start another sign-in, once it can no longer be read, or when the server stops. A
//! browser sign-in waits for its person to paste back where the provider's page sent them, which finishes it.

use std::{
  collections::HashMap,
  error::Error as StdError,
  result::Result as StdResult,
  sync::{Arc, Mutex, MutexGuard, PoisonError},
  time::{Duration, Instant},
};

use pairidaezad_engine::{Error as EngineError, Identity, PendingSignIn, SignIn};
use protocol::{ModelSignIn, ModelSignInState, StartModelSignIn};
use tokio::{
  sync::{oneshot, watch},
  task::JoinHandle,
  time::timeout,
};
use uuid::Uuid;

use crate::{Result, api::Engine};

/// How long a sign-in waits for its person to enter the code or paste the redirect address.
const WAIT: Duration = Duration::from_secs(15 * 60);

/// How long a sign-in is kept from its start: while it waits, then five minutes more to be read once it can no longer finish.
const KEPT: Duration = Duration::from_secs(20 * 60);

/// What the person reads of every sign-in that did not finish.
const FAILED: &str = "The sign-in did not finish. Try again.";

/// The sign-ins in flight, by identifier, at most one per person. Clones share them.
#[derive(Clone, Debug, Default)]
pub(crate) struct SignIns(Arc<Mutex<HashMap<String, Pending>>>);

/// A sign-in in flight: whose it is, when it started, and how it finishes.
#[derive(Debug)]
struct Pending {
  owner: Identity,
  /// When it started.
  started: Instant,
  flow: Flow,
}

/// How a sign-in in flight finishes.
#[derive(Debug)]
enum Flow {
  /// A device-code sign-in: where it is, and the task that waits for the person, then saves the sign-in.
  Device {
    state: watch::Receiver<ModelSignInState>,
    task: JoinHandle<()>,
  },
  /// A browser sign-in: the connection it saves, where it is, and what finishing it needs while it waits for the pasted value;
  /// `None` once a pasted value is being exchanged or it ended. The task that exchanges a pasted value and saves the sign-in
  /// belongs to the entry, so a request that stops waiting for it leaves it to finish.
  Browser {
    start: StartModelSignIn,
    state: ModelSignInState,
    waiting: Option<PendingSignIn>,
    task: Option<JoinHandle<()>>,
  },
}

impl Drop for Pending {
  fn drop(&mut self) {
    match &self.flow {
      Flow::Device { task, .. } | Flow::Browser { task: Some(task), .. } => task.abort(),
      Flow::Browser { task: None, .. } => {}
    }
  }
}

impl Pending {
  /// Where it is.
  fn state(&self) -> ModelSignInState {
    match &self.flow {
      Flow::Device { state, .. } => state.borrow().clone(),
      Flow::Browser { state, .. } if *state == ModelSignInState::Pending && self.started.elapsed() >= WAIT => Self::failed(),
      Flow::Browser { state, .. } => state.clone(),
    }
  }

  /// What the person reads of a sign-in that did not finish.
  fn failed() -> ModelSignInState {
    ModelSignInState::Error { error: FAILED.to_owned() }
  }
}

impl SignIns {
  /// The sign-ins in flight, without those that can no longer be read.
  fn pending(&self) -> MutexGuard<'_, HashMap<String, Pending>> {
    let mut pending = self.0.lock().unwrap_or_else(PoisonError::into_inner);
    pending.retain(|_, sign_in| sign_in.started.elapsed() < KEPT);
    pending
  }

  /// Starts signing `caller` in as `start` asks, ending the sign-in they had in flight before the provider is asked: answers the
  /// device code once the provider gave it, or the provider's page.
  ///
  /// # Errors
  /// Returns a sign-in error when the provider gives no code.
  pub(crate) async fn start(&self, engine: &Engine, caller: Identity, start: StartModelSignIn) -> Result<ModelSignIn> {
    self.pending().retain(|_, sign_in| sign_in.owner != caller);
    let started = engine.start_sign_in(&start).await?;
    let id = Uuid::now_v7().to_string();
    let owner = caller.clone();
    let (answer, flow) = match started {
      SignIn::Device(device) => {
        let answer = ModelSignIn::DeviceCode {
          id: id.clone(),
          provider: start.provider,
          verification_uri: device.verification_uri,
          user_code: device.user_code,
          expires_in_seconds: WAIT.as_secs(),
        };
        let (report, state) = watch::channel(ModelSignInState::Pending);
        let credentials = engine.credentials.clone();
        let signed_in = device.signed_in;
        let task = tokio::spawn(async move {
          let ended = match timeout(WAIT, signed_in).await {
            Ok(Ok(credential)) => match credentials.save_sign_in(&caller, &start, credential).await {
              Ok(()) => ModelSignInState::Ready,
              Err(error) => {
                tracing::error!(error = &error as &(dyn StdError + 'static), "saving a sign-in failed");
                Pending::failed()
              }
            },
            Ok(Err(error)) => {
              tracing::warn!(error = &error as &(dyn StdError + 'static), "a sign-in did not finish");
              Pending::failed()
            }
            Err(_expired) => Pending::failed(),
          };
          report.send_replace(ended);
        });
        (answer, Flow::Device { state, task })
      }
      SignIn::Browser(browser) => {
        let answer = ModelSignIn::RedirectUrl {
          id: id.clone(),
          provider: start.provider,
          authorize_url: browser.authorize_url,
          expires_in_seconds: WAIT.as_secs(),
        };
        let flow = Flow::Browser {
          start,
          state: ModelSignInState::Pending,
          waiting: Some(browser.pending),
          task: None,
        };
        (answer, flow)
      }
    };
    let mut pending = self.pending();
    // Another start by the same person may have finished while this one waited for the provider.
    pending.retain(|_, sign_in| sign_in.owner != owner);
    pending.insert(
      id,
      Pending {
        owner,
        started: Instant::now(),
        flow,
      },
    );
    Ok(answer)
  }

  /// Finishes `caller`'s browser sign-in `id` with the value they `pasted`, saving their connection. A value the person must paste
  /// again leaves the sign-in waiting; the provider's refusal ends it. The exchange and save run in a task the sign-in owns, so they
  /// complete, and the sign-in reads how they ended, even when this request is dropped.
  ///
  /// # Errors
  /// Returns not found for a sign-in that is not theirs, no longer kept, not a browser sign-in or no longer waiting; a no-code or
  /// another-state error for a value to paste again; a sign-in error when the provider refused; or the errors of saving.
  pub(crate) async fn finish(&self, engine: &Engine, caller: &Identity, id: &str, pasted: &str) -> Result<()> {
    let (answer, finished) = oneshot::channel();
    {
      let mut pending = self.pending();
      let Some(sign_in) = pending
        .get_mut(id)
        .filter(|sign_in| sign_in.owner == *caller && sign_in.started.elapsed() < WAIT)
      else {
        return Err(EngineError::NotFound.into());
      };
      let Flow::Browser { start, waiting, task, .. } = &mut sign_in.flow else {
        return Err(EngineError::NotFound.into());
      };
      // Taken while the code is exchanged, so a second paste meanwhile finds nothing waiting.
      let Some(waiting) = waiting.take() else {
        return Err(EngineError::NotFound.into());
      };
      let (sign_ins, engine, caller, start, id, pasted) = (
        self.clone(),
        engine.clone(),
        caller.clone(),
        start.clone(),
        id.to_owned(),
        pasted.to_owned(),
      );
      // The task waits for this lock before it reads its entry, so its handle is stored first.
      *task = Some(tokio::spawn(async move {
        let finished = engine.finish_sign_in(&caller, &start, &waiting, &pasted).await;
        sign_ins.finished(&id, waiting, &finished);
        // Nobody waits for the answer once the request was dropped.
        let _ = answer.send(finished);
      }))
    };
    // The task ends without answering only when the sign-in went meanwhile: cancelled, replaced or no longer kept.
    finished.await.unwrap_or(Err(EngineError::NotFound)).map_err(Into::into)
  }

  /// Records how the exchange of sign-in `id`'s pasted value ended: signed in, waiting again with `waiting` for a value to paste
  /// again, or failed.
  fn finished(&self, id: &str, waiting: PendingSignIn, finished: &StdResult<(), EngineError>) {
    let mut pending = self.pending();
    let Some(Pending {
      flow: Flow::Browser { state, waiting: kept, .. },
      ..
    }) = pending.get_mut(id)
    else {
      return;
    };
    match finished {
      Ok(()) => *state = ModelSignInState::Ready,
      Err(EngineError::NoSignInCode | EngineError::SignInState) => *kept = Some(waiting),
      Err(error) => {
        tracing::warn!(error = error as &(dyn StdError + 'static), "a sign-in did not finish");
        *state = Pending::failed();
      }
    }
  }

  /// Where `caller`'s sign-in `id` is; `None` for a sign-in that is not theirs or is no longer kept.
  pub(crate) fn state(&self, caller: &Identity, id: &str) -> Option<ModelSignInState> {
    self
      .pending()
      .get(id)
      .filter(|sign_in| sign_in.owner == *caller)
      .map(Pending::state)
  }

  /// Ends `caller`'s sign-in `id`, whatever it reached; answers whether they had it.
  pub(crate) fn cancel(&self, caller: &Identity, id: &str) -> bool {
    let mut pending = self.pending();
    let theirs = pending.get(id).is_some_and(|sign_in| sign_in.owner == *caller);
    if theirs {
      pending.remove(id);
    }
    theirs
  }
}
