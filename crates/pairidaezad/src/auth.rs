//! Provider-backed account operations.
use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};
use axum::{Json, extract::State};
use axum_extra::{
  TypedHeader,
  headers::{Authorization, authorization::Bearer},
};
use openidconnect::core::CoreUserInfoClaims;
use protocol::User;
use reqwest::StatusCode;
use utoipa_axum::{router::OpenApiRouter, routes};

pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new().routes(routes!(profile))
}

impl Api {
  pub(crate) async fn user(&self, subject: &AccessClaims, token: &str) -> Result<User> {
    let response = self.http.get(&self.userinfo).bearer_auth(token).send().await?;
    if response.status() == StatusCode::UNAUTHORIZED {
      return Err(Error::RejectedToken);
    }
    let response = response.error_for_status()?;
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

#[utoipa::path(get, path = "/user", operation_id = "currentUser", tag = "Authentication",
  security(("bearer" = [])),
  responses((status = 200, response = inline(User)), (status = 401, body = String), (status = 502, body = String)))]
async fn profile(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
) -> Result<Json<User>> {
  Ok(Json(api.user(&claims, bearer.token()).await?))
}
