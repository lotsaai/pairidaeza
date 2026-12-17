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

const WAIT: Duration = Duration::from_secs(15 * 60);

const KEPT: Duration = Duration::from_secs(20 * 60);

const FAILED: &str = "The sign-in did not finish. Try again.";

#[derive(Clone, Debug, Default)]
pub(crate) struct SignIns(Arc<Mutex<HashMap<String, Pending>>>);

#[derive(Debug)]
struct Pending {
  owner: Identity,
  started: Instant,
  flow: Flow,
}

#[derive(Debug)]
enum Flow {
  Device {
    state: watch::Receiver<ModelSignInState>,
    task: JoinHandle<()>,
  },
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
  fn state(&self) -> ModelSignInState {
    match &self.flow {
      Flow::Device { state, .. } => state.borrow().clone(),
      Flow::Browser { state, .. } if *state == ModelSignInState::Pending && self.started.elapsed() >= WAIT => Self::failed(),
      Flow::Browser { state, .. } => state.clone(),
    }
  }

  fn failed() -> ModelSignInState {
    ModelSignInState::Error { error: FAILED.to_owned() }
  }
}

impl SignIns {
  fn pending(&self) -> MutexGuard<'_, HashMap<String, Pending>> {
    let mut pending = self.0.lock().unwrap_or_else(PoisonError::into_inner);
    pending.retain(|_, sign_in| sign_in.started.elapsed() < KEPT);
    pending
  }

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
      *task = Some(tokio::spawn(async move {
        let finished = engine.finish_sign_in(&caller, &start, &waiting, &pasted).await;
        sign_ins.finished(&id, waiting, &finished);
        let _ = answer.send(finished);
      }))
    };
    match finished.await {
      Ok(finished) => finished.map_err(Into::into),
      Err(_aborted) => Err(EngineError::NotFound.into()),
    }
  }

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

  pub(crate) fn state(&self, caller: &Identity, id: &str) -> Option<ModelSignInState> {
    self
      .pending()
      .get(id)
      .filter(|sign_in| sign_in.owner == *caller)
      .map(Pending::state)
  }

  pub(crate) fn cancel(&self, caller: &Identity, id: &str) -> bool {
    let mut pending = self.pending();
    let theirs = pending.get(id).is_some_and(|sign_in| sign_in.owner == *caller);
    if theirs {
      pending.remove(id);
    }
    theirs
  }
}
