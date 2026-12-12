//! Authenticated HTTP control of a chat's runs, and a space's runs as Activity lists them.

use std::{convert::Infallible, result::Result as StdResult};

use axum::{
  Json,
  extract::{Path, Query, State, rejection::QueryRejection},
  http::StatusCode,
  response::sse::{Event, KeepAlive, Sse},
};
use futures_util::{Stream, StreamExt, future::ready};
use pairidaezad_engine::Identity;
use protocol::{RunActivity, RunsQuery, SpaceChange};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for stopping and retrying runs and for a space's runs.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(stop_chat))
    .routes(routes!(retry_run))
    .routes(routes!(list_space_runs))
    .routes(routes!(follow_space))
}

#[utoipa::path(post, path = "/chats/{id}/stop", operation_id = "stopChat", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier")), security(("bearer" = [])),
  description = "Stops every run of the chat that works or waits. The first bot stopped leaves a note; with nothing to stop, nothing changes.",
  responses((status = 204), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn stop_chat(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>, Path(id): Path<String>) -> Result<StatusCode> {
  api.engine.stop(&Identity::from(claims), &id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/chats/{id}/runs/{run_id}/retry", operation_id = "retryRun", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier"), ("run_id" = String, Path, description = "Run identifier")),
  security(("bearer" = [])),
  description = "Runs the caller's failed reply again, while nobody wrote in the chat since.",
  responses((status = 204), (status = 401, body = String), (status = 404),
    (status = 409, body = String, description = "The run did not fail, is not a reply to people, is another person's, was retried already, or the chat moved on."),
    (status = 500, body = String)))]
async fn retry_run(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path((id, run_id)): Path<(String, String)>,
) -> Result<StatusCode> {
  api.engine.retry(&Identity::from(claims), &id, &run_id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/spaces/{id}/runs", operation_id = "listSpaceRuns", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier"), RunsQuery), security(("bearer" = [])),
  description = "The space's runs as Activity lists them. `active`: every run that is queued, starting, running or waiting on a person, \
    newest change first. `recent`: each chat's latest completed, failed or cancelled run, newest first, for the 20 chats that settled \
    last. `status` keeps runs in that status; one the filter does not list answers no runs.",
  responses((status = 200, body = Vec<RunActivity>), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 500, body = String)))]
async fn list_space_runs(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  query: StdResult<Query<RunsQuery>, QueryRejection>,
) -> Result<Json<Vec<RunActivity>>> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  Ok(Json(api.engine.activity(&Identity::from(claims), &id, &query).await?))
}

#[utoipa::path(get, path = "/spaces/{id}/activity/events", operation_id = "followSpace", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier")), security(("bearer" = [])),
  description = "Server-sent events: an event each time a run of the space changes status, so the client reads its runs again.",
  responses((status = 200, content_type = "text/event-stream", body = SpaceChange), (status = 401, body = String), (status = 404),
    (status = 500, body = String)))]
async fn follow_space(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
) -> Result<Sse<impl Stream<Item = StdResult<Event, Infallible>>>> {
  let changes = api.engine.space_events(&Identity::from(claims), &id).await?;
  let changes = changes.take_until(api.stop.cancelled_owned()).scan((), |(), change| {
    // A failed read ends the stream; the client reconnects and reads the space's runs again.
    let sent = change
      .inspect_err(|error| tracing::error!(%error, "reading a space's runs failed"))
      .ok()
      .and_then(|change| {
        let encoded = Event::default().json_data(change);
        encoded
          .inspect_err(|error| tracing::error!(%error, "encoding a space's change failed"))
          .ok()
      });
    ready(sent.map(Ok))
  });
  Ok(Sse::new(changes).keep_alive(KeepAlive::default()))
}
