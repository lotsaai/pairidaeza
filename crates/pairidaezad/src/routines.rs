//! Authenticated HTTP access to a bot's routines, running one now, and its history.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{
    Path, Query, State,
    rejection::{JsonRejection, QueryRejection},
  },
  http::StatusCode,
};
use pairidaezad_engine::Identity;
use protocol::{CreateRoutine, Routine, RoutineRun, RoutineRunsQuery, RunRoutine, SaveRoutine};
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for authenticated routine operations.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(list_routines, create_routine))
    .routes(routes!(get_routine, save_routine, delete_routine))
    .routes(routes!(list_routine_runs, run_routine))
}

#[utoipa::path(get, path = "/bots/{id}/routines", operation_id = "listRoutines", tag = "Routines",
  params(("id" = String, Path, description = "Bot identifier")), security(("bearer" = [])),
  description = "The bot's routines, oldest first.",
  responses((status = 200, body = Vec<Routine>), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn list_routines(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
) -> Result<Json<Vec<Routine>>> {
  Ok(Json(api.engine.routines(&Identity::from(claims), &id).await?))
}

#[utoipa::path(post, path = "/bots/{id}/routines", operation_id = "createRoutine", tag = "Routines",
  params(("id" = String, Path, description = "Bot identifier")), security(("bearer" = [])), request_body = CreateRoutine,
  description = "Creates a routine of the bot, replying in the bot's own chat or the group named. The caller becomes its creator.",
  responses((status = 201, body = Routine), (status = 400, body = String, description = "A cron pattern or time zone cannot be read."),
    (status = 401, body = String), (status = 404),
    (status = 422, body = String, description = "The bot has as many active routines as it may."), (status = 500, body = String)))]
async fn create_routine(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<CreateRoutine>, JsonRejection>,
) -> Result<(StatusCode, Json<Routine>)> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  let routine = api.engine.create_routine(&Identity::from(claims), &id, request).await?;
  Ok((StatusCode::CREATED, Json(routine)))
}

#[utoipa::path(get, path = "/routines/{id}", operation_id = "getRoutine", tag = "Routines",
  params(("id" = String, Path, description = "Routine identifier")), security(("bearer" = [])),
  responses((status = 200, body = Routine), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn get_routine(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>, Path(id): Path<String>) -> Result<Json<Routine>> {
  Ok(Json(api.engine.routine(&Identity::from(claims), &id).await?))
}

#[utoipa::path(put, path = "/routines/{id}", operation_id = "saveRoutine", tag = "Routines",
  params(("id" = String, Path, description = "Routine identifier")), security(("bearer" = [])), request_body = SaveRoutine,
  responses((status = 200, body = Routine), (status = 400, body = String, description = "A cron pattern or time zone cannot be read."),
    (status = 401, body = String), (status = 404),
    (status = 409, body = Routine, description = "The routine changed since the revision; the routine as it is now."),
    (status = 422, body = String, description = "Turning it on is refused: the bot has as many active routines as it may, or its \
      creator left the space."),
    (status = 500, body = String)))]
async fn save_routine(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<SaveRoutine>, JsonRejection>,
) -> Result<Json<Routine>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(Json(api.engine.save_routine(&Identity::from(claims), &id, request).await?))
}

#[utoipa::path(delete, path = "/routines/{id}", operation_id = "deleteRoutine", tag = "Routines",
  params(("id" = String, Path, description = "Routine identifier")), security(("bearer" = [])),
  description = "Deletes the routine and stops its run that works or waits. Its past runs keep their history.",
  responses((status = 204), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn delete_routine(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>, Path(id): Path<String>) -> Result<StatusCode> {
  api.engine.delete_routine(&Identity::from(claims), &id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/routines/{id}/runs", operation_id = "runRoutine", tag = "Routines",
  params(("id" = String, Path, description = "Routine identifier")), security(("bearer" = [])), request_body = RunRoutine,
  description = "Runs the routine now, leaving its schedule alone.",
  responses((status = 201, description = "The run was queued."),
    (status = 200, description = "An earlier request queued the run with this identifier; nothing more was queued."),
    (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn run_routine(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<RunRoutine>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  let queued = api.engine.run_routine_now(&Identity::from(claims), &id, &request.id).await?;
  Ok(if queued { StatusCode::CREATED } else { StatusCode::OK })
}

#[utoipa::path(get, path = "/routines/{id}/runs", operation_id = "listRoutineRuns", tag = "Routines",
  params(("id" = String, Path, description = "Routine identifier"), RoutineRunsQuery), security(("bearer" = [])),
  description = "A page of the routine's runs, newest first.",
  responses((status = 200, body = Vec<RoutineRun>), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 500, body = String)))]
async fn list_routine_runs(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  query: StdResult<Query<RoutineRunsQuery>, QueryRejection>,
) -> Result<Json<Vec<RoutineRun>>> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  query.validate()?;
  Ok(Json(api.engine.routine_history(&Identity::from(claims), &id, query).await?))
}
