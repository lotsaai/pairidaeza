//! Authenticated HTTP access to a space's shared memory documents (list, save from a revision, remove, download) and to the caller's
//! memory provider connection, in their account or a space's own copy for them: the providers there are, connect, change its
//! settings, set its default memory scope and disconnect.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{
    Path, Query, State,
    rejection::{JsonRejection, QueryRejection},
  },
  http::{StatusCode, header},
  response::IntoResponse,
};
use pairidaezad_engine::{Identity, MemoryCopy, memory_providers};
use protocol::{
  ConnectMemoryProvider, ExportQuery, ExportToken, MemoryConfig, MemoryDocument, MemoryProvider, SaveMemoryDocument, SetMemoryScope,
  UpdateMemoryProvider,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for memory.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(providers))
    .routes(routes!(provider, connect, update, disconnect))
    .routes(routes!(set_scope))
    .routes(routes!(space_provider, space_connect, space_update, space_disconnect))
    .routes(routes!(space_set_scope))
    .routes(routes!(documents))
    .routes(routes!(save_document, remove_document))
    .routes(routes!(download_token))
    .routes(routes!(download))
}

#[derive(Debug, Deserialize, IntoParams)]
struct SpacePath {
  /// The space's identifier.
  id: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct DocumentPath {
  /// The space's identifier.
  id: String,
  /// The document's identifier.
  document: String,
}

/// A request body, parsed and validated once.
fn body<T: Validate>(request: StdResult<Json<T>, JsonRejection>) -> Result<T> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(request)
}

#[utoipa::path(get, path = "/memory/providers", operation_id = "memoryProviders", tag = "Memory", security(("bearer" = [])),
  description = "The memory providers a connection can be made to, with the settings form each one asks for.",
  responses((status = 200, body = [MemoryProvider]), (status = 401, body = String)))]
async fn providers(_: Claims<AccessClaims>) -> Json<Vec<MemoryProvider>> {
  Json(memory_providers())
}

#[utoipa::path(get, path = "/me/memory/provider", operation_id = "memoryProvider", tag = "Memory", security(("bearer" = [])),
  description = "The caller's account memory provider connection, without its secrets; null when nothing is connected.",
  responses((status = 200, body = Option<MemoryConfig>), (status = 401, body = String), (status = 404)))]
async fn provider(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Option<MemoryConfig>>> {
  Ok(Json(
    api.engine.memory.provider(&Identity::from(claims), MemoryCopy::Account).await?,
  ))
}

#[utoipa::path(put, path = "/me/memory/provider", operation_id = "connectMemoryProvider", tag = "Memory", security(("bearer" = [])),
  request_body = ConnectMemoryProvider,
  description = "Connects a memory provider to the caller's account, replacing the connection it had; every space without its own uses \
    it.",
  responses((status = 200, body = MemoryConfig), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn connect(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<ConnectMemoryProvider>, JsonRejection>,
) -> Result<Json<MemoryConfig>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .memory
      .connect(&Identity::from(claims), MemoryCopy::Account, request)
      .await?,
  ))
}

#[utoipa::path(patch, path = "/me/memory/provider", operation_id = "updateMemoryProvider", tag = "Memory", security(("bearer" = [])),
  request_body = UpdateMemoryProvider,
  description = "Changes the settings of the caller's account memory provider; secrets left out keep the stored ones while the \
    settings that decide where they go are unchanged.",
  responses((status = 200, body = MemoryConfig), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn update(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<UpdateMemoryProvider>, JsonRejection>,
) -> Result<Json<MemoryConfig>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .memory
      .update(&Identity::from(claims), MemoryCopy::Account, request)
      .await?,
  ))
}

#[utoipa::path(put, path = "/me/memory/provider/scope", operation_id = "setMemoryScope", tag = "Memory", security(("bearer" = [])),
  request_body = SetMemoryScope,
  description = "Sets whether new bots keep their own memory or share it, for the caller's account memory provider.",
  responses((status = 200, body = MemoryConfig), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn set_scope(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<SetMemoryScope>, JsonRejection>,
) -> Result<Json<MemoryConfig>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  Ok(Json(
    api
      .engine
      .memory
      .set_scope(&Identity::from(claims), MemoryCopy::Account, request.default_memory_scope)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/me/memory/provider", operation_id = "disconnectMemoryProvider", tag = "Memory",
  security(("bearer" = [])), description = "Disconnects the caller's account memory provider and forgets its secrets.",
  responses((status = 204), (status = 401, body = String), (status = 404)))]
async fn disconnect(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<StatusCode> {
  api.engine.memory.disconnect(&Identity::from(claims), MemoryCopy::Account).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/spaces/{id}/memory/provider", operation_id = "spaceMemoryProvider", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])),
  description = "The space's own memory provider connection for the caller, without its secrets; null when it uses their account's.",
  responses((status = 200, body = Option<MemoryConfig>), (status = 401, body = String), (status = 404)))]
async fn space_provider(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<Option<MemoryConfig>>> {
  Ok(Json(
    api
      .engine
      .memory
      .provider(&Identity::from(claims), MemoryCopy::Space(&path.id))
      .await?,
  ))
}

#[utoipa::path(put, path = "/spaces/{id}/memory/provider", operation_id = "connectSpaceMemoryProvider", tag = "Spaces",
  params(SpacePath), security(("bearer" = [])), request_body = ConnectMemoryProvider,
  description = "Connects a memory provider of the space's own for the caller, in place of their account's.",
  responses((status = 200, body = MemoryConfig), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn space_connect(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<ConnectMemoryProvider>, JsonRejection>,
) -> Result<Json<MemoryConfig>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .memory
      .connect(&Identity::from(claims), MemoryCopy::Space(&path.id), request)
      .await?,
  ))
}

#[utoipa::path(patch, path = "/spaces/{id}/memory/provider", operation_id = "updateSpaceMemoryProvider", tag = "Spaces",
  params(SpacePath), security(("bearer" = [])), request_body = UpdateMemoryProvider,
  description = "Changes the settings of the space's own memory provider for the caller.",
  responses((status = 200, body = MemoryConfig), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn space_update(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<UpdateMemoryProvider>, JsonRejection>,
) -> Result<Json<MemoryConfig>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .memory
      .update(&Identity::from(claims), MemoryCopy::Space(&path.id), request)
      .await?,
  ))
}

#[utoipa::path(put, path = "/spaces/{id}/memory/provider/scope", operation_id = "setSpaceMemoryScope", tag = "Spaces",
  params(SpacePath), security(("bearer" = [])), request_body = SetMemoryScope,
  description = "Sets whether new bots keep their own memory or share it, for the space's own memory provider for the caller.",
  responses((status = 200, body = MemoryConfig), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn space_set_scope(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<SetMemoryScope>, JsonRejection>,
) -> Result<Json<MemoryConfig>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  Ok(Json(
    api
      .engine
      .memory
      .set_scope(&Identity::from(claims), MemoryCopy::Space(&path.id), request.default_memory_scope)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/spaces/{id}/memory/provider", operation_id = "disconnectSpaceMemoryProvider", tag = "Spaces",
  params(SpacePath), security(("bearer" = [])),
  description = "Disconnects the space's own memory provider for the caller: the space uses their account's again.",
  responses((status = 204), (status = 401, body = String), (status = 404)))]
async fn space_disconnect(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<StatusCode> {
  api
    .engine
    .memory
    .disconnect(&Identity::from(claims), MemoryCopy::Space(&path.id))
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/spaces/{id}/memory", operation_id = "spaceMemory", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), description = "The space's shared memory documents, by path.",
  responses((status = 200, body = [MemoryDocument]), (status = 401, body = String), (status = 404)))]
async fn documents(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<Vec<MemoryDocument>>> {
  Ok(Json(api.engine.memory.documents(&Identity::from(claims), &path.id).await?))
}

#[utoipa::path(put, path = "/spaces/{id}/memory/{document}", operation_id = "saveSpaceMemory", tag = "Spaces", params(DocumentPath),
  security(("bearer" = [])), request_body = SaveMemoryDocument,
  description = "Saves the text of one of the space's shared memory documents, refused when it was saved since the revision given.",
  responses((status = 200, body = MemoryDocument), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 409, body = String)))]
async fn save_document(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<DocumentPath>,
  request: StdResult<Json<SaveMemoryDocument>, JsonRejection>,
) -> Result<Json<MemoryDocument>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .memory
      .save_document(&Identity::from(claims), &path.id, &path.document, request)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/spaces/{id}/memory/{document}", operation_id = "removeSpaceMemory", tag = "Spaces",
  params(DocumentPath), security(("bearer" = [])),
  description = "Removes one of the space's shared memory documents; MEMORY.md is edited, never removed.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn remove_document(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<DocumentPath>,
) -> Result<StatusCode> {
  api
    .engine
    .memory
    .remove_document(&Identity::from(claims), &path.id, &path.document)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/spaces/{id}/memory/{document}/download-token", operation_id = "spaceMemoryDownloadToken",
  tag = "Spaces", params(DocumentPath), security(("bearer" = [])),
  description = "A token that downloads the document once from `GET /memory/download`, within five minutes: a browser fetches that \
    address without the bearer token.",
  responses((status = 201, body = ExportToken), (status = 401, body = String), (status = 404)))]
async fn download_token(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<DocumentPath>,
) -> Result<(StatusCode, Json<ExportToken>)> {
  let token = api
    .engine
    .memory
    .download_token(&Identity::from(claims), &path.id, &path.document)
    .await?;
  Ok((StatusCode::CREATED, Json(token)))
}

#[utoipa::path(get, path = "/memory/download", operation_id = "downloadSpaceMemory", tag = "Spaces", params(ExportQuery),
  description = "The shared memory document a download token was made for, as a Markdown file. The token works once.",
  responses((status = 200, content_type = "text/markdown", body = String), (status = 400, body = String), (status = 404)))]
async fn download(State(api): State<Api>, query: StdResult<Query<ExportQuery>, QueryRejection>) -> Result<impl IntoResponse> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  query.validate()?;
  let (name, content) = api.engine.memory.download(&query.token).await?;
  // The name goes in a quoted header value: only characters that need no escaping there.
  let name: String = name
    .chars()
    .map(|c| {
      if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
        c
      } else {
        '_'
      }
    })
    .collect();
  Ok((
    [
      (header::CONTENT_TYPE, "text/markdown; charset=utf-8".to_owned()),
      (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
    ],
    content,
  ))
}
