//! Real API routes and provider-backed account data.

use crate::{Claims, Decoder, Error, Result};
use axum::{
  Json, Router,
  extract::{FromRef, State},
  routing::get,
};
use axum_extra::{
  TypedHeader,
  headers::{Authorization, authorization::Bearer},
};
use openidconnect::core::CoreUserInfoClaims;
use protocol::User;
use serde::Deserialize;
use std::sync::Arc;

#[derive(Clone, Deserialize)]
pub(crate) struct AccessClaims {
  pub(crate) iss: String,
  pub(crate) sub: String,
}

#[derive(Clone)]
pub(crate) struct Api {
  pub(crate) decoder: Decoder<AccessClaims>,
  pub(crate) http: reqwest::Client,
  pub(crate) userinfo: String,
}

impl FromRef<Api> for Decoder<AccessClaims> {
  fn from_ref(input: &Api) -> Self {
    Arc::clone(&input.decoder)
  }
}

impl Api {
  pub(crate) fn router(self) -> Router {
    Router::new()
      .route("/healthz", get(Self::health))
      .route("/openapi.json", get(Self::openapi))
      .route("/api/user", get(Self::profile))
      .with_state(self)
  }

  async fn health() -> &'static str {
    "ok"
  }

  async fn openapi() -> Json<serde_json::Value> {
    Json(protocol::openapi())
  }

  async fn profile(
    State(api): State<Self>,
    Claims { claims, .. }: Claims<AccessClaims>,
    TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
  ) -> Result<Json<User>> {
    Ok(Json(api.user(&claims, bearer.token()).await?))
  }

  pub(crate) async fn user(&self, subject: &AccessClaims, token: &str) -> Result<User> {
    let response = self.http.get(&self.userinfo).bearer_auth(token).send().await?.error_for_status()?;
    let body = response.bytes().await?;
    let expected_subject = openidconnect::SubjectIdentifier::new(subject.sub.clone());
    let claims = CoreUserInfoClaims::from_json::<reqwest::Error>(&body, Some(&expected_subject))?;
    let email = claims
      .email()
      .map(|email| email.as_str().to_owned())
      .ok_or(Error::MissingProfile("email"))?;
    let username = claims.preferred_username().map(|name| name.as_str().to_owned());
    let name = claims
      .name()
      .and_then(|name| name.get(None))
      .map(|name| name.as_str().to_owned())
      .or_else(|| username.clone())
      .ok_or(Error::MissingProfile("name"))?;
    Ok(User {
      id: format!("{}|{}", subject.iss, subject.sub),
      name,
      email,
      email_verified: claims.email_verified().unwrap_or(false),
      picture: claims
        .picture()
        .and_then(|picture| picture.get(None))
        .map(|picture| picture.as_str().to_owned()),
      username,
      given_name: claims
        .given_name()
        .and_then(|name| name.get(None))
        .map(|name| name.as_str().to_owned()),
      family_name: claims
        .family_name()
        .and_then(|name| name.get(None))
        .map(|name| name.as_str().to_owned()),
      locale: claims.locale().map(ToString::to_string),
    })
  }
}
