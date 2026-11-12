use std::time::Instant;

use axum::{
  Router,
  extract::{MatchedPath, Request, State},
  http::Uri,
  middleware::{self, Next},
  response::Response,
};
use axum_tracing_opentelemetry::middleware::{OtelAxumLayer, OtelInResponseLayer};
use opentelemetry::{KeyValue, metrics::Histogram};

#[derive(Clone)]
struct RequestUri(Uri);

/// Shared server tracing, response context and route-scoped request duration metrics.
#[derive(Clone)]
pub struct HttpTelemetry {
  duration: Histogram<f64>,
}

impl HttpTelemetry {
  /// Instruments a composed router, including authentication failures and fallbacks.
  #[must_use]
  pub fn router(router: Router) -> Router {
    let duration = opentelemetry::global::meter("pairidaeza.http")
      .f64_histogram("http.server.request.duration")
      .with_unit("s")
      .with_description("HTTP server request duration")
      .with_boundaries(vec![
        0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
      ])
      .build();
    router
      .layer(middleware::from_fn_with_state(Self { duration }, Self::observe))
      .layer(OtelInResponseLayer)
      .layer(OtelAxumLayer::default())
      .layer(middleware::from_fn(Self::redact_query))
  }

  /// Propagates the active request trace to an outbound HTTP request.
  pub fn inject_context(headers: &mut axum::http::HeaderMap) {
    use axum_tracing_opentelemetry::tracing_opentelemetry_instrumentation_sdk as sdk;
    sdk::http::inject_context(&sdk::find_current_context(), headers);
  }

  async fn redact_query(mut request: Request, next: Next) -> Response {
    if request.uri().query().is_some() {
      let original = request.uri().clone();
      // The SDK records url.query; OAuth codes and other query values must never enter telemetry.
      *request.uri_mut() = original.path().parse().expect("an existing URI path is valid");
      request.extensions_mut().insert(RequestUri(original));
    }
    next.run(request).await
  }

  async fn observe(State(this): State<Self>, mut request: Request, next: Next) -> Response {
    if let Some(RequestUri(original)) = request.extensions_mut().remove::<RequestUri>() {
      *request.uri_mut() = original;
    }
    let method = match *request.method() {
      axum::http::Method::GET => "GET",
      axum::http::Method::POST => "POST",
      axum::http::Method::PUT => "PUT",
      axum::http::Method::PATCH => "PATCH",
      axum::http::Method::DELETE => "DELETE",
      axum::http::Method::HEAD => "HEAD",
      axum::http::Method::OPTIONS => "OPTIONS",
      axum::http::Method::CONNECT => "CONNECT",
      axum::http::Method::TRACE => "TRACE",
      _ => "_OTHER",
    };
    let route = request.extensions().get::<MatchedPath>().map_or("", MatchedPath::as_str).to_owned();
    let started = Instant::now();
    let response = next.run(request).await;
    let status = i64::from(response.status().as_u16());
    this.duration.record(
      started.elapsed().as_secs_f64(),
      &[
        KeyValue::new("http.request.method", method),
        KeyValue::new("http.route", route),
        KeyValue::new("http.response.status_code", status),
      ],
    );
    tracing::info!(http.response.status_code = status, "http_request_completed");
    response
  }
}

#[cfg(test)]
mod tests;
