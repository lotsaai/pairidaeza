//! Authenticated HTTP access to where the caller's bots get computers: whether this deployment runs them, and the computers and
//! phones the caller paired to their account. A device's token is answered once, when it pairs.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{Path, State, rejection::JsonRejection},
  http::StatusCode,
};
use pairidaezad_engine::Identity;
use protocol::{ComputerSetup, NO_SANDBOX_PROVIDER, PairDevice, PairedDevice, UserDeviceList};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for the caller's computers and devices.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(computer_setup))
    .routes(routes!(devices, pair_device))
    .routes(routes!(remove_device))
}

#[derive(Debug, Deserialize, IntoParams)]
struct IdPath {
  /// The device's identifier.
  id: String,
}

#[utoipa::path(get, path = "/me/computers", operation_id = "computerSetup", tag = "Computers", security(("bearer" = [])),
  description = "Whether this deployment runs computers for bots, and whether it shows its computer settings. No sandbox provider runs \
    computers here, so the provider is `none`.",
  responses((status = 200, body = ComputerSetup), (status = 401, body = String)))]
async fn computer_setup(State(api): State<Api>, _claims: Claims<AccessClaims>) -> Json<ComputerSetup> {
  Json(ComputerSetup {
    sandbox_provider: NO_SANDBOX_PROVIDER.to_owned(),
    computer_settings_enabled: api.computer_settings_enabled,
  })
}

#[utoipa::path(get, path = "/me/devices", operation_id = "userDevices", tag = "Computers", security(("bearer" = [])),
  description = "The computers and phones paired to the caller's account, oldest first.",
  responses((status = 200, body = UserDeviceList), (status = 401, body = String)))]
async fn devices(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<UserDeviceList>> {
  Ok(Json(api.engine.accounts.devices(&Identity::from(claims)).await?))
}

#[utoipa::path(post, path = "/me/devices", operation_id = "pairDevice", tag = "Computers", security(("bearer" = [])),
  request_body = PairDevice,
  description = "Pairs a device with the caller's account: an Android phone as a phone, any other platform as a computer. The answer \
    is the only one that holds the device's token: the server keeps its hash. A person pairs at most ten of each kind.",
  responses((status = 201, body = PairedDevice), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 409, body = String)))]
async fn pair_device(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<PairDevice>, JsonRejection>,
) -> Result<(StatusCode, Json<PairedDevice>)> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  let paired = api.engine.accounts.pair_device(&Identity::from(claims), &request).await?;
  Ok((StatusCode::CREATED, Json(paired)))
}

#[utoipa::path(delete, path = "/me/devices/{id}", operation_id = "removeDevice", tag = "Computers", security(("bearer" = [])),
  params(IdPath),
  description = "Removes one of the caller's devices: its token stops working.",
  responses((status = 204), (status = 401, body = String), (status = 404)))]
async fn remove_device(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<IdPath>,
) -> Result<StatusCode> {
  api.engine.accounts.remove_device(&Identity::from(claims), &path.id).await?;
  Ok(StatusCode::NO_CONTENT)
}
