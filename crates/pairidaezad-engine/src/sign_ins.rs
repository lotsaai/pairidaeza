//! Sign-ins to subscription model providers while they are in flight, held in this process's memory: a device-code sign-in's task
//! that saves the connection once the person entered the code, and a browser sign-in's state and PKCE verifier until the person
//! pastes the redirect address back.

use std::{
  collections::HashMap,
  error::Error as StdError,
  sync::{Arc, Mutex, MutexGuard, PoisonError},
  time::{Duration, Instant},
};

use bot_runtime::{PendingSignIn, Runtime, SignIn};
use protocol::{FinishModelSignIn, ModelSignIn, ModelSignInState, SignInPath, StartModelSignIn};
use tokio::{
  sync::{oneshot, watch},
  task::JoinHandle,
  time::timeout,
};
use uuid::Uuid;
use validator::Validate;

use crate::{Engine, Error, Identity, Result, host::PostgresHost};

/// How long a sign-in waits for the person.
const WAIT: Duration = Duration::from_secs(15 * 60);

/// How long a sign-in is kept, so its end can still be read.
const KEPT: Duration = Duration::from_secs(20 * 60);

const FAILED: &str = "The sign-in did not finish. Try again.";

/// The sign-ins in flight, by identifier.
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

  fn finished(&self, id: &str, waiting: PendingSignIn, finished: &Result<()>) {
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
      Err(Error::NoSignInCode | Error::SignInState) => *kept = Some(waiting),
      Err(error) => {
        tracing::warn!(error = error as &(dyn StdError + 'static), "a sign-in did not finish");
        *state = Pending::failed();
      }
    }
  }
}

impl<R: Runtime<Host = PostgresHost> + Clone> Engine<R> {
  /// Starts signing the caller in to a provider as `start` asks, ending any other sign-in of theirs: answers the device code and
  /// where to enter it, while a task waits for it and then saves the connection `start` names; or the provider's page, whose
  /// redirect address [`Self::finish_sign_in`] takes. The sign-in waits fifteen minutes for the person, and the engine's stop ends
  /// its task.
  ///
  /// # Errors
  /// Returns an invalid request, or a sign-in error when the provider gives no code.
  pub async fn start_sign_in(&self, caller: &Identity, start: StartModelSignIn) -> Result<ModelSignIn> {
    start.validate()?;
    self.sign_ins.pending().retain(|_, sign_in| sign_in.owner != *caller);
    let started = self.runtime.sign_in(start.provider, start.mode()).await?;
    let id = Uuid::now_v7().to_string();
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
        let (credentials, stop, caller, signed_in) = (self.credentials.clone(), self.stop.clone(), caller.clone(), device.signed_in);
        let task = tokio::spawn(async move {
          let saved = async {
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
          };
          tokio::select! {
            // Checked first, so a sign-in the stop already ended never polls the provider.
            biased;
            () = stop.cancelled() => {}
            () = saved => {}
          }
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
    let mut pending = self.sign_ins.pending();
    pending.retain(|_, sign_in| sign_in.owner != *caller);
    pending.insert(
      id,
      Pending {
        owner: caller.clone(),
        started: Instant::now(),
        flow,
      },
    );
    Ok(answer)
  }

  /// Where one of the caller's sign-ins is: waiting, signed in with its connection saved, or failed.
  ///
  /// # Errors
  /// Returns an invalid request for an identifier that is not a UUID, or not found for a sign-in that is not the caller's or no
  /// longer kept.
  pub fn sign_in_state(&self, caller: &Identity, path: &SignInPath) -> Result<ModelSignInState> {
    path.validate()?;
    self
      .sign_ins
      .pending()
      .get(&path.id)
      .filter(|sign_in| sign_in.owner == *caller)
      .map(Pending::state)
      .ok_or(Error::NotFound)
  }

  /// Ends one of the caller's sign-ins; a connection it already saved stays.
  ///
  /// # Errors
  /// Returns an invalid request for an identifier that is not a UUID, or not found for a sign-in that is not the caller's.
  pub fn cancel_sign_in(&self, caller: &Identity, path: &SignInPath) -> Result<()> {
    path.validate()?;
    let mut pending = self.sign_ins.pending();
    if !pending.get(&path.id).is_some_and(|sign_in| sign_in.owner == *caller) {
      return Err(Error::NotFound);
    }
    pending.remove(&path.id);
    Ok(())
  }

  /// Finishes one of the caller's browser sign-ins with what they pasted back from the provider's page, and saves its connection.
  /// It runs to its end even when the caller stops waiting for the answer, unless the engine stops. A value with no code, or with
  /// another sign-in's state, leaves the sign-in waiting for another paste.
  ///
  /// # Errors
  /// Returns an invalid request for an identifier that is not a UUID; not found for a sign-in that is not the caller's, waits no
  /// longer, is not a browser sign-in or is finishing already; a no-code or another-state error for a value to paste again; a
  /// sign-in error when the provider refused; or the errors of saving.
  pub async fn finish_sign_in(&self, caller: &Identity, path: &SignInPath, request: FinishModelSignIn) -> Result<()> {
    path.validate()?;
    let (answer, finished) = oneshot::channel();
    {
      let mut pending = self.sign_ins.pending();
      let Some(sign_in) = pending
        .get_mut(&path.id)
        .filter(|sign_in| sign_in.owner == *caller && sign_in.started.elapsed() < WAIT)
      else {
        return Err(Error::NotFound);
      };
      let Flow::Browser { start, waiting, task, .. } = &mut sign_in.flow else {
        return Err(Error::NotFound);
      };
      let Some(waiting) = waiting.take() else {
        return Err(Error::NotFound);
      };
      let (caller, start, id) = (caller.clone(), start.clone(), path.id.clone());
      let (engine, stop) = (self.clone(), self.stop.clone());
      *task = Some(tokio::spawn(async move {
        let finish = async {
          let finished = match engine.runtime.finish_sign_in(&waiting, &request.pasted).await {
            Ok(credential) => engine.credentials.save_sign_in(&caller, &start, credential).await,
            Err(error) => Err(error.into()),
          };
          engine.sign_ins.finished(&id, waiting, &finished);
          let _unheard = answer.send(finished);
        };
        tokio::select! {
          // Checked first, so a finish asked for after the stop never polls the provider.
          biased;
          () = stop.cancelled() => {}
          () = finish => {}
        }
      }))
    };
    finished.await.unwrap_or(Err(Error::NotFound))
  }
}

#[cfg(test)]
mod tests {
  use serde_json::json;
  use test_context::test_context;
  use url::Url;

  use super::*;
  use crate::test_database::{Database, sign_in};

  // Only what the server does without the provider: the page is built here, and the stop comes before the exchange would call it.
  #[test_context(Database)]
  #[tokio::test]
  async fn a_browser_sign_in_finished_after_the_engine_stopped_saves_nothing(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let engine = &database.engine;
    let start: StartModelSignIn = serde_json::from_value(json!({
      "provider": "claude", "mode": "redirect_url", "credentialId": "019b0a00-0000-7000-8000-000000000501", "label": "Subscription"
    }))
    .expect("start");
    let ModelSignIn::RedirectUrl { id, authorize_url, .. } = engine.start_sign_in(&ada.identity, start).await.expect("started") else {
      panic!("a pasted-redirect sign-in");
    };
    let state = Url::parse(&authorize_url)
      .expect("page")
      .query_pairs()
      .find(|(name, _)| name == "state")
      .expect("state")
      .1
      .into_owned();
    let path = SignInPath { id };

    engine.stopping().cancel();
    let finished = engine
      .finish_sign_in(
        &ada.identity,
        &path,
        FinishModelSignIn {
          pasted: format!("the-code#{state}"),
        },
      )
      .await;

    assert!(
      matches!(finished, Err(Error::NotFound)),
      "the finish ended with the engine: {finished:?}"
    );
    assert_eq!(engine.sign_in_state(&ada.identity, &path).expect("kept"), ModelSignInState::Pending);
    let saved: i64 = database
      .pool
      .get()
      .await
      .expect("connection")
      .query_one("SELECT count(*) FROM model_credentials", &[])
      .await
      .expect("count")
      .get(0);
    assert_eq!(saved, 0, "no connection saved after the stop");
  }
}
