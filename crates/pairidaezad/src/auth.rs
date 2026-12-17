use crate::{
  Claims, Result,
  api::{AccessClaims, Api},
};
use axum::{Json, extract::State};
use axum_extra::{
  TypedHeader,
  headers::{Authorization, authorization::Bearer},
};
use pairidaezad_engine::Identity;
use protocol::User;
use utoipa_axum::{router::OpenApiRouter, routes};

pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new().routes(routes!(profile))
}

#[utoipa::path(get, path = "/user", operation_id = "currentUser", tag = "Authentication",
  security(("bearer" = [])),
  responses((status = 200, response = inline(User)), (status = 401, body = String), (status = 502, body = String)))]
async fn profile(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
) -> Result<Json<User>> {
  Ok(Json(api.engine.user(&Identity::from(claims), bearer.token()).await?))
}
