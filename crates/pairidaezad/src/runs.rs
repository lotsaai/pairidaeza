//! Authenticated HTTP control of a chat's runs, and a space's chat activity.

use std::{convert::Infallible, result::Result as StdResult};

use axum::{
  Json,
  extract::{Path, State},
  http::StatusCode,
  response::sse::{Event, KeepAlive, Sse},
};
use futures_util::{Stream, StreamExt, future::ready};
use pairidaezad_engine::Identity;
use protocol::ChatActivity;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  Claims, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for stopping and retrying runs and for a space's chat activity.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(stop_chat))
    .routes(routes!(retry_run))
    .routes(routes!(space_activity))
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

#[utoipa::path(get, path = "/spaces/{id}/activity", operation_id = "listSpaceActivity", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier")), security(("bearer" = [])),
  description = "What the caller's chat list shows of each of their chats in the space: the runs that work or wait, the newest words, unread.",
  responses((status = 200, body = Vec<ChatActivity>), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn space_activity(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
) -> Result<Json<Vec<ChatActivity>>> {
  Ok(Json(api.engine.activity(&Identity::from(claims), &id).await?))
}

#[utoipa::path(get, path = "/spaces/{id}/activity/events", operation_id = "followSpace", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier")), security(("bearer" = [])),
  description = "Server-sent events: each event's `data` is one chat's activity. Every chat's activity arrives first, then a chat's \
    again whenever something happens in it.",
  responses((status = 200, content_type = "text/event-stream", body = ChatActivity), (status = 401, body = String), (status = 404),
    (status = 500, body = String)))]
async fn follow_space(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
) -> Result<Sse<impl Stream<Item = StdResult<Event, Infallible>>>> {
  let activity = api.engine.space_events(&Identity::from(claims), &id).await?;
  let activity = activity.take_until(api.stop.cancelled_owned()).scan((), |(), activity| {
    // A failed read ends the stream; the client reconnects and reads every chat's activity again.
    let sent = activity
      .inspect_err(|error| tracing::error!(%error, "reading a space's activity failed"))
      .ok()
      .and_then(|activity| {
        let encoded = Event::default().json_data(&activity);
        encoded
          .inspect_err(|error| tracing::error!(%error, "encoding a chat's activity failed"))
          .ok()
      });
    ready(sent.map(Ok))
  });
  Ok(Sse::new(activity).keep_alive(KeepAlive::default()))
}
