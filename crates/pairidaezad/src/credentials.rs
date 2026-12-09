//! Authenticated HTTP storage of the caller's model API keys. A stored key is never answered back.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{Path, State, rejection::JsonRejection},
  http::StatusCode,
};
use pairidaezad_engine::Identity;
use protocol::{CredentialPath, SaveModelCredential};
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for the caller's model API keys.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new().routes(routes!(save_credential, delete_credential))
}

#[utoipa::path(put, path = "/me/credentials/{id}", operation_id = "saveModelCredential", tag = "Account",
  params(("id" = String, Path, description = "Model connection identifier: 1 to 64 ASCII letters, digits, `.`, `_` or `-`")),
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
  api.engine.credentials.save(&Identity::from(claims), &path.id, request).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/me/credentials/{id}", operation_id = "deleteModelCredential", tag = "Account",
  params(("id" = String, Path, description = "Model connection identifier: 1 to 64 ASCII letters, digits, `.`, `_` or `-`")),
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
