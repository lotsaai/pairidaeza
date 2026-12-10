//! Development only (`dev:web`): the pages and their live-update WebSocket come from the NSH dev server. Every path this server does
//! not answer itself goes there with the browser's own `Host` and `Origin`, which that server checks, and its answer streams back.

use axum::{
  Router,
  body::Body,
  extract::{Request, State},
  http::{HeaderMap, StatusCode, Uri, header},
  response::Response,
};
use hyper::upgrade;
use hyper_util::{
  client::legacy::{Client, connect::HttpConnector},
  rt::{TokioExecutor, TokioIo},
};
use tokio::io::copy_bidirectional;

use crate::security;

#[derive(Clone)]
struct DevServer {
  client: Client<HttpConnector, Body>,
  origin: String,
}

/// The routes that send what this server does not answer to the dev server at `server`.
pub(crate) fn pages(server: &str) -> eyre::Result<Router> {
  let origin = security::web_origin(server).ok_or_else(|| eyre::eyre!("invalid development server address"))?;
  let dev = DevServer {
    client: Client::builder(TokioExecutor::new()).build_http(),
    origin: origin.origin().ascii_serialization(),
  };
  Ok(Router::new().fallback(forward).with_state(dev))
}

async fn forward(State(dev): State<DevServer>, mut request: Request) -> Result<Response, StatusCode> {
  let upgrading = request.headers().contains_key(header::UPGRADE);
  if !upgrading {
    end_to_end(request.headers_mut());
  }
  let browser = upgrading.then(|| upgrade::on(&mut request));
  let target = format!("{}{}", dev.origin, request.uri().path_and_query().map_or("/", |path| path.as_str()));
  *request.uri_mut() = Uri::try_from(target).map_err(|error| {
    tracing::error!(%error, "a path does not make an address on the development server");
    StatusCode::BAD_GATEWAY
  })?;
  let mut response = dev.client.request(request).await.map_err(|error| {
    tracing::warn!(%error, "the development server did not answer");
    StatusCode::BAD_GATEWAY
  })?;
  match browser {
    Some(browser) if response.status() == StatusCode::SWITCHING_PROTOCOLS => {
      let server = upgrade::on(&mut response);
      // The joined connection belongs to the page and the dev server: it ends when either closes it.
      tokio::spawn(async move {
        match tokio::try_join!(browser, server) {
          Ok((browser, server)) => {
            if let Err(error) = copy_bidirectional(&mut TokioIo::new(browser), &mut TokioIo::new(server)).await {
              tracing::debug!(%error, "a development WebSocket closed");
            }
          }
          Err(error) => tracing::warn!(%error, "a development WebSocket could not be joined"),
        }
      });
    }
    _ => end_to_end(response.headers_mut()),
  }
  Ok(response.map(Body::new))
}

/// Takes out the headers that belong to one connection, which are not forwarded.
fn end_to_end(headers: &mut HeaderMap) {
  for name in [
    header::CONNECTION,
    header::PROXY_AUTHENTICATE,
    header::PROXY_AUTHORIZATION,
    header::TE,
    header::TRAILER,
    header::TRANSFER_ENCODING,
    header::UPGRADE,
  ] {
    headers.remove(name);
  }
  headers.remove("keep-alive");
}
