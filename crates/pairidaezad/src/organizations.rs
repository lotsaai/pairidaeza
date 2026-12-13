//! Authenticated HTTP access to an organization's members, invitations, allowed domains, activity log and shared logins, and the
//! invitation links that bring people in. Its owner and admins manage members and shared logins; a member who asks gets 403, and
//! someone who does not belong to it 404.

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
use jiff::Timestamp;
use pairidaezad_engine::Identity;
use protocol::{
  AllowedDomain, AllowedDomains, AuditEventPage, AuditQuery, CreateSharedLogin, ExportQuery, ExportToken, InvitationLink,
  InvitationPreview, InviteMember, JoinedOrganization, OrganizationMembers, SetMemberRole, SetSharedLoginAgents, SharedLogin,
  SharedLoginSettings,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for organizations' members, invitations, domains, activity log and shared logins.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(members))
    .routes(routes!(invite))
    .routes(routes!(cancel_invitation))
    .routes(routes!(set_role))
    .routes(routes!(remove_member))
    .routes(routes!(add_domain))
    .routes(routes!(remove_domain))
    .routes(routes!(preview_invitation))
    .routes(routes!(accept_invitation))
    .routes(routes!(audit_events))
    .routes(routes!(audit_export_token))
    .routes(routes!(audit_export))
    .routes(routes!(shared_logins, create_shared_login))
    .routes(routes!(set_shared_login_agents))
    .routes(routes!(revoke_shared_login_session))
    .routes(routes!(delete_shared_login))
}

#[derive(Debug, Deserialize, IntoParams)]
struct OrgPath {
  /// The organization's identifier.
  org: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct ItemPath {
  /// The organization's identifier.
  org: String,
  /// The member's, invitation's or shared login's identifier.
  id: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct DomainPath {
  /// The organization's identifier.
  org: String,
  /// The domain.
  domain: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct TokenPath {
  /// The token an invitation's link carries.
  token: String,
}

fn body<T: Validate>(request: StdResult<Json<T>, JsonRejection>) -> Result<T> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(request)
}

#[utoipa::path(get, path = "/orgs/{org}/members", operation_id = "organizationMembers", tag = "Organizations", params(OrgPath),
  security(("bearer" = [])),
  description = "Everyone in the organization but guests, owner first; for its owner and admins also its open invitations with \
    their links, and its allowed domains.",
  responses((status = 200, body = OrganizationMembers), (status = 401, body = String), (status = 404)))]
async fn members(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<OrgPath>,
) -> Result<Json<OrganizationMembers>> {
  Ok(Json(
    api
      .engine
      .organizations
      .members(&Identity::from(claims), &path.org, &api.web_url)
      .await?,
  ))
}

#[utoipa::path(post, path = "/orgs/{org}/invitations", operation_id = "inviteToOrganization", tag = "Organizations",
  params(OrgPath), security(("bearer" = [])), request_body = InviteMember,
  description = "Invites an address as a member for seven days and answers the link that accepts it: no email is sent. Inviting \
    an address again replaces its invitation, whose link stops working.",
  responses((status = 201, body = InvitationLink), (status = 400, body = String), (status = 401, body = String), (status = 403),
    (status = 404), (status = 409, body = String)))]
async fn invite(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<OrgPath>,
  request: StdResult<Json<InviteMember>, JsonRejection>,
) -> Result<(StatusCode, Json<InvitationLink>)> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.email = request.email.trim().to_owned();
  request.validate()?;
  let link = api
    .engine
    .organizations
    .invite(&Identity::from(claims), &path.org, &request.email, &api.web_url)
    .await?;
  Ok((StatusCode::CREATED, Json(link)))
}

#[utoipa::path(delete, path = "/orgs/{org}/invitations/{id}", operation_id = "cancelOrganizationInvitation", tag = "Organizations",
  params(ItemPath), security(("bearer" = [])),
  description = "Cancels an open invitation: its link stops working. One already gone changes nothing.",
  responses((status = 204), (status = 401, body = String), (status = 403), (status = 404)))]
async fn cancel_invitation(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ItemPath>,
) -> Result<StatusCode> {
  api
    .engine
    .organizations
    .cancel_invitation(&Identity::from(claims), &path.org, &path.id)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path = "/orgs/{org}/members/{id}/role", operation_id = "setOrganizationMemberRole", tag = "Organizations",
  params(ItemPath), security(("bearer" = [])), request_body = SetMemberRole,
  description = "Makes a member an admin or an admin a member; the owner's role never changes. Someone made a member leaves no \
    invitation of theirs open.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 403), (status = 404)))]
async fn set_role(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ItemPath>,
  request: StdResult<Json<SetMemberRole>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  api
    .engine
    .organizations
    .set_role(&Identity::from(claims), &path.org, &path.id, request.role)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/orgs/{org}/members/{id}", operation_id = "removeOrganizationMember", tag = "Organizations",
  params(ItemPath), security(("bearer" = [])),
  description = "Removes someone but the owner and the caller: the spaces they own pass to the caller, and their other space \
    memberships and their invitations end.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 403), (status = 404)))]
async fn remove_member(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ItemPath>,
) -> Result<StatusCode> {
  api
    .engine
    .organizations
    .remove_member(&Identity::from(claims), &path.org, &path.id)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/orgs/{org}/allowed-domains", operation_id = "addOrganizationAllowedDomain", tag = "Organizations",
  params(OrgPath), security(("bearer" = [])), request_body = AllowedDomain,
  description = "Limits who may be invited from now on to addresses on this domain too; adding one twice changes nothing. People \
    who already belong stay.",
  responses((status = 200, body = AllowedDomains), (status = 400, body = String), (status = 401, body = String), (status = 403),
    (status = 404)))]
async fn add_domain(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<OrgPath>,
  request: StdResult<Json<AllowedDomain>, JsonRejection>,
) -> Result<Json<AllowedDomains>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .organizations
      .add_domain(&Identity::from(claims), &path.org, &request.domain)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/orgs/{org}/allowed-domains/{domain}", operation_id = "removeOrganizationAllowedDomain",
  tag = "Organizations", params(DomainPath), security(("bearer" = [])),
  description = "Stops allowing a domain; removing the last lets anyone be invited again.",
  responses((status = 200, body = AllowedDomains), (status = 401, body = String), (status = 403), (status = 404)))]
async fn remove_domain(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<DomainPath>,
) -> Result<Json<AllowedDomains>> {
  Ok(Json(
    api
      .engine
      .organizations
      .remove_domain(&Identity::from(claims), &path.org, &path.domain)
      .await?,
  ))
}

#[utoipa::path(get, path = "/invitations/{token}", operation_id = "previewInvitation", tag = "Organizations", params(TokenPath),
  security(("bearer" = [])),
  description = "What an invitation's link shows its invitee: the organization and who invited them. Only the address it was sent \
    to may open it.",
  responses((status = 200, body = InvitationPreview), (status = 401, body = String), (status = 403, body = String),
    (status = 404, body = String)))]
async fn preview_invitation(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<TokenPath>,
) -> Result<Json<InvitationPreview>> {
  Ok(Json(api.engine.organizations.preview(&Identity::from(claims), &path.token).await?))
}

#[utoipa::path(post, path = "/invitations/{token}/accept", operation_id = "acceptInvitation", tag = "Organizations",
  params(TokenPath), security(("bearer" = [])),
  description = "Joins the organization as a member, with a space of one's own to land in. The invitation works once.",
  responses((status = 200, body = JoinedOrganization), (status = 401, body = String), (status = 403, body = String),
    (status = 404, body = String), (status = 409, body = String)))]
async fn accept_invitation(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<TokenPath>,
) -> Result<Json<JoinedOrganization>> {
  Ok(Json(api.engine.accept_invitation(&Identity::from(claims), &path.token).await?))
}

#[utoipa::path(get, path = "/orgs/{org}/audit-events", operation_id = "organizationAuditEvents", tag = "Organizations",
  params(OrgPath, AuditQuery), security(("bearer" = [])),
  description = "One page of the organization's activity log, newest first: everyone's events for its owner and admins, the \
    reader's own for other members.",
  responses((status = 200, body = AuditEventPage), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn audit_events(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<OrgPath>,
  query: StdResult<Query<AuditQuery>, QueryRejection>,
) -> Result<Json<AuditEventPage>> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  query.validate()?;
  Ok(Json(
    api
      .engine
      .organizations
      .audit_events(&Identity::from(claims), &path.org, &query)
      .await?,
  ))
}

#[utoipa::path(post, path = "/orgs/{org}/audit-events/export-token", operation_id = "organizationAuditExportToken",
  tag = "Organizations", params(OrgPath), security(("bearer" = [])),
  description = "A token that downloads the activity log once from `GET /audit-events/export`, within five minutes: a browser \
    fetches that address without the bearer token.",
  responses((status = 201, body = ExportToken), (status = 401, body = String), (status = 404)))]
async fn audit_export_token(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<OrgPath>,
) -> Result<(StatusCode, Json<ExportToken>)> {
  let token = api
    .engine
    .organizations
    .audit_export_token(&Identity::from(claims), &path.org)
    .await?;
  Ok((StatusCode::CREATED, Json(token)))
}

#[utoipa::path(get, path = "/audit-events/export", operation_id = "exportOrganizationAuditLog", tag = "Organizations",
  params(ExportQuery),
  description = "The activity log a download token was made for, as JSON Lines, newest first; the export itself is recorded. The \
    token works once.",
  responses((status = 200, content_type = "application/x-ndjson", body = String), (status = 400, body = String), (status = 404)))]
async fn audit_export(State(api): State<Api>, query: StdResult<Query<ExportQuery>, QueryRejection>) -> Result<impl IntoResponse> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  query.validate()?;
  let lines = api.engine.organizations.export_audit_log(&query.token).await?;
  let day = Timestamp::now().strftime("%Y-%m-%d");
  Ok((
    [
      (header::CONTENT_TYPE, "application/x-ndjson".to_owned()),
      (header::CACHE_CONTROL, "no-store".to_owned()),
      (
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"pairidaeza-audit-log-{day}.jsonl\""),
      ),
    ],
    lines,
  ))
}

#[utoipa::path(get, path = "/orgs/{org}/shared-logins", operation_id = "organizationSharedLogins", tag = "Organizations",
  params(OrgPath), security(("bearer" = [])),
  description = "The organization's shared logins by name, its bots, and whether this server signs in to sites for it: no \
    protected browser runs here, so it does not.",
  responses((status = 200, body = SharedLoginSettings), (status = 401, body = String), (status = 403), (status = 404)))]
async fn shared_logins(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<OrgPath>,
) -> Result<Json<SharedLoginSettings>> {
  Ok(Json(
    api.engine.organizations.shared_logins(&Identity::from(claims), &path.org).await?,
  ))
}

#[utoipa::path(post, path = "/orgs/{org}/shared-logins", operation_id = "createOrganizationSharedLogin", tag = "Organizations",
  params(OrgPath), security(("bearer" = [])), request_body = CreateSharedLogin,
  description = "Adds a site the organization's bots sign in to with one shared session, for the bots given.",
  responses((status = 201, body = SharedLogin), (status = 400, body = String), (status = 401, body = String), (status = 403),
    (status = 404)))]
async fn create_shared_login(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<OrgPath>,
  request: StdResult<Json<CreateSharedLogin>, JsonRejection>,
) -> Result<(StatusCode, Json<SharedLogin>)> {
  let request = body(request)?;
  let login = api
    .engine
    .organizations
    .create_shared_login(&Identity::from(claims), &path.org, &request)
    .await?;
  Ok((StatusCode::CREATED, Json(login)))
}

#[utoipa::path(put, path = "/orgs/{org}/shared-logins/{id}/agents", operation_id = "setOrganizationSharedLoginAgents",
  tag = "Organizations", params(ItemPath), security(("bearer" = [])), request_body = SetSharedLoginAgents,
  description = "Chooses the bots allowed to use a shared login; refused with 409 when they changed since `expectedBotIds` was read.",
  responses((status = 200, body = SharedLogin), (status = 400, body = String), (status = 401, body = String), (status = 403),
    (status = 404), (status = 409, body = String)))]
async fn set_shared_login_agents(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ItemPath>,
  request: StdResult<Json<SetSharedLoginAgents>, JsonRejection>,
) -> Result<Json<SharedLogin>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .organizations
      .set_shared_login_agents(&Identity::from(claims), &path.org, &path.id, &request)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/orgs/{org}/shared-logins/{id}/session", operation_id = "revokeOrganizationSharedLoginSession",
  tag = "Organizations", params(ItemPath), security(("bearer" = [])),
  description = "Forgets a shared login's saved session.",
  responses((status = 200, body = SharedLogin), (status = 401, body = String), (status = 403), (status = 404)))]
async fn revoke_shared_login_session(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ItemPath>,
) -> Result<Json<SharedLogin>> {
  Ok(Json(
    api
      .engine
      .organizations
      .revoke_shared_login_session(&Identity::from(claims), &path.org, &path.id)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/orgs/{org}/shared-logins/{id}", operation_id = "deleteOrganizationSharedLogin", tag = "Organizations",
  params(ItemPath), security(("bearer" = [])),
  description = "Deletes a shared login with its session.",
  responses((status = 204), (status = 401, body = String), (status = 403), (status = 404)))]
async fn delete_shared_login(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ItemPath>,
) -> Result<StatusCode> {
  api
    .engine
    .organizations
    .delete_shared_login(&Identity::from(claims), &path.org, &path.id)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}
