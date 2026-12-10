//! Authenticated HTTP storage of the caller's model API keys and of the models they run for each purpose. A stored key is never
//! answered back.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{Path, State, rejection::JsonRejection},
  http::StatusCode,
};
use pairidaezad_engine::Identity;
use protocol::{CredentialPath, ModelRole, ModelRoleChoices, ModelRoles, RolePath, SaveModelCredential, SpaceModelRoles, SpaceModels};
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for the caller's model API keys and model roles.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(save_credential, delete_credential))
    .routes(routes!(model_roles))
    .routes(routes!(save_model_role))
    .routes(routes!(space_model_roles, set_space_models))
    .routes(routes!(save_space_model_role))
}

#[utoipa::path(put, path = "/me/credentials/{id}", operation_id = "saveModelCredential", tag = "Account",
  params(("id" = String, Path, description = "Model connection identifier: a UUID")),
  security(("bearer" = [])), request_body = SaveModelCredential,
  description = "Stores the caller's API key for a model connection, replacing any stored before. The key is never answered back.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 500, body = String)))]
async fn save_credential(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<CredentialPath>,
  request: StdResult<Json<SaveModelCredential>, JsonRejection>,
) -> Result<StatusCode> {
  path.validate()?;
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  api.engine.save_connection(&Identity::from(claims), &path.id, request).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/me/credentials/{id}", operation_id = "deleteModelCredential", tag = "Account",
  params(("id" = String, Path, description = "Model connection identifier: a UUID")),
  security(("bearer" = [])), description = "Deletes the caller's API key for a model connection; deleting one not stored succeeds.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 500, body = String)))]
async fn delete_credential(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<CredentialPath>,
) -> Result<StatusCode> {
  path.validate()?;
  api.engine.credentials.delete(&Identity::from(claims), &path.id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/me/models", operation_id = "listModelRoles", tag = "Account", security(("bearer" = [])),
  description = "The models the caller runs for each purpose across their account: the main model chats run on, then its backups.",
  responses((status = 200, body = ModelRoles), (status = 401, body = String), (status = 500, body = String)))]
async fn model_roles(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<ModelRoles>> {
  Ok(Json(api.engine.credentials.roles(&Identity::from(claims)).await?))
}

#[utoipa::path(put, path = "/me/models/{role}", operation_id = "saveModelRole", tag = "Account",
  params(("role" = String, Path, description = "`main`, `approval` or `computer`")), security(("bearer" = [])),
  request_body = ModelRoleChoices,
  description = "Replaces the models the caller runs for one purpose across their account. Each choice that names a connection must \
    name one of the caller's.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 500, body = String)))]
async fn save_model_role(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<RolePath>,
  request: StdResult<Json<ModelRoleChoices>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  api
    .engine
    .credentials
    .save_role(&Identity::from(claims), path.role, &request)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/spaces/{id}/models", operation_id = "listSpaceModelRoles", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier")), security(("bearer" = [])),
  description = "Whether the space uses the caller's own choices for it instead of their account's models, and those choices.",
  responses((status = 200, body = SpaceModelRoles), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn space_model_roles(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
) -> Result<Json<SpaceModelRoles>> {
  let (overridden, roles) = api.engine.credentials.space_roles(&Identity::from(claims), &id).await?;
  Ok(Json(SpaceModelRoles { overridden, roles }))
}

#[utoipa::path(put, path = "/spaces/{id}/models", operation_id = "setSpaceModels", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier")), security(("bearer" = [])), request_body = SpaceModels,
  description = "Makes the space use the caller's own choices for it, or follow their account's models again and forget its own.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn set_space_models(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<SpaceModels>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  api
    .engine
    .credentials
    .set_space_override(&Identity::from(claims), &id, request.overridden)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path = "/spaces/{id}/models/{role}", operation_id = "saveSpaceModelRole", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier"), ("role" = String, Path, description = "`main`, `approval` or `computer`")),
  security(("bearer" = [])), request_body = ModelRoleChoices,
  description = "Replaces the models the caller runs for one purpose in the space; the space then uses its own choices. Each choice \
    that names a connection must name one of the caller's.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn save_space_model_role(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path((id, role)): Path<(String, ModelRole)>,
  request: StdResult<Json<ModelRoleChoices>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  api
    .engine
    .credentials
    .save_space_role(&Identity::from(claims), &id, role, &request)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}
