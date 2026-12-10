//! `api-acceptance`: sends the requests the app's journeys send to a real API and checks what it answers. With `--record` it
//! writes each scenario's exchanges, event streams included, for the browser UI tests to replay.

mod journeys;
mod recorder;
mod scenarios;

use std::{io, path::PathBuf, result::Result as StdResult, str::Utf8Error, time::Duration};

use clap::Parser;
use eyre::{Result as EyreResult, WrapErr, eyre};
use reqwest::{Error as HttpError, Method};
use serde_json::Error as JsonError;
use tokio::time::error::Elapsed;
use url::Url;

use crate::recorder::{Api, Web};

/// What a scenario's run can fail on.
#[derive(Debug, thiserror::Error)]
enum Error {
  /// The request did not reach the API, or its answer could not be read.
  #[error("{method} {path} failed")]
  Request {
    method: Method,
    path: String,
    #[source]
    source: HttpError,
  },
  /// The API refused the request.
  #[error("{method} {path} answered {status}: {body}")]
  Status {
    method: Method,
    path: String,
    status: u16,
    body: String,
  },
  /// The API's answer is not what the contract says.
  #[error("{path} answered what the contract does not describe")]
  Decode {
    path: String,
    #[source]
    source: JsonError,
  },
  /// An event stream sent what is not UTF-8.
  #[error("{path} sent events that are not UTF-8")]
  Utf8 {
    path: String,
    #[source]
    source: Utf8Error,
  },
  /// An event stream ended before the event the scenario waits for.
  #[error("{path} ended before {waiting_for}")]
  StreamEnded { path: String, waiting_for: &'static str },
  /// The event the scenario waits for did not arrive in time.
  #[error("{path} sent no {waiting_for} within {within:?}")]
  NoEvent {
    path: String,
    waiting_for: &'static str,
    within: Duration,
    #[source]
    source: Elapsed,
  },
  /// The API's data lacks what a journey acts on: a seeded bot, chat or document field.
  #[error("the API has no {kind} {name:?}")]
  NoSuch { kind: &'static str, name: String },
  /// A recording could not be written.
  #[error("writing {path:?} failed")]
  Write {
    path: PathBuf,
    #[source]
    source: io::Error,
  },
  /// A recording could not be encoded.
  #[error("encoding the recording of {scenario} failed")]
  Encode {
    scenario: &'static str,
    #[source]
    source: JsonError,
  },
}

/// The crate's result.
type Result<T, E = Error> = StdResult<T, E>;

/// Sends the requests the app's journeys send to a real API and checks what it answers.
#[derive(Debug, Parser)]
struct Args {
  /// The API's base URL.
  #[arg(long, env = "PAIRIDAEZA_API_URL")]
  api: Url,
  /// The signed-in test user's access token.
  #[arg(long, env = "PAIRIDAEZA_ACCEPTANCE_TOKEN", hide_env_values = true)]
  token: String,
  /// The browser server's base URL, for what the web app sends there (sign-out).
  #[arg(long, env = "PAIRIDAEZA_ACCEPTANCE_WEB_URL")]
  web: Url,
  /// A browser session of the test user on the browser server that a scenario may sign out.
  #[arg(long, env = "PAIRIDAEZA_ACCEPTANCE_WEB_SESSION", hide_env_values = true)]
  web_session: String,
  /// Also run the scenarios that need the test seed's data (`.mise/lib/seed-test-api.sql`).
  #[arg(long)]
  seeded: bool,
  /// Write each scenario's exchanges to `<dir>/<scenario>.recording.json`.
  #[arg(long, value_name = "DIR")]
  record: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> EyreResult<()> {
  let args = Args::parse();
  if rustls::crypto::aws_lc_rs::default_provider().install_default().is_err() {
    return Err(eyre!("a rustls crypto provider is already installed"));
  }
  for scenario in scenarios::all().filter(|s| args.seeded || !s.seeded) {
    let web = Web {
      url: args.web.clone(),
      session: args.web_session.clone(),
    };
    let mut api = Api::new(args.api.clone(), args.token.clone(), web);
    (scenario.run)(&mut api)
      .await
      .wrap_err_with(|| format!("scenario {}", scenario.name))?;
    if let Some(dir) = &args.record {
      api.save(dir, scenario.name)?;
    }
    println!("ok {}", scenario.name);
  }
  Ok(())
}
