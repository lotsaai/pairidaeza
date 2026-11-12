use super::*;
use axum::{
  body::{Body, to_bytes},
  extract::Query,
  http::{Request, StatusCode},
  routing::get,
};
use std::collections::HashMap;
use test_context::{AsyncTestContext, test_context};
use tower::ServiceExt;

struct TestHttp {
  app: Router,
}

impl AsyncTestContext for TestHttp {
  async fn setup() -> Self {
    let app = Router::new().route(
      "/callback",
      get(|Query(query): Query<HashMap<String, String>>| async move { query.get("code").cloned().unwrap_or_default() }),
    );
    Self {
      app: HttpTelemetry::router(app),
    }
  }
}

#[test_context(TestHttp)]
#[tokio::test]
async fn query_redaction_preserves_callback_parameters(ctx: &mut TestHttp) {
  let request = Request::builder()
    .uri("/callback?code=a%2Bb%26c&state=nonce")
    .body(Body::empty())
    .unwrap();
  let response = ctx.app.clone().oneshot(request).await.unwrap();
  assert_eq!(response.status(), StatusCode::OK);
  assert_eq!(to_bytes(response.into_body(), 1024).await.unwrap(), "a+b&c");
  let request = Request::builder().uri("/missing?code=private").body(Body::empty()).unwrap();
  assert_eq!(ctx.app.clone().oneshot(request).await.unwrap().status(), StatusCode::NOT_FOUND);
}
