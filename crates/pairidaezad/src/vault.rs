//! Authenticated HTTP access to the caller's vault items, in their account's vault or a space's own vault for them: list, save, reveal,
//! remove and import logins read from an export, and whether a space uses its own vault.

use axum::{
  Json,
  extract::{Path, State, rejection::JsonRejection},
  http::StatusCode,
};
use pairidaezad_engine::{Identity, VaultScope};
use protocol::{SaveVaultItem, SpaceVault, VaultImport, VaultImportResult, VaultItem, VaultValue};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for the vault.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(items, save))
    .routes(routes!(remove))
    .routes(routes!(reveal))
    .routes(routes!(import))
    .routes(routes!(space_override, set_space_override))
    .routes(routes!(space_items, space_save))
    .routes(routes!(space_remove))
    .routes(routes!(space_reveal))
    .routes(routes!(space_import))
}

#[derive(Debug, Deserialize, IntoParams)]
struct ItemPath {
  /// The item's name.
  name: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct SpacePath {
  /// The space's identifier.
  id: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct SpaceItemPath {
  /// The space's identifier.
  id: String,
  /// The item's name.
  name: String,
}

/// A save request, parsed, normalized and validated once.
fn save_request(request: Result<Json<SaveVaultItem>, JsonRejection>) -> Result<SaveVaultItem, Error> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  Ok(request)
}

/// An import request, parsed, normalized and validated once.
fn import_request(request: Result<Json<VaultImport>, JsonRejection>) -> Result<VaultImport, Error> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  Ok(request)
}

#[utoipa::path(get, path = "/me/vault/items", operation_id = "vaultItems", tag = "Vault", security(("bearer" = [])),
  description = "The items in the caller's account vault, by name: titles and previews, never a value.",
  responses((status = 200, body = [VaultItem]), (status = 401, body = String), (status = 404)))]
async fn items(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<VaultItem>>, Error> {
  Ok(Json(api.engine.vault.list(&Identity::from(claims), VaultScope::Account).await?))
}

#[utoipa::path(put, path = "/me/vault/items", operation_id = "saveVaultItem", tag = "Vault", security(("bearer" = [])),
  request_body = SaveVaultItem,
  description = "Saves an item in the caller's account vault. One without a name is new and takes a free name from its title; one \
    saved under the name keeps its value when none is given.",
  responses((status = 200, body = VaultItem), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 409, body = String)))]
async fn save(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: Result<Json<SaveVaultItem>, JsonRejection>,
) -> Result<Json<VaultItem>, Error> {
  let request = save_request(request)?;
  Ok(Json(
    api.engine.vault.save(&Identity::from(claims), VaultScope::Account, request).await?,
  ))
}

#[utoipa::path(delete, path = "/me/vault/items/{name}", operation_id = "removeVaultItem", tag = "Vault", params(ItemPath),
  security(("bearer" = [])), description = "Removes an item from the caller's account vault.",
  responses((status = 204), (status = 401, body = String), (status = 404)))]
async fn remove(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ItemPath>,
) -> Result<StatusCode, Error> {
  api
    .engine
    .vault
    .remove(&Identity::from(claims), VaultScope::Account, &path.name)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/me/vault/items/{name}/reveal", operation_id = "revealVaultItem", tag = "Vault", params(ItemPath),
  security(("bearer" = [])), description = "The value of an item in the caller's account vault, for its owner to read.",
  responses((status = 200, body = VaultValue), (status = 401, body = String), (status = 404)))]
async fn reveal(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ItemPath>,
) -> Result<Json<VaultValue>, Error> {
  Ok(Json(
    api
      .engine
      .vault
      .reveal(&Identity::from(claims), VaultScope::Account, &path.name)
      .await?,
  ))
}

#[utoipa::path(post, path = "/me/vault/import", operation_id = "importVaultLogins", tag = "Vault", security(("bearer" = [])),
  request_body = VaultImport,
  description = "Saves each login read from an export in the caller's account vault as a new item; a row that isn't saved is \
    counted with why.",
  responses((status = 200, body = VaultImportResult), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn import(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: Result<Json<VaultImport>, JsonRejection>,
) -> Result<Json<VaultImportResult>, Error> {
  let request = import_request(request)?;
  Ok(Json(
    api
      .engine
      .vault
      .import(&Identity::from(claims), VaultScope::Account, &request)
      .await?,
  ))
}

#[utoipa::path(get, path = "/spaces/{id}/vault", operation_id = "spaceVault", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), description = "Whether the space uses its own vault for the caller instead of their account's.",
  responses((status = 200, body = SpaceVault), (status = 401, body = String), (status = 404)))]
async fn space_override(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<SpaceVault>, Error> {
  Ok(Json(api.engine.vault.space_override(&Identity::from(claims), &path.id).await?))
}

#[utoipa::path(put, path = "/spaces/{id}/vault", operation_id = "setSpaceVault", tag = "Spaces", params(SpacePath),
  request_body = SpaceVault, security(("bearer" = [])),
  description = "Makes the space use its own vault for the caller, starting empty, or their account's again, deleting the space's \
    own items.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn set_space_override(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: Result<Json<SpaceVault>, JsonRejection>,
) -> Result<StatusCode, Error> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  api
    .engine
    .vault
    .set_space_override(&Identity::from(claims), &path.id, request.overridden)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/spaces/{id}/vault/items", operation_id = "spaceVaultItems", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), description = "The items in the space's own vault for the caller, by name.",
  responses((status = 200, body = [VaultItem]), (status = 401, body = String), (status = 404)))]
async fn space_items(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<Vec<VaultItem>>, Error> {
  Ok(Json(
    api.engine.vault.list(&Identity::from(claims), VaultScope::Space(&path.id)).await?,
  ))
}

#[utoipa::path(put, path = "/spaces/{id}/vault/items", operation_id = "saveSpaceVaultItem", tag = "Spaces", params(SpacePath),
  request_body = SaveVaultItem, security(("bearer" = [])),
  description = "Saves an item in the space's own vault for the caller, while the space uses its own vault.",
  responses((status = 200, body = VaultItem), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 409, body = String)))]
async fn space_save(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: Result<Json<SaveVaultItem>, JsonRejection>,
) -> Result<Json<VaultItem>, Error> {
  let request = save_request(request)?;
  Ok(Json(
    api
      .engine
      .vault
      .save(&Identity::from(claims), VaultScope::Space(&path.id), request)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/spaces/{id}/vault/items/{name}", operation_id = "removeSpaceVaultItem", tag = "Spaces",
  params(SpaceItemPath), security(("bearer" = [])), description = "Removes an item from the space's own vault for the caller.",
  responses((status = 204), (status = 401, body = String), (status = 404)))]
async fn space_remove(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpaceItemPath>,
) -> Result<StatusCode, Error> {
  api
    .engine
    .vault
    .remove(&Identity::from(claims), VaultScope::Space(&path.id), &path.name)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/spaces/{id}/vault/items/{name}/reveal", operation_id = "revealSpaceVaultItem", tag = "Spaces",
  params(SpaceItemPath), security(("bearer" = [])), description = "The value of an item in the space's own vault for the caller.",
  responses((status = 200, body = VaultValue), (status = 401, body = String), (status = 404)))]
async fn space_reveal(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpaceItemPath>,
) -> Result<Json<VaultValue>, Error> {
  Ok(Json(
    api
      .engine
      .vault
      .reveal(&Identity::from(claims), VaultScope::Space(&path.id), &path.name)
      .await?,
  ))
}

#[utoipa::path(post, path = "/spaces/{id}/vault/import", operation_id = "importSpaceVaultLogins", tag = "Spaces", params(SpacePath),
  request_body = VaultImport, security(("bearer" = [])),
  description = "Saves each login read from an export in the space's own vault for the caller, while the space uses its own vault.",
  responses((status = 200, body = VaultImportResult), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 409, body = String)))]
async fn space_import(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: Result<Json<VaultImport>, JsonRejection>,
) -> Result<Json<VaultImportResult>, Error> {
  let request = import_request(request)?;
  Ok(Json(
    api
      .engine
      .vault
      .import(&Identity::from(claims), VaultScope::Space(&path.id), &request)
      .await?,
  ))
}
