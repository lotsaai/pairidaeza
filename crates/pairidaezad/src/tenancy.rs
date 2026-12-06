//! Authenticated access to the organizations and spaces a user belongs to.

use axum::{
  Json,
  extract::{Path, State, rejection::JsonRejection},
  http::StatusCode,
};
use axum_extra::{
  TypedHeader,
  headers::{Authorization, authorization::Bearer},
};
use pairidaezad_engine::{Identity, TenancyService};
use protocol::{Create, Organization, Rename, Space, User};
use std::result::Result as StdResult;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(organizations, create_organization))
    .routes(routes!(rename_organization, delete_organization))
    .routes(routes!(create_space))
    .routes(routes!(rename_space, delete_space))
}

impl Api {
  /// Records the verified identity (its personal organization on first sight) and returns the organizations it belongs to.
  pub(crate) async fn organizations(&self, claims: &AccessClaims, profile: &User) -> Result<Vec<Organization>> {
    let identity = Identity::from(claims.clone());
    let mut client = self.pool.get().await?;
    let mut tenancy = TenancyService::new(&mut client);
    let user_id = tenancy.ensure_user(&identity, profile).await?;
    Ok(tenancy.organizations(&user_id).await?)
  }
}

fn create_request(request: StdResult<Json<Create>, JsonRejection>) -> Result<Create> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  Ok(request)
}

fn rename_request(request: StdResult<Json<Rename>, JsonRejection>) -> Result<Rename> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  Ok(request)
}

#[utoipa::path(get, path = "/orgs", operation_id = "listOrganizations", tag = "Organizations",
  security(("bearer" = [])),
  responses((status = 200, body = [Organization]), (status = 401, body = String), (status = 500, body = String), (status = 502, body = String)))]
async fn organizations(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
) -> Result<Json<Vec<Organization>>> {
  let profile = api.user(&claims, bearer.token()).await?;
  Ok(Json(api.organizations(&claims, &profile).await?))
}

#[utoipa::path(post, path = "/orgs", operation_id = "createOrganization", tag = "Organizations",
  security(("bearer" = [])), request_body = Create,
  responses((status = 201, body = Organization), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn create_organization(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<Create>, JsonRejection>,
) -> Result<(StatusCode, Json<Organization>)> {
  let request = create_request(request)?;
  let mut client = api.pool.get().await?;
  let organization = TenancyService::new(&mut client)
    .create_organization(&Identity::from(claims), request)
    .await?;
  Ok((StatusCode::CREATED, Json(organization)))
}

#[utoipa::path(put, path = "/orgs/{org}", operation_id = "renameOrganization", tag = "Organizations",
  params(("org" = String, Path, description = "Organization identifier")), security(("bearer" = [])), request_body = Rename,
  responses((status = 200, body = Organization), (status = 400, body = String), (status = 401, body = String), (status = 403), (status = 404), (status = 409, body = Organization), (status = 500, body = String)))]
async fn rename_organization(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(org): Path<String>,
  request: StdResult<Json<Rename>, JsonRejection>,
) -> Result<Json<Organization>> {
  let request = rename_request(request)?;
  let mut client = api.pool.get().await?;
  let organization = TenancyService::new(&mut client)
    .rename_organization(&Identity::from(claims), &org, request)
    .await?;
  Ok(Json(organization))
}

#[utoipa::path(delete, path = "/orgs/{org}", operation_id = "deleteOrganization", tag = "Organizations",
  params(("org" = String, Path, description = "Organization identifier")), security(("bearer" = [])),
  responses((status = 204), (status = 401, body = String), (status = 403), (status = 404), (status = 409, body = String), (status = 500, body = String)))]
async fn delete_organization(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(org): Path<String>,
) -> Result<StatusCode> {
  let mut client = api.pool.get().await?;
  TenancyService::new(&mut client)
    .delete_organization(&Identity::from(claims), &org)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/orgs/{org}/spaces", operation_id = "createSpace", tag = "Spaces",
  params(("org" = String, Path, description = "Organization identifier")), security(("bearer" = [])), request_body = Create,
  responses((status = 201, body = Space), (status = 400, body = String), (status = 401, body = String), (status = 403), (status = 404), (status = 500, body = String)))]
async fn create_space(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(org): Path<String>,
  request: StdResult<Json<Create>, JsonRejection>,
) -> Result<(StatusCode, Json<Space>)> {
  let request = create_request(request)?;
  let mut client = api.pool.get().await?;
  let space = TenancyService::new(&mut client)
    .create_space(&Identity::from(claims), &org, request)
    .await?;
  Ok((StatusCode::CREATED, Json(space)))
}

#[utoipa::path(put, path = "/orgs/{org}/spaces/{space}", operation_id = "renameSpace", tag = "Spaces",
  params(("org" = String, Path, description = "Organization identifier"), ("space" = String, Path, description = "Space identifier")),
  security(("bearer" = [])), request_body = Rename,
  responses((status = 200, body = Space), (status = 400, body = String), (status = 401, body = String), (status = 403), (status = 404), (status = 409, body = Space), (status = 500, body = String)))]
async fn rename_space(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path((org, space)): Path<(String, String)>,
  request: StdResult<Json<Rename>, JsonRejection>,
) -> Result<Json<Space>> {
  let request = rename_request(request)?;
  let mut client = api.pool.get().await?;
  let space = TenancyService::new(&mut client)
    .rename_space(&Identity::from(claims), &org, &space, request)
    .await?;
  Ok(Json(space))
}

#[utoipa::path(delete, path = "/orgs/{org}/spaces/{space}", operation_id = "deleteSpace", tag = "Spaces",
  params(("org" = String, Path, description = "Organization identifier"), ("space" = String, Path, description = "Space identifier")),
  security(("bearer" = [])),
  responses((status = 204), (status = 401, body = String), (status = 403), (status = 404), (status = 409, body = String), (status = 500, body = String)))]
async fn delete_space(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path((org, space)): Path<(String, String)>,
) -> Result<StatusCode> {
  let mut client = api.pool.get().await?;
  TenancyService::new(&mut client)
    .delete_space(&Identity::from(claims), &org, &space)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}
