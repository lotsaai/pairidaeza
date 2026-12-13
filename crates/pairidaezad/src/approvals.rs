//! Authenticated HTTP access to how much the caller's bots ask before acting and the rules that decide single actions, in the caller's
//! account or in a space that has its own for them, and to their spending limit and payments.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{Path, State, rejection::JsonRejection},
  http::StatusCode,
};
use pairidaezad_engine::{ApprovalsScope, Identity};
use protocol::{
  ApprovalModeSettings, ApprovalRule, BUILTIN_TOOL_NAMES, SaveApprovalRule, SetApprovalMode, SetSpendingLimit, SpaceApprovals,
  SpendingPayment, SpendingStatus,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for approvals and spending.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(tools))
    .routes(routes!(mode, set_mode))
    .routes(routes!(rules, save_rule))
    .routes(routes!(remove_rule))
    .routes(routes!(space_override, set_space_override))
    .routes(routes!(space_mode, set_space_mode))
    .routes(routes!(space_rules, save_space_rule))
    .routes(routes!(remove_space_rule))
    .routes(routes!(spending, set_spending))
    .routes(routes!(payments))
}

#[derive(Debug, Deserialize, IntoParams)]
struct RulePath {
  /// The rule's identifier.
  id: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct SpacePath {
  /// The space's identifier.
  id: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct SpaceRulePath {
  /// The space's identifier.
  id: String,
  /// The rule's identifier.
  rule: String,
}

/// A rule request, parsed, normalized and validated once.
fn rule_request(request: StdResult<Json<SaveApprovalRule>, JsonRejection>) -> Result<SaveApprovalRule> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  Ok(request)
}

#[utoipa::path(get, path = "/approvals/tools", operation_id = "approvalTools", tag = "Approvals", security(("bearer" = [])),
  description = "The built-in tools a rule can name.",
  responses((status = 200, body = [String]), (status = 401, body = String)))]
async fn tools(_: Claims<AccessClaims>) -> Json<&'static [&'static str]> {
  Json(&BUILTIN_TOOL_NAMES)
}

#[utoipa::path(get, path = "/me/approvals/mode", operation_id = "approvalMode", tag = "Approvals", security(("bearer" = [])),
  description = "How much the caller's bots ask before acting, Auto until they choose, and whether an approval model is set.",
  responses((status = 200, body = ApprovalModeSettings), (status = 401, body = String), (status = 404)))]
async fn mode(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<ApprovalModeSettings>> {
  Ok(Json(
    api.engine.approvals.mode(&Identity::from(claims), ApprovalsScope::Account).await?,
  ))
}

#[utoipa::path(put, path = "/me/approvals/mode", operation_id = "setApprovalMode", tag = "Approvals", security(("bearer" = [])),
  request_body = SetApprovalMode, description = "Sets how much the caller's bots ask before acting.",
  responses((status = 200, body = ApprovalModeSettings), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn set_mode(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<SetApprovalMode>, JsonRejection>,
) -> Result<Json<ApprovalModeSettings>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  Ok(Json(
    api
      .engine
      .approvals
      .set_mode(&Identity::from(claims), ApprovalsScope::Account, request.mode)
      .await?,
  ))
}

#[utoipa::path(get, path = "/me/approvals/rules", operation_id = "approvalRules", tag = "Approvals", security(("bearer" = [])),
  description = "The caller's approval rules, oldest first.",
  responses((status = 200, body = [ApprovalRule]), (status = 401, body = String), (status = 404)))]
async fn rules(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<ApprovalRule>>> {
  Ok(Json(
    api.engine.approvals.rules(&Identity::from(claims), ApprovalsScope::Account).await?,
  ))
}

#[utoipa::path(put, path = "/me/approvals/rules", operation_id = "saveApprovalRule", tag = "Approvals", security(("bearer" = [])),
  request_body = SaveApprovalRule,
  description = "Saves a rule in place of any rule on the same match: a tool, app or site ignoring case, a connection's action exactly. \
    A tool the person approves every time cannot be always allowed.",
  responses((status = 200, body = ApprovalRule), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn save_rule(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<SaveApprovalRule>, JsonRejection>,
) -> Result<Json<ApprovalRule>> {
  let request = rule_request(request)?;
  Ok(Json(
    api
      .engine
      .approvals
      .save_rule(&Identity::from(claims), ApprovalsScope::Account, &request)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/me/approvals/rules/{id}", operation_id = "removeApprovalRule", tag = "Approvals",
  params(RulePath), security(("bearer" = [])), description = "Removes one of the caller's approval rules.",
  responses((status = 204), (status = 401, body = String), (status = 404)))]
async fn remove_rule(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<RulePath>,
) -> Result<StatusCode> {
  api
    .engine
    .approvals
    .remove_rule(&Identity::from(claims), ApprovalsScope::Account, &path.id)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/spaces/{id}/approvals", operation_id = "spaceApprovals", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), description = "Whether the space uses its own approvals for the caller instead of their account's.",
  responses((status = 200, body = SpaceApprovals), (status = 401, body = String), (status = 404)))]
async fn space_override(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<SpaceApprovals>> {
  Ok(Json(api.engine.approvals.space_override(&Identity::from(claims), &path.id).await?))
}

#[utoipa::path(put, path = "/spaces/{id}/approvals", operation_id = "setSpaceApprovals", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), request_body = SpaceApprovals,
  description = "Makes the space use its own approvals for the caller, starting from their account's, or follow their account's again \
    and forget its own.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn set_space_override(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<SpaceApprovals>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  api
    .engine
    .approvals
    .set_space_override(&Identity::from(claims), &path.id, request.overridden)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/spaces/{id}/approvals/mode", operation_id = "spaceApprovalMode", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), description = "The space's own approval mode for the caller, and whether an approval model is set there.",
  responses((status = 200, body = ApprovalModeSettings), (status = 401, body = String), (status = 404)))]
async fn space_mode(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<ApprovalModeSettings>> {
  Ok(Json(
    api
      .engine
      .approvals
      .mode(&Identity::from(claims), ApprovalsScope::Space(&path.id))
      .await?,
  ))
}

#[utoipa::path(put, path = "/spaces/{id}/approvals/mode", operation_id = "setSpaceApprovalMode", tag = "Spaces",
  params(SpacePath), security(("bearer" = [])), request_body = SetApprovalMode,
  description = "Sets the space's own approval mode for the caller.",
  responses((status = 200, body = ApprovalModeSettings), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn set_space_mode(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<SetApprovalMode>, JsonRejection>,
) -> Result<Json<ApprovalModeSettings>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  Ok(Json(
    api
      .engine
      .approvals
      .set_mode(&Identity::from(claims), ApprovalsScope::Space(&path.id), request.mode)
      .await?,
  ))
}

#[utoipa::path(get, path = "/spaces/{id}/approvals/rules", operation_id = "spaceApprovalRules", tag = "Spaces",
  params(SpacePath), security(("bearer" = [])), description = "The space's own approval rules for the caller, oldest first.",
  responses((status = 200, body = [ApprovalRule]), (status = 401, body = String), (status = 404)))]
async fn space_rules(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<Vec<ApprovalRule>>> {
  Ok(Json(
    api
      .engine
      .approvals
      .rules(&Identity::from(claims), ApprovalsScope::Space(&path.id))
      .await?,
  ))
}

#[utoipa::path(put, path = "/spaces/{id}/approvals/rules", operation_id = "saveSpaceApprovalRule", tag = "Spaces",
  params(SpacePath), security(("bearer" = [])), request_body = SaveApprovalRule,
  description = "Saves a rule in the space's own approvals for the caller, in place of any rule on the same match.",
  responses((status = 200, body = ApprovalRule), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn save_space_rule(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<SaveApprovalRule>, JsonRejection>,
) -> Result<Json<ApprovalRule>> {
  let request = rule_request(request)?;
  Ok(Json(
    api
      .engine
      .approvals
      .save_rule(&Identity::from(claims), ApprovalsScope::Space(&path.id), &request)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/spaces/{id}/approvals/rules/{rule}", operation_id = "removeSpaceApprovalRule", tag = "Spaces",
  params(SpaceRulePath), security(("bearer" = [])), description = "Removes one of the space's own approval rules for the caller.",
  responses((status = 204), (status = 401, body = String), (status = 404)))]
async fn remove_space_rule(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpaceRulePath>,
) -> Result<StatusCode> {
  api
    .engine
    .approvals
    .remove_rule(&Identity::from(claims), ApprovalsScope::Space(&path.id), &path.rule)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/me/spending-limit", operation_id = "spendingLimit", tag = "Approvals", security(("bearer" = [])),
  description = "The caller's spending limit and what counts against it now; shown once a limit is set or a bot has paid.",
  responses((status = 200, body = SpendingStatus), (status = 401, body = String), (status = 404)))]
async fn spending(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<SpendingStatus>> {
  Ok(Json(api.engine.approvals.spending(&Identity::from(claims)).await?))
}

#[utoipa::path(put, path = "/me/spending-limit", operation_id = "setSpendingLimit", tag = "Approvals", security(("bearer" = [])),
  request_body = SetSpendingLimit,
  description = "Sets the caller's spending limit, or removes it with null. Changing it keeps what was spent; a limit that never resets \
    starts counting when it is set.",
  responses((status = 200, body = SpendingStatus), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn set_spending(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<SetSpendingLimit>, JsonRejection>,
) -> Result<Json<SpendingStatus>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(Json(
    api.engine.approvals.set_spending_limit(&Identity::from(claims), &request).await?,
  ))
}

#[utoipa::path(get, path = "/me/spending-limit/payments", operation_id = "spendingPayments", tag = "Approvals",
  security(("bearer" = [])), description = "The caller's latest 50 payments that count, newest first.",
  responses((status = 200, body = [SpendingPayment]), (status = 401, body = String), (status = 404)))]
async fn payments(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<SpendingPayment>>> {
  Ok(Json(api.engine.approvals.payments(&Identity::from(claims)).await?))
}
