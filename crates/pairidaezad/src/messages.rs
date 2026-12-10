//! Authenticated HTTP access to a chat's transcript.

use std::{convert::Infallible, result::Result as StdResult};

use axum::{
  Json,
  extract::{
    Path, Query, State,
    rejection::{JsonRejection, QueryRejection},
  },
  http::StatusCode,
  response::sse::{Event, KeepAlive, Sse},
};
use futures_util::{Stream, StreamExt, future::ready};
use pairidaezad_engine::Identity;
use protocol::{AnswerAsk, ChatEvent, EventsQuery, MessagePage, MessagesQuery, SendMessage, ThreadMessage};
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
  threads::valid,
};

/// Routes and OpenAPI descriptions for authenticated transcript operations.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(list_messages, send_message, clear_messages))
    .routes(routes!(delete_message))
    .routes(routes!(answer_question))
    .routes(routes!(follow_chat))
}

#[utoipa::path(get, path = "/chats/{id}/messages", operation_id = "listMessages", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier"), MessagesQuery), security(("bearer" = [])),
  responses((status = 200, body = MessagePage), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn list_messages(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  query: StdResult<Query<MessagesQuery>, QueryRejection>,
) -> Result<Json<MessagePage>> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  query.validate()?;
  Ok(Json(api.engine.page(&Identity::from(claims), &id, query).await?))
}

#[utoipa::path(post, path = "/chats/{id}/messages", operation_id = "sendMessage", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier")), security(("bearer" = [])), request_body = SendMessage,
  responses((status = 201, body = ThreadMessage, description = "The message was stored."),
    (status = 200, body = ThreadMessage, description = "The identifier was stored by an earlier request; that message."),
    (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 409, body = String), (status = 500, body = String)))]
async fn send_message(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<SendMessage>, JsonRejection>,
) -> Result<(StatusCode, Json<ThreadMessage>)> {
  let request = valid(request, SendMessage::normalize)?;
  let sent = api.engine.send(&Identity::from(claims), &id, request).await?;
  let status = if sent.created { StatusCode::CREATED } else { StatusCode::OK };
  Ok((status, Json(sent.message)))
}

#[utoipa::path(delete, path = "/chats/{id}/messages/{message_id}", operation_id = "deleteMessage", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier"), ("message_id" = String, Path, description = "Message identifier")),
  security(("bearer" = [])),
  responses((status = 204), (status = 401, body = String), (status = 403), (status = 404), (status = 500, body = String)))]
async fn delete_message(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path((id, message_id)): Path<(String, String)>,
) -> Result<StatusCode> {
  api.engine.delete_message(&Identity::from(claims), &id, &message_id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/chats/{id}/messages", operation_id = "clearMessages", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier")), security(("bearer" = [])),
  description = "Deletes, in one operation, every message of the chat that the caller may delete one by one: their own, and every bot's or the application's.",
  responses((status = 204), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn clear_messages(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>, Path(id): Path<String>) -> Result<StatusCode> {
  api.engine.clear(&Identity::from(claims), &id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/chats/{id}/messages/{message_id}/answer", operation_id = "answerQuestion", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier"), ("message_id" = String, Path, description = "Message identifier")),
  security(("bearer" = [])), request_body = AnswerAsk,
  description = "Answers a bot's question with one of its actions. Answering again with the same action changes nothing.",
  responses((status = 200, body = ThreadMessage, description = "The question, answered."), (status = 400, body = String),
    (status = 401, body = String), (status = 404), (status = 409, body = String), (status = 500, body = String)))]
async fn answer_question(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path((id, message_id)): Path<(String, String)>,
  request: StdResult<Json<AnswerAsk>, JsonRejection>,
) -> Result<Json<ThreadMessage>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(Json(api.engine.answer(&Identity::from(claims), &id, &message_id, request).await?))
}

#[utoipa::path(get, path = "/chats/{id}/events", operation_id = "followChat", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier"), EventsQuery), security(("bearer" = [])),
  description = "Server-sent events: each event's `data` is a chat event and its `id` the event's cursor. Events after `after` arrive \
    in cursor order, then each new one as it happens; a client that reconnects passes the last cursor it saw.",
  responses((status = 200, content_type = "text/event-stream", body = ChatEvent), (status = 400, body = String),
    (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn follow_chat(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  query: StdResult<Query<EventsQuery>, QueryRejection>,
) -> Result<Sse<impl Stream<Item = StdResult<Event, Infallible>>>> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  let events = api.engine.events(&Identity::from(claims), &id, query.after).await?;
  let events = events.take_until(api.stop.cancelled_owned()).scan((), |(), event| {
    // A failed read ends the stream; the client reconnects after the last cursor it saw.
    let sent = event
      .inspect_err(|error| tracing::error!(%error, "reading a chat's events failed"))
      .ok()
      .and_then(|event| {
        let encoded = Event::default().id(event.cursor.to_string()).json_data(&event);
        encoded
          .inspect_err(|error| tracing::error!(%error, "encoding a chat event failed"))
          .ok()
      });
    ready(sent.map(Ok))
  });
  Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}
