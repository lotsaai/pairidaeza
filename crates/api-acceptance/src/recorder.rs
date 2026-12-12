//! The API as a scenario talks to it: each request is sent as the app sends it, checked, and kept as an exchange the browser UI
//! tests replay.

use std::{fs, path::Path, str, time::Duration};

use protocol::ChatEvent;
use reqwest::{
  Client, Method, Response,
  header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, ORIGIN},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use tokio::time::{Instant as Deadline, timeout_at};
use url::Url;

use crate::{Error, Result};

/// A request the app made and what the API answered, as the replay serves it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Exchange {
  /// The request's method.
  method: String,
  /// The request's path and query.
  path: String,
  /// The request's JSON body, when it sent one.
  #[serde(skip_serializing_if = "Option::is_none")]
  request: Option<Value>,
  /// The answer's status.
  status: u16,
  /// The answer's content type.
  content_type: String,
  /// The answer's body; empty for an event stream, whose chunks are its parts.
  body: String,
  /// An event stream's chunks, each with the milliseconds since the chunk before.
  #[serde(skip_serializing_if = "Vec::is_empty")]
  parts: Vec<Part>,
  /// The answer is an event stream the API keeps open.
  #[serde(skip_serializing_if = "is_false")]
  open: bool,
}

/// One chunk of an event stream.
#[derive(Debug, Serialize)]
struct Part {
  /// What the chunk says.
  body: String,
  /// How many writes the scenario had sent when the chunk arrived: the replay sends it only after the app sent as many.
  after: usize,
}

/// What a scenario writes when recorded.
#[derive(Debug, Serialize)]
struct Recording<'a> {
  /// The scenario.
  scenario: &'static str,
  /// Its exchanges, in the order their requests were sent.
  exchanges: &'a [Exchange],
}

fn is_false(value: &bool) -> bool {
  !*value
}

/// An event stream a scenario follows.
#[derive(Debug)]
pub(crate) struct Stream {
  response: Response,
  /// Its request's path.
  path: String,
  /// Its exchange.
  exchange: usize,
  /// The text received that does not make a whole event yet.
  pending: String,
}

/// The run's browser server and a browser session of the test user on it, for what the web app sends there rather than to the API.
#[derive(Debug, Clone)]
pub(crate) struct Web {
  pub(crate) url: Url,
  /// The session cookie's value.
  pub(crate) session: String,
}

/// The API, signed in as the test user, keeping every exchange.
#[derive(Debug)]
pub(crate) struct Api {
  http: Client,
  base: Url,
  token: String,
  web: Web,
  exchanges: Vec<Exchange>,
}

impl Api {
  pub(crate) fn new(base: Url, token: String, web: Web) -> Self {
    Self {
      http: Client::new(),
      base,
      token,
      web,
      exchanges: Vec::new(),
    }
  }

  /// Signs the browser session out on the browser server, as the web app's Sign out does (`signOutSession`, app/src/lib/auth.ts).
  pub(crate) async fn sign_out(&mut self) -> Result<()> {
    let path = "/auth/logout";
    let response = self
      .http
      .post(format!("{}{path}", self.web.url.as_str().trim_end_matches('/')))
      .header(COOKIE, format!("id={}", self.web.session))
      .header(ORIGIN, self.web.url.origin().ascii_serialization())
      .header("x-pairidaeza-request", "1")
      .send()
      .await
      .map_err(|source| Error::Request {
        method: Method::POST,
        path: path.to_owned(),
        source,
      })?;
    let status = response.status().as_u16();
    let content_type = content_type(&response);
    let body = Self::text(Method::POST, path, response).await?;
    if !(200..300).contains(&status) {
      return Err(Error::Status {
        method: Method::POST,
        path: path.to_owned(),
        status,
        body,
      });
    }
    self.exchanges.push(Exchange {
      method: Method::POST.to_string(),
      path: path.to_owned(),
      request: None,
      status,
      content_type,
      body,
      parts: Vec::new(),
      open: false,
    });
    Ok(())
  }

  /// Reads `path` as JSON of the contract's `T`.
  pub(crate) async fn get<T: DeserializeOwned>(&mut self, path: &str) -> Result<T> {
    let body = self.exchange(Method::GET, path, None, None).await?;
    serde_json::from_str(&body).map_err(|source| Error::Decode {
      path: path.to_owned(),
      source,
    })
  }

  /// Sends `request` to `path` as JSON with `method` (a write: POST, PUT, PATCH or DELETE without a body); answers the response body.
  pub(crate) async fn write<B: Serialize>(&mut self, method: Method, path: &str, request: Option<&B>) -> Result<String> {
    let request = Self::json(path, request)?;
    self.exchange(method, path, request, None).await
  }

  /// Sends a write the API must refuse with `status` (409 for one another device's save made stale, 422 for one it will not make);
  /// answers the response body.
  pub(crate) async fn refused_write<B: Serialize>(
    &mut self,
    method: Method,
    path: &str,
    request: Option<&B>,
    status: u16,
  ) -> Result<String> {
    let request = Self::json(path, request)?;
    self.exchange(method, path, request, Some(status)).await
  }

  fn json<B: Serialize>(path: &str, request: Option<&B>) -> Result<Option<Value>> {
    request.map(serde_json::to_value).transpose().map_err(|source| Error::Decode {
      path: path.to_owned(),
      source,
    })
  }

  /// Opens the event stream at `path`.
  pub(crate) async fn follow(&mut self, path: &str) -> Result<Stream> {
    let response = self.send(Method::GET, path, None).await?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
      let body = Self::text(Method::GET, path, response).await?;
      return Err(Error::Status {
        method: Method::GET,
        path: path.to_owned(),
        status,
        body,
      });
    }
    let exchange = self.exchanges.len();
    self.exchanges.push(Exchange {
      method: Method::GET.to_string(),
      path: path.to_owned(),
      request: None,
      status,
      content_type: content_type(&response),
      body: String::new(),
      parts: Vec::new(),
      open: true,
    });
    Ok(Stream {
      response,
      path: path.to_owned(),
      exchange,
      pending: String::new(),
    })
  }

  /// Reads `stream` until an event `wanted` accepts, failing after `within`; keeps every chunk read.
  pub(crate) async fn until(
    &mut self,
    stream: &mut Stream,
    waiting_for: &'static str,
    within: Duration,
    wanted: impl Fn(&ChatEvent) -> bool,
  ) -> Result<()> {
    let deadline = Deadline::now() + within;
    let path = stream.path.clone();
    loop {
      let chunk = timeout_at(deadline, stream.response.chunk())
        .await
        .map_err(|source| Error::NoEvent {
          path: path.clone(),
          waiting_for,
          within,
          source,
        })?
        .map_err(|source| Error::Request {
          method: Method::GET,
          path: path.clone(),
          source,
        })?
        .ok_or_else(|| Error::StreamEnded {
          path: path.clone(),
          waiting_for,
        })?;
      let text = str::from_utf8(&chunk).map_err(|source| Error::Utf8 {
        path: path.clone(),
        source,
      })?;
      let after = self.exchanges.iter().filter(|e| e.method != Method::GET.as_str()).count();
      if let Some(exchange) = self.exchanges.get_mut(stream.exchange) {
        exchange.parts.push(Part {
          body: text.to_owned(),
          after,
        });
      }
      stream.pending.push_str(text);
      while let Some(end) = stream.pending.find("\n\n") {
        let frame: String = stream.pending.drain(..end + 2).collect();
        for data in frame.lines().filter_map(|line| line.strip_prefix("data:")) {
          let event: ChatEvent = serde_json::from_str(data.trim_start()).map_err(|source| Error::Decode {
            path: path.clone(),
            source,
          })?;
          if wanted(&event) {
            return Ok(());
          }
        }
      }
    }
  }

  /// Writes the exchanges to `<dir>/<scenario>.recording.json`.
  pub(crate) fn save(&self, dir: &Path, scenario: &'static str) -> Result<()> {
    let path = dir.join(format!("{scenario}.recording.json"));
    let recording = serde_json::to_string_pretty(&Recording {
      scenario,
      exchanges: &self.exchanges,
    })
    .map_err(|source| Error::Encode { scenario, source })?;
    fs::create_dir_all(dir)
      .and_then(|()| fs::write(&path, recording))
      .map_err(|source| Error::Write { path, source })
  }

  async fn exchange(&mut self, method: Method, path: &str, request: Option<Value>, refused: Option<u16>) -> Result<String> {
    let response = self.send(method.clone(), path, request.as_ref()).await?;
    let status = response.status().as_u16();
    let content_type = content_type(&response);
    let body = Self::text(method.clone(), path, response).await?;
    let expected = refused.map_or((200..300).contains(&status), |refused| status == refused);
    if !expected {
      return Err(Error::Status {
        method,
        path: path.to_owned(),
        status,
        body,
      });
    }
    self.exchanges.push(Exchange {
      method: method.to_string(),
      path: path.to_owned(),
      request,
      status,
      content_type,
      body: body.clone(),
      parts: Vec::new(),
      open: false,
    });
    Ok(body)
  }

  async fn send(&self, method: Method, path: &str, request: Option<&Value>) -> Result<Response> {
    let mut builder = self
      .http
      .request(method.clone(), format!("{}{path}", self.base.as_str().trim_end_matches('/')))
      .header(AUTHORIZATION, format!("Bearer {}", self.token));
    if let Some(request) = request {
      builder = builder.json(request);
    }
    builder.send().await.map_err(|source| Error::Request {
      method,
      path: path.to_owned(),
      source,
    })
  }

  async fn text(method: Method, path: &str, response: Response) -> Result<String> {
    response.text().await.map_err(|source| Error::Request {
      method,
      path: path.to_owned(),
      source,
    })
  }
}

fn content_type(response: &Response) -> String {
  response
    .headers()
    .get(CONTENT_TYPE)
    .and_then(|value| value.to_str().ok())
    .unwrap_or_default()
    .to_owned()
}
