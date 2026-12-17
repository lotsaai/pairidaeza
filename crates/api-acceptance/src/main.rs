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

use crate::recorder::{Api, Scrub, Web};

#[derive(Debug, thiserror::Error)]
enum Error {
  #[error("{method} {path} failed")]
  Request {
    method: Method,
    path: String,
    #[source]
    source: HttpError,
  },
  #[error("{method} {path} answered {status}: {body}")]
  Status {
    method: Method,
    path: String,
    status: u16,
    body: String,
  },
  #[error("{path} answered what the contract does not describe")]
  Decode {
    path: String,
    #[source]
    source: JsonError,
  },
  #[error("{path} sent events that are not UTF-8")]
  Utf8 {
    path: String,
    #[source]
    source: Utf8Error,
  },
  #[error("{path} ended before {waiting_for}")]
  StreamEnded { path: String, waiting_for: &'static str },
  #[error("{path} sent no {waiting_for} within {within:?}; it sent:\n{seen}")]
  NoEvent {
    path: String,
    waiting_for: &'static str,
    within: Duration,
    seen: String,
    #[source]
    source: Elapsed,
  },
  #[error("the API has no {kind} {name:?}")]
  NoSuch { kind: &'static str, name: String },
  #[error("writing {path:?} failed")]
  Write {
    path: PathBuf,
    #[source]
    source: io::Error,
  },
  #[error("encoding the recording of {scenario} failed")]
  Encode {
    scenario: &'static str,
    #[source]
    source: JsonError,
  },
  #[error("the recording of {scenario} still holds the test user's {field}")]
  Leak { scenario: &'static str, field: &'static str },
}

type Result<T, E = Error> = StdResult<T, E>;

#[derive(Debug, Parser)]
struct Args {
  #[arg(long, env = "PAIRIDAEZA_API_URL")]
  api: Url,
  #[arg(long, env = "PAIRIDAEZA_ACCEPTANCE_TOKEN", hide_env_values = true)]
  token: String,
  #[arg(long, env = "PAIRIDAEZA_ACCEPTANCE_WEB_URL")]
  web: Url,
  #[arg(long, env = "PAIRIDAEZA_ACCEPTANCE_WEB_SESSION", hide_env_values = true)]
  web_session: String,
  #[arg(long)]
  seeded: bool,
  #[arg(long, value_name = "DIR")]
  record: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> EyreResult<()> {
  let args = Args::parse();
  if rustls::crypto::aws_lc_rs::default_provider().install_default().is_err() {
    return Err(eyre!("a rustls crypto provider is already installed"));
  }
  let web = Web {
    url: args.web.clone(),
    session: args.web_session.clone(),
  };
  let record = match args.record {
    Some(dir) => Some((
      dir,
      Scrub::read(&mut Api::new(args.api.clone(), args.token.clone(), web.clone())).await?,
    )),
    None => None,
  };
  for scenario in scenarios::all().filter(|s| args.seeded || !s.seeded) {
    let mut api = Api::new(args.api.clone(), args.token.clone(), web.clone());
    (scenario.run)(&mut api)
      .await
      .wrap_err_with(|| format!("scenario {}", scenario.name))?;
    if let Some((dir, scrub)) = &record {
      api.save(dir, scenario.name, scrub)?;
    }
    println!("ok {}", scenario.name);
  }
  Ok(())
}
