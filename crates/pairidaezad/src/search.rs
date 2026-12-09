//! Authenticated HTTP search of a space's messages.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{Path, Query, State, rejection::QueryRejection},
};
use pairidaezad_engine::Identity;
use protocol::{SearchQuery, SearchResults};
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for searching a space.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new().routes(routes!(search_space))
}

#[utoipa::path(get, path = "/spaces/{id}/search", operation_id = "searchSpace", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier"), SearchQuery), security(("bearer" = [])),
  description = "The space's messages that hold every word of the query, in any form, best match first.",
  responses((status = 200, body = SearchResults), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 500, body = String)))]
async fn search_space(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  query: StdResult<Query<SearchQuery>, QueryRejection>,
) -> Result<Json<SearchResults>> {
  let Query(mut query) = query.map_err(Error::InvalidQuery)?;
  query.normalize();
  query.validate()?;
  Ok(Json(api.engine.transcripts.search(&Identity::from(claims), &id, query).await?))
}
