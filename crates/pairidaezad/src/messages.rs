//! Authenticated HTTP access to a chat's transcript.

use axum::{
  Json,
  extract::{
    Path, Query, State,
    rejection::{JsonRejection, QueryRejection},
  },
  http::StatusCode,
};
use pairidaezad_engine::{Identity, MessageService};
use protocol::{AnswerAsk, MessagePage, MessagesQuery, SendMessage, ThreadMessage};
use std::result::Result as StdResult;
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
  let client = api.pool.get().await?;
  let caller = Identity::from(claims);
  Ok(Json(MessageService::new(&client, &api.cipher, &caller).page(&id, query).await?))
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
  let client = api.pool.get().await?;
  let caller = Identity::from(claims);
  let sent = MessageService::new(&client, &api.cipher, &caller).send(&id, request).await?;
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
  let client = api.pool.get().await?;
  let caller = Identity::from(claims);
  MessageService::new(&client, &api.cipher, &caller).delete(&id, &message_id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/chats/{id}/messages", operation_id = "clearMessages", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier")), security(("bearer" = [])),
  description = "Deletes, in one operation, every message of the chat that the caller may delete one by one: their own, and every bot's or the application's.",
  responses((status = 204), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn clear_messages(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>, Path(id): Path<String>) -> Result<StatusCode> {
  let client = api.pool.get().await?;
  let caller = Identity::from(claims);
  MessageService::new(&client, &api.cipher, &caller).clear(&id).await?;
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
  let client = api.pool.get().await?;
  let caller = Identity::from(claims);
  Ok(Json(
    MessageService::new(&client, &api.cipher, &caller)
      .answer(&id, &message_id, request)
      .await?,
  ))
}
