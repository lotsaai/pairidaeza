//! Authenticated HTTP access to durable bot definitions.

use axum::{
  Json,
  extract::{Path, State, rejection::JsonRejection},
  http::StatusCode,
};
use pairidaezad_engine::{Error as EngineError, Identity};
use protocol as wire;
use std::result::Result as StdResult;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for authenticated bot operations.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(list_bots, create_bot))
    .routes(routes!(get_bot, save_bot, delete_bot))
}

#[utoipa::path(get, path = "/bots", operation_id = "listBots", tag = "Bots",
  security(("bearer" = [])),
  responses((status = 200, body = [wire::StoredBot]), (status = 401, body = String), (status = 500, body = String)))]
async fn list_bots(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<wire::StoredBot>>> {
  Ok(Json(api.engine.bots.list(&Identity::from(claims)).await?))
}

#[utoipa::path(post, path = "/bots", operation_id = "createBot", tag = "Bots",
  security(("bearer" = [])), request_body = wire::CreateBot,
  responses((status = 201, response = inline(wire::StoredBot)), (status = 400, body = String), (status = 401, body = String), (status = 500, body = String)))]
async fn create_bot(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<wire::CreateBot>, JsonRejection>,
) -> Result<(StatusCode, Json<wire::StoredBot>)> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.definition.normalize();
  request.validate()?;
  let bot = api.engine.create_bot(&Identity::from(claims), request).await?;
  Ok((StatusCode::CREATED, Json(bot)))
}

#[utoipa::path(get, path = "/bots/{id}", operation_id = "getBot", tag = "Bots",
  params(("id" = String, Path, description = "Bot identifier")), security(("bearer" = [])),
  responses((status = 200, response = inline(wire::StoredBot)), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn get_bot(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
) -> Result<Json<wire::StoredBot>> {
  let bot = api.engine.bots.get(&Identity::from(claims), &id).await?;
  Ok(Json(bot.ok_or(EngineError::NotFound)?))
}

#[utoipa::path(put, path = "/bots/{id}", operation_id = "saveBot", tag = "Bots",
  params(("id" = String, Path, description = "Bot identifier")), security(("bearer" = [])), request_body = wire::SaveBot,
  responses((status = 200, response = inline(wire::StoredBot)), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 409, response = inline(wire::StoredBot)), (status = 500, body = String)))]
async fn save_bot(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<wire::SaveBot>, JsonRejection>,
) -> Result<Json<wire::StoredBot>> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.definition.normalize();
  request.validate()?;
  Ok(Json(api.engine.bots.save(&Identity::from(claims), &id, request).await?))
}

#[utoipa::path(delete, path = "/bots/{id}", operation_id = "deleteBot", tag = "Bots",
  params(("id" = String, Path, description = "Bot identifier")), security(("bearer" = [])),
  responses((status = 204), (status = 401, body = String), (status = 404), (status = 409, body = String), (status = 500, body = String)))]
async fn delete_bot(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>, Path(id): Path<String>) -> Result<StatusCode> {
  api.engine.delete_bot(&Identity::from(claims), &id).await?;
  Ok(StatusCode::NO_CONTENT)
}
