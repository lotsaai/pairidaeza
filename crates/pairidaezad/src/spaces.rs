//! Authenticated HTTP access to one space's members, invite links, policy and voice override, and the export of its bots. Its owner
//! manages members, links and the policy; a member who asks gets 403, and someone who does not belong to it 404.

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
use pairidaezad_engine::Identity;
use protocol::{
  AddSpaceMember, CreateSpaceInvite, ExportBots, ExportQuery, ExportToken, JoinedSpace, LeftSpace, SpaceInviteLink, SpaceInvitePreview,
  SpaceMembers, SpacePolicy, SpacePolicyView, SpaceVoice,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for spaces' members, invite links, policy, voice override and bots export.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(members, add_member))
    .routes(routes!(remove_member))
    .routes(routes!(leave))
    .routes(routes!(invite, cancel_invites))
    .routes(routes!(preview_invite))
    .routes(routes!(accept_invite))
    .routes(routes!(policy, save_policy))
    .routes(routes!(voice_override, set_voice_override))
    .routes(routes!(bots_export_token))
    .routes(routes!(bots_export))
}

#[derive(Debug, Deserialize, IntoParams)]
struct SpacePath {
  /// The space's identifier.
  id: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct MemberPath {
  /// The space's identifier.
  id: String,
  /// The member's user identifier.
  user: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct TokenPath {
  /// The token an invite link carries.
  token: String,
}

fn body<T: Validate>(request: StdResult<Json<T>, JsonRejection>) -> Result<T> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(request)
}

#[utoipa::path(get, path = "/spaces/{id}/members", operation_id = "spaceMembers", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])),
  description = "Everyone in the space, owner first; for its owner also how many links are open, who in its organization could be \
    added, and the organization's name.",
  responses((status = 200, body = SpaceMembers), (status = 401, body = String), (status = 404)))]
async fn members(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<SpaceMembers>> {
  Ok(Json(api.engine.spaces.members(&Identity::from(claims), &path.id).await?))
}

#[utoipa::path(post, path = "/spaces/{id}/members", operation_id = "addSpaceMember", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), request_body = AddSpaceMember,
  description = "Adds someone already a full member of the space's organization; the owner only.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 403), (status = 404)))]
async fn add_member(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<AddSpaceMember>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  api
    .engine
    .spaces
    .add_member(&Identity::from(claims), &path.id, &request.user_id)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/spaces/{id}/members/{user}", operation_id = "removeSpaceMember", tag = "Spaces",
  params(MemberPath), security(("bearer" = [])),
  description = "Removes someone from the space; the owner only, and never the owner. What they made in it stays.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 403), (status = 404)))]
async fn remove_member(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<MemberPath>,
) -> Result<StatusCode> {
  api
    .engine
    .spaces
    .remove_member(&Identity::from(claims), &path.id, &path.user)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/spaces/{id}/leave", operation_id = "leaveSpace", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])),
  description = "The caller leaves the space and lands in their oldest space; an owner deletes the space instead.",
  responses((status = 200, body = LeftSpace), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn leave(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<LeftSpace>> {
  Ok(Json(api.engine.spaces.leave(&Identity::from(claims), &path.id).await?))
}

#[utoipa::path(post, path = "/spaces/{id}/invites", operation_id = "createSpaceInvite", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), request_body = CreateSpaceInvite,
  description = "A new single-use link into the space for seven days, shared by hand: no email is sent. The owner only; whoever \
    joins from outside the organization is a guest in this space alone.",
  responses((status = 201, body = SpaceInviteLink), (status = 400, body = String), (status = 401, body = String), (status = 403),
    (status = 404)))]
async fn invite(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<CreateSpaceInvite>, JsonRejection>,
) -> Result<(StatusCode, Json<SpaceInviteLink>)> {
  body(request)?;
  let link = api.engine.spaces.invite(&Identity::from(claims), &path.id, &api.web_url).await?;
  Ok((StatusCode::CREATED, Json(link)))
}

#[utoipa::path(delete, path = "/spaces/{id}/invites", operation_id = "cancelSpaceInvites", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), description = "Every unused link into the space stops working; the owner only.",
  responses((status = 204), (status = 401, body = String), (status = 403), (status = 404)))]
async fn cancel_invites(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<StatusCode> {
  api.engine.spaces.cancel_invites(&Identity::from(claims), &path.id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/space-invites/{token}", operation_id = "previewSpaceInvite", tag = "Spaces", params(TokenPath),
  security(("bearer" = [])), description = "What an invite link joins, and whether the caller already belongs.",
  responses((status = 200, body = SpaceInvitePreview), (status = 401, body = String), (status = 404, body = String)))]
async fn preview_invite(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<TokenPath>,
) -> Result<Json<SpaceInvitePreview>> {
  Ok(Json(api.engine.spaces.preview(&Identity::from(claims), &path.token).await?))
}

#[utoipa::path(post, path = "/space-invites/{token}/accept", operation_id = "acceptSpaceInvite", tag = "Spaces", params(TokenPath),
  security(("bearer" = [])), description = "Joins the space an invite link points at; the link works once.",
  responses((status = 200, body = JoinedSpace), (status = 401, body = String), (status = 404, body = String)))]
async fn accept_invite(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<TokenPath>,
) -> Result<Json<JoinedSpace>> {
  Ok(Json(api.engine.spaces.accept(&Identity::from(claims), &path.token).await?))
}

#[utoipa::path(get, path = "/spaces/{id}/policy", operation_id = "spacePolicy", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), description = "The limits the space's owner sets for everyone in it; anyone in it reads them.",
  responses((status = 200, body = SpacePolicyView), (status = 401, body = String), (status = 404)))]
async fn policy(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<SpacePolicyView>> {
  Ok(Json(api.engine.spaces.policy(&Identity::from(claims), &path.id).await?))
}

#[utoipa::path(put, path = "/spaces/{id}/policy", operation_id = "saveSpacePolicy", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), request_body = SpacePolicy,
  description = "Replaces the space's whole policy; the owner only. Saving no limits removes it.",
  responses((status = 200, body = SpacePolicyView), (status = 400, body = String), (status = 401, body = String), (status = 403),
    (status = 404)))]
async fn save_policy(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<SpacePolicy>, JsonRejection>,
) -> Result<Json<SpacePolicyView>> {
  let request = body(request)?;
  Ok(Json(
    api.engine.spaces.save_policy(&Identity::from(claims), &path.id, request).await?,
  ))
}

#[utoipa::path(get, path = "/spaces/{id}/voice", operation_id = "spaceVoice", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), description = "Whether the space uses its own voice for the caller instead of their account's.",
  responses((status = 200, body = SpaceVoice), (status = 401, body = String), (status = 404)))]
async fn voice_override(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<SpaceVoice>> {
  Ok(Json(api.engine.voice.space_override(&Identity::from(claims), &path.id).await?))
}

#[utoipa::path(put, path = "/spaces/{id}/voice", operation_id = "setSpaceVoiceOverride", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), request_body = SpaceVoice,
  description = "Makes the space use its own voice for the caller, starting from their account's choices, or their account's again \
    and forget its own.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn set_voice_override(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<SpaceVoice>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  api
    .engine
    .voice
    .set_space_override(&Identity::from(claims), &path.id, request.overridden)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/spaces/{id}/bots/export-token", operation_id = "spaceBotsExportToken", tag = "Spaces",
  params(SpacePath), security(("bearer" = [])), request_body = ExportBots,
  description = "A token that downloads the space's bots named once from `GET /bots/export`, within five minutes: a browser \
    fetches that address without the bearer token.",
  responses((status = 201, body = ExportToken), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn bots_export_token(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<ExportBots>, JsonRejection>,
) -> Result<(StatusCode, Json<ExportToken>)> {
  let request = body(request)?;
  let token = api.engine.bots_export_token(&Identity::from(claims), &path.id, &request).await?;
  Ok((StatusCode::CREATED, Json(token)))
}

#[utoipa::path(get, path = "/bots/export", operation_id = "exportBots", tag = "Spaces", params(ExportQuery),
  description = "The bots a download token was made for, as a zip of each one's Export file. The token works once.",
  responses((status = 200, content_type = "application/zip", body = Vec<u8>), (status = 400, body = String), (status = 404)))]
async fn bots_export(State(api): State<Api>, query: StdResult<Query<ExportQuery>, QueryRejection>) -> Result<impl IntoResponse> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  query.validate()?;
  let zip = api.engine.export_bots(&query.token).await?;
  Ok((
    [
      (header::CONTENT_TYPE, "application/zip"),
      (header::CONTENT_DISPOSITION, "attachment; filename=\"pairidaeza-bots.zip\""),
      (header::CACHE_CONTROL, "no-store"),
    ],
    zip,
  ))
}
