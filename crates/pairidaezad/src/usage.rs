//! Authenticated HTTP access to the caller's own model usage: what their runs used, as each provider counted it.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{Query, State, rejection::QueryRejection},
};
use pairidaezad_engine::Identity;
use protocol::{UsageBreakdown, UsageQuery};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for the caller's usage.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new().routes(routes!(usage_breakdown))
}

#[utoipa::path(get, path = "/me/usage", operation_id = "usageBreakdown", tag = "Usage", security(("bearer" = [])), params(UsageQuery),
  description = "The caller's own model usage in every space they belong to, or in `spaceId`, over the range's days in their time zone: \
    totals, models, routines and each day (each month for an all-time history longer than two months), narrowed to `botId`, \
    `provider` and `model`. The bot and model lists cover the range whatever is selected. A space the caller does not belong to is 404.",
  responses((status = 200, body = UsageBreakdown), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn usage_breakdown(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  query: StdResult<Query<UsageQuery>, QueryRejection>,
) -> Result<Json<UsageBreakdown>> {
  let Query(query) = query.map_err(Error::InvalidQuery)?;
  Ok(Json(api.engine.usage.breakdown(&Identity::from(claims), &query).await?))
}
