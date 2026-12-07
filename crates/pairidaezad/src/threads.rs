//! Authenticated HTTP access to a user's chats, group chats and sections.

use axum::{
  Json,
  extract::{Path, State, rejection::JsonRejection},
  http::StatusCode,
};
use pairidaezad_engine::{ConversationService, Identity};
use protocol::{Chat, ChatOrder, ChatState, CreateGroup, CreateSection, JoinGroup, RenameSection, Section};
use std::result::Result as StdResult;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for authenticated chat and section operations.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(list_chats))
    .routes(routes!(order_chats))
    .routes(routes!(delete_chat))
    .routes(routes!(set_chat_state))
    .routes(routes!(create_group))
    .routes(routes!(join_group))
    .routes(routes!(create_section))
    .routes(routes!(rename_section, delete_section))
}

/// The request body, normalized and checked against its contract.
pub(crate) fn valid<T: Validate>(request: StdResult<Json<T>, JsonRejection>, normalize: fn(&mut T)) -> Result<T> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  normalize(&mut request);
  request.validate()?;
  Ok(request)
}

#[utoipa::path(get, path = "/chats", operation_id = "listChats", tag = "Chats",
  security(("bearer" = [])),
  responses((status = 200, body = [Chat]), (status = 401, body = String), (status = 500, body = String)))]
async fn list_chats(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<Chat>>> {
  let mut client = api.pool.get().await?;
  Ok(Json(
    ConversationService::new(&mut client, &api.cipher)
      .chats(&Identity::from(claims))
      .await?,
  ))
}

#[utoipa::path(put, path = "/chats/order", operation_id = "orderChats", tag = "Chats",
  security(("bearer" = [])), request_body = ChatOrder,
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn order_chats(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<ChatOrder>, JsonRejection>,
) -> Result<StatusCode> {
  let request = valid(request, |_| {})?;
  let mut client = api.pool.get().await?;
  ConversationService::new(&mut client, &api.cipher)
    .reorder(&Identity::from(claims), request)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/chats/{id}", operation_id = "deleteChat", tag = "Chats",
  params(("id" = String, Path, description = "Group chat identifier")), security(("bearer" = [])),
  responses((status = 204), (status = 401, body = String), (status = 404), (status = 409, body = String), (status = 500, body = String)))]
async fn delete_chat(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>, Path(id): Path<String>) -> Result<StatusCode> {
  let mut client = api.pool.get().await?;
  ConversationService::new(&mut client, &api.cipher)
    .delete_group(&Identity::from(claims), &id)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path = "/chats/{id}/state", operation_id = "setChatState", tag = "Chats",
  params(("id" = String, Path, description = "Chat identifier")), security(("bearer" = [])), request_body = ChatState,
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn set_chat_state(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<ChatState>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  let mut client = api.pool.get().await?;
  ConversationService::new(&mut client, &api.cipher)
    .set_state(&Identity::from(claims), &id, request)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/groups", operation_id = "createGroup", tag = "Chats",
  security(("bearer" = [])), request_body = CreateGroup,
  responses((status = 201, body = Chat), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn create_group(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<CreateGroup>, JsonRejection>,
) -> Result<(StatusCode, Json<Chat>)> {
  let request = valid(request, CreateGroup::normalize)?;
  let mut client = api.pool.get().await?;
  let chat = ConversationService::new(&mut client, &api.cipher)
    .create_group(&Identity::from(claims), request)
    .await?;
  Ok((StatusCode::CREATED, Json(chat)))
}

#[utoipa::path(post, path = "/groups/{id}/bots", operation_id = "joinGroup", tag = "Chats",
  params(("id" = String, Path, description = "Group chat identifier")), security(("bearer" = [])), request_body = JoinGroup,
  responses((status = 200, body = Chat), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn join_group(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<JoinGroup>, JsonRejection>,
) -> Result<Json<Chat>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  let mut client = api.pool.get().await?;
  Ok(Json(
    ConversationService::new(&mut client, &api.cipher)
      .join_group(&Identity::from(claims), &id, request)
      .await?,
  ))
}

#[utoipa::path(post, path = "/sections", operation_id = "createSection", tag = "Chats",
  security(("bearer" = [])), request_body = CreateSection,
  responses((status = 201, body = Section), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn create_section(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<CreateSection>, JsonRejection>,
) -> Result<(StatusCode, Json<Section>)> {
  let request = valid(request, CreateSection::normalize)?;
  let mut client = api.pool.get().await?;
  let section = ConversationService::new(&mut client, &api.cipher)
    .create_section(&Identity::from(claims), request)
    .await?;
  Ok((StatusCode::CREATED, Json(section)))
}

#[utoipa::path(put, path = "/sections/{id}", operation_id = "renameSection", tag = "Chats",
  params(("id" = String, Path, description = "Section identifier")), security(("bearer" = [])), request_body = RenameSection,
  responses((status = 200, body = Section), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn rename_section(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<RenameSection>, JsonRejection>,
) -> Result<Json<Section>> {
  let request = valid(request, RenameSection::normalize)?;
  let mut client = api.pool.get().await?;
  Ok(Json(
    ConversationService::new(&mut client, &api.cipher)
      .rename_section(&Identity::from(claims), &id, request)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/sections/{id}", operation_id = "deleteSection", tag = "Chats",
  params(("id" = String, Path, description = "Section identifier")), security(("bearer" = [])),
  responses((status = 204), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn delete_section(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>, Path(id): Path<String>) -> Result<StatusCode> {
  let mut client = api.pool.get().await?;
  ConversationService::new(&mut client, &api.cipher)
    .delete_section(&Identity::from(claims), &id)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}
