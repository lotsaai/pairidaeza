//! Authenticated HTTP access to the caller's own account: the name they chose, their preferences, the sites they trust, their API
//! keys, the MCP clients that act for them, and the export and import of their data. A key is answered once, when it is made.

use std::result::Result as StdResult;

use axum::{
  Json,
  body::Bytes,
  extract::{
    DefaultBodyLimit, Path, Query, State,
    rejection::{JsonRejection, QueryRejection},
  },
  http::{StatusCode, header},
  response::IntoResponse,
};
use pairidaezad_engine::Identity;
use protocol::{
  ApiKey, CreateApiKey, CreatedApiKey, ExportQuery, ExportToken, ImportResult, McpClient, Preferences, PreferencesPatch, Profile,
  RenameProfile, TrustedSite,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// The largest archive an import takes.
const IMPORT_MAX_BYTES: usize = 512 * 1024 * 1024;

/// Routes and OpenAPI descriptions for the caller's own account.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(profile, rename))
    .routes(routes!(preferences, update_preferences))
    .routes(routes!(trusted_sites, trust_site))
    .routes(routes!(distrust_site))
    .routes(routes!(api_keys, create_api_key))
    .routes(routes!(revoke_api_key))
    .routes(routes!(mcp_clients))
    .routes(routes!(disconnect_mcp_client))
    .routes(routes!(export_token))
    .routes(routes!(export))
    .merge(
      OpenApiRouter::new()
        .routes(routes!(import))
        .layer(DefaultBodyLimit::max(IMPORT_MAX_BYTES)),
    )
}

#[derive(Debug, Deserialize, IntoParams)]
struct IdPath {
  /// The identifier.
  id: String,
}

#[utoipa::path(get, path = "/me/profile", operation_id = "profile", tag = "Account", security(("bearer" = [])),
  description = "The caller's name, the one they chose over their identity provider's, and email.",
  responses((status = 200, body = Profile), (status = 401, body = String), (status = 404)))]
async fn profile(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Profile>> {
  Ok(Json(api.engine.accounts.profile(&Identity::from(claims)).await?))
}

#[utoipa::path(put, path = "/me/profile", operation_id = "renameProfile", tag = "Account", security(("bearer" = [])),
  request_body = RenameProfile,
  description = "Gives the caller a name of their choosing; their identity provider keeps its own.",
  responses((status = 200, body = Profile), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn rename(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<RenameProfile>, JsonRejection>,
) -> Result<Json<Profile>> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  Ok(Json(api.engine.accounts.rename(&Identity::from(claims), &request).await?))
}

#[utoipa::path(get, path = "/me/preferences", operation_id = "preferences", tag = "Account", security(("bearer" = [])),
  description = "The caller's preferences, with their defaults until changed.",
  responses((status = 200, body = Preferences), (status = 401, body = String), (status = 404)))]
async fn preferences(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Preferences>> {
  Ok(Json(api.engine.accounts.preferences(&Identity::from(claims)).await?))
}

#[utoipa::path(patch, path = "/me/preferences", operation_id = "updatePreferences", tag = "Account", security(("bearer" = [])),
  request_body = PreferencesPatch,
  description = "Changes the preferences given and answers them all. A time zone must be one the server converts dates into.",
  responses((status = 200, body = Preferences), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn update_preferences(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<PreferencesPatch>, JsonRejection>,
) -> Result<Json<Preferences>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(Json(
    api.engine.accounts.update_preferences(&Identity::from(claims), &request).await?,
  ))
}

#[utoipa::path(get, path = "/me/trusted-sites", operation_id = "trustedSites", tag = "Account", security(("bearer" = [])),
  description = "The sites the caller always opens from chat links, in the order they trusted them.",
  responses((status = 200, body = [String]), (status = 401, body = String)))]
async fn trusted_sites(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<String>>> {
  Ok(Json(api.engine.accounts.trusted_sites(&Identity::from(claims)).await?))
}

#[utoipa::path(post, path = "/me/trusted-sites", operation_id = "trustSite", tag = "Account", security(("bearer" = [])),
  request_body = TrustedSite,
  description = "Trusts a site, its host lowercase with its port when it has one; trusting it again changes nothing. Answers the \
    sites trusted after.",
  responses((status = 200, body = [String]), (status = 400, body = String), (status = 401, body = String)))]
async fn trust_site(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<TrustedSite>, JsonRejection>,
) -> Result<Json<Vec<String>>> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  Ok(Json(api.engine.accounts.trust_site(&Identity::from(claims), &request.site).await?))
}

#[utoipa::path(delete, path = "/me/trusted-sites/{site}", operation_id = "distrustSite", tag = "Account", security(("bearer" = [])),
  params(TrustedSite),
  description = "Stops trusting a site.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn distrust_site(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(mut path): Path<TrustedSite>,
) -> Result<StatusCode> {
  path.normalize();
  path.validate()?;
  api.engine.accounts.distrust_site(&Identity::from(claims), &path.site).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/me/api-keys", operation_id = "apiKeys", tag = "Account", security(("bearer" = [])),
  description = "The caller's API keys, oldest first, without the keys.",
  responses((status = 200, body = [ApiKey]), (status = 401, body = String)))]
async fn api_keys(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<ApiKey>>> {
  Ok(Json(api.engine.accounts.api_keys(&Identity::from(claims)).await?))
}

#[utoipa::path(post, path = "/me/api-keys", operation_id = "createApiKey", tag = "Account", security(("bearer" = [])),
  request_body = CreateApiKey,
  description = "Makes the caller a key that lets scripts and other agents use their bots. The answer is the only one that holds the \
    key: the server keeps its hash.",
  responses((status = 201, body = CreatedApiKey), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn create_api_key(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<CreateApiKey>, JsonRejection>,
) -> Result<(StatusCode, Json<CreatedApiKey>)> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  let created = api.engine.accounts.create_api_key(&Identity::from(claims), &request).await?;
  Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(delete, path = "/me/api-keys/{id}", operation_id = "revokeApiKey", tag = "Account", security(("bearer" = [])),
  params(IdPath),
  description = "Revokes one of the caller's keys: anything using it stops working.",
  responses((status = 204), (status = 401, body = String), (status = 404)))]
async fn revoke_api_key(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<IdPath>,
) -> Result<StatusCode> {
  api.engine.accounts.revoke_api_key(&Identity::from(claims), &path.id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/me/mcp-clients", operation_id = "mcpClients", tag = "Account", security(("bearer" = [])),
  description = "The MCP clients that act for the caller, oldest first.",
  responses((status = 200, body = [McpClient]), (status = 401, body = String)))]
async fn mcp_clients(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<McpClient>>> {
  Ok(Json(api.engine.accounts.mcp_clients(&Identity::from(claims)).await?))
}

#[utoipa::path(delete, path = "/me/mcp-clients/{id}", operation_id = "disconnectMcpClient", tag = "Account", security(("bearer" = [])),
  params(IdPath),
  description = "Disconnects one of the caller's MCP clients: it can no longer act for them.",
  responses((status = 204), (status = 401, body = String), (status = 404)))]
async fn disconnect_mcp_client(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<IdPath>,
) -> Result<StatusCode> {
  api.engine.accounts.disconnect_mcp_client(&Identity::from(claims), &path.id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/me/export-token", operation_id = "exportToken", tag = "Account", security(("bearer" = [])),
  description = "A token that downloads the caller's data once from `GET /me/export`, within five minutes: a browser fetches that \
    address without the bearer token.",
  responses((status = 201, body = ExportToken), (status = 401, body = String), (status = 404)))]
async fn export_token(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<(StatusCode, Json<ExportToken>)> {
  let token = api.engine.accounts.export_token(&Identity::from(claims)).await?;
  Ok((StatusCode::CREATED, Json(token)))
}

#[utoipa::path(get, path = "/me/export", operation_id = "exportAccount", tag = "Account", params(ExportQuery),
  description = "The data of the person an export token was made for, as a zip: each space they belong to, with its bots, group \
    chats and messages. The token works once.",
  responses((status = 200, content_type = "application/zip", body = Vec<u8>), (status = 400, body = String), (status = 404)))]
async fn export(State(api): State<Api>, query: StdResult<Query<ExportQuery>, QueryRejection>) -> Result<impl IntoResponse> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  query.validate()?;
  let archive = api.engine.export_account(&query.token).await?;
  Ok((
    [
      (header::CONTENT_TYPE, "application/zip"),
      (header::CONTENT_DISPOSITION, "attachment; filename=\"pairidaeza-export.zip\""),
    ],
    archive,
  ))
}

#[utoipa::path(post, path = "/me/import", operation_id = "importAccount", tag = "Account", security(("bearer" = [])),
  request_body(content = Vec<u8>, content_type = "application/zip"),
  description = "Brings an export into the caller's personal organization: a new space for each space of it, with its bots, group \
    chats and messages under new identifiers.",
  responses((status = 201, body = ImportResult), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn import(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  archive: Bytes,
) -> Result<(StatusCode, Json<ImportResult>)> {
  let imported = api.engine.import_account(&Identity::from(claims), &archive).await?;
  Ok((StatusCode::CREATED, Json(imported)))
}
