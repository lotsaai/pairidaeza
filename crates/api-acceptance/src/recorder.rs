use std::{fs, path::Path, str, time::Duration};

use protocol::{ChatEvent, SpaceChange, User};
use reqwest::{
  Client, Method, Response,
  header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, ORIGIN},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use tokio::time::{Instant as Deadline, timeout_at};
use url::Url;

use crate::{Error, Result};

const RECORDED_ID: &str = "https://issuer.example|recorded-subject";
const RECORDED_EMAIL: &str = "recorded.user@example.com";
const RECORDED_NAME: &str = "Recorded User";
const RECORDED_USERNAME: &str = "recorded.user";
const RECORDED_GIVEN_NAME: &str = "Recorded";
const RECORDED_FAMILY_NAME: &str = "User";
const RECORDED_PICTURE: &str = "https://example.com/recorded-user.png";

#[derive(Debug, Deserialize)]
struct Bootstrap {
  user: User,
}

#[derive(Debug)]
pub(crate) struct Scrub {
  pairs: Vec<(String, &'static str, Option<&'static str>)>,
}

impl Scrub {
  pub(crate) async fn read(api: &mut Api) -> Result<Self> {
    let Bootstrap { user } = api.get("/api/v1/data/bootstrap").await?;
    let named = [
      (Some(user.id), RECORDED_ID, Some("id")),
      (Some(user.email), RECORDED_EMAIL, Some("email")),
      (Some(user.name), RECORDED_NAME, Some("name")),
      (user.family_name, RECORDED_FAMILY_NAME, Some("family name")),
      (user.username, RECORDED_USERNAME, Some("username")),
      (user.given_name, RECORDED_GIVEN_NAME, None),
      (user.picture, RECORDED_PICTURE, None),
    ];
    let pairs = named
      .into_iter()
      .filter_map(|(real, fake, field)| real.map(|real| (real, fake, field)))
      .collect();
    Ok(Self { pairs })
  }

  fn text(&self, text: &str) -> String {
    self.pairs.iter().fold(text.to_owned(), |text, (real, fake, field)| match field {
      Some(_) => text.replace(real.as_str(), fake),
      None => text.replace(&format!("\"{real}\""), &format!("\"{fake}\"")),
    })
  }

  fn value(&self, value: &Value) -> Value {
    match value {
      Value::String(text) => Value::String(self.pairs.iter().fold(text.clone(), |text, (real, fake, field)| match field {
        Some(_) => text.replace(real.as_str(), fake),
        None if text == *real => (*fake).to_owned(),
        None => text,
      })),
      Value::Array(items) => Value::Array(items.iter().map(|item| self.value(item)).collect()),
      Value::Object(fields) => Value::Object(fields.iter().map(|(key, field)| (key.clone(), self.value(field))).collect()),
      other => other.clone(),
    }
  }

  fn exchange(&self, exchange: &Exchange) -> Exchange {
    Exchange {
      method: exchange.method.clone(),
      path: exchange.path.clone(),
      request: exchange.request.as_ref().map(|request| self.value(request)),
      status: exchange.status,
      content_type: exchange.content_type.clone(),
      body: self.text(&exchange.body),
      parts: exchange
        .parts
        .iter()
        .map(|part| Part {
          body: self.text(&part.body),
          after: part.after,
        })
        .collect(),
      open: exchange.open,
    }
  }

  fn leaked(&self, recording: &str) -> Option<&'static str> {
    self
      .pairs
      .iter()
      .find_map(|(real, _, field)| field.filter(|_| recording.contains(real.as_str())))
  }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Exchange {
  method: String,
  path: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  request: Option<Value>,
  status: u16,
  content_type: String,
  body: String,
  #[serde(skip_serializing_if = "Vec::is_empty")]
  parts: Vec<Part>,
  #[serde(skip_serializing_if = "is_false")]
  open: bool,
}

#[derive(Debug, Serialize)]
struct Part {
  body: String,
  after: usize,
}

#[derive(Debug, Serialize)]
struct Recording<'a> {
  scenario: &'static str,
  exchanges: &'a [Exchange],
}

fn is_false(value: &bool) -> bool {
  !*value
}

#[derive(Debug)]
pub(crate) struct Stream {
  response: Response,
  path: String,
  exchange: usize,
  pending: String,
}

#[derive(Debug, Clone)]
pub(crate) struct Web {
  pub(crate) url: Url,
  pub(crate) session: String,
}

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

  pub(crate) async fn get<T: DeserializeOwned>(&mut self, path: &str) -> Result<T> {
    let body = self.exchange(Method::GET, path, None, None).await?;
    serde_json::from_str(&body).map_err(|source| Error::Decode {
      path: path.to_owned(),
      source,
    })
  }

  pub(crate) async fn write<B: Serialize>(&mut self, method: Method, path: &str, request: Option<&B>) -> Result<String> {
    let request = Self::json(path, request)?;
    self.exchange(method, path, request, None).await
  }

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

  pub(crate) async fn until(
    &mut self,
    stream: &mut Stream,
    waiting_for: &'static str,
    within: Duration,
    wanted: impl Fn(&ChatEvent) -> bool,
  ) -> Result<()> {
    self.until_frame(stream, waiting_for, within, wanted).await
  }

  pub(crate) async fn until_change(&mut self, stream: &mut Stream, waiting_for: &'static str, within: Duration) -> Result<()> {
    self.until_frame(stream, waiting_for, within, |_: &SpaceChange| true).await
  }

  async fn until_frame<T: DeserializeOwned>(
    &mut self,
    stream: &mut Stream,
    waiting_for: &'static str,
    within: Duration,
    wanted: impl Fn(&T) -> bool,
  ) -> Result<()> {
    let deadline = Deadline::now() + within;
    let path = stream.path.clone();
    loop {
      while let Some(end) = stream.pending.find("\n\n") {
        let frame: String = stream.pending.drain(..end + 2).collect();
        for data in frame.lines().filter_map(|line| line.strip_prefix("data:")) {
          let event: T = serde_json::from_str(data.trim_start()).map_err(|source| Error::Decode {
            path: path.clone(),
            source,
          })?;
          if wanted(&event) {
            return Ok(());
          }
        }
      }
      let chunk = match timeout_at(deadline, stream.response.chunk()).await {
        Ok(chunk) => chunk,
        Err(source) => {
          let seen = self
            .exchanges
            .get(stream.exchange)
            .map(|exchange| exchange.parts.iter().map(|part| part.body.as_str()).collect())
            .unwrap_or_default();
          return Err(Error::NoEvent {
            path: path.clone(),
            waiting_for,
            within,
            seen,
            source,
          });
        }
      }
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
    }
  }

  pub(crate) fn save(&self, dir: &Path, scenario: &'static str, scrub: &Scrub) -> Result<()> {
    let path = dir.join(format!("{scenario}.recording.json"));
    let exchanges: Vec<Exchange> = self.exchanges.iter().map(|exchange| scrub.exchange(exchange)).collect();
    let recording = serde_json::to_string_pretty(&Recording {
      scenario,
      exchanges: &exchanges,
    })
    .map_err(|source| Error::Encode { scenario, source })?;
    if let Some(field) = scrub.leaked(&recording) {
      return Err(Error::Leak { scenario, field });
    }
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
