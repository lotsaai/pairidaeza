//! The identity provider's UserInfo endpoint: the profile behind a verified access token, as a [`User`].

use std::sync::Arc;

use openidconnect::{SubjectIdentifier, core::CoreProviderMetadata, core::CoreUserInfoClaims};
use protocol::User;
use reqwest::{Client, Error as HttpError, StatusCode};
use tokio::sync::OnceCell;
use url::Url;

use crate::{Error, Identity, Result};

/// Asks the identity provider's UserInfo endpoint for the profile of the person an access token belongs to. The endpoint comes from
/// the issuer's discovery document, fetched at the first use and kept once it was read; a discovery that fails is tried again at the
/// next use, so nothing contacts the identity provider until an operation needs it.
#[derive(Clone, Debug)]
pub struct UserInfo {
  http: Client,
  issuer: String,
  endpoint: Arc<OnceCell<Url>>,
}

impl UserInfo {
  /// Asks the identity provider `issuer` through `http`, without accessing either.
  #[must_use]
  pub fn new(http: Client, issuer: String) -> Self {
    Self {
      http,
      issuer,
      endpoint: Arc::new(OnceCell::new()),
    }
  }

  async fn endpoint(&self) -> Result<&Url> {
    self.endpoint.get_or_try_init(|| self.discover()).await
  }

  async fn discover(&self) -> Result<Url> {
    let failed = |source| Error::Discovery {
      issuer: self.issuer.clone(),
      source,
    };
    let metadata: CoreProviderMetadata = self
      .http
      .get(format!("{}/.well-known/openid-configuration", self.issuer.trim_end_matches('/')))
      .send()
      .await
      .map_err(failed)?
      .error_for_status()
      .map_err(failed)?
      .json()
      .await
      .map_err(failed)?;
    if metadata.issuer().as_str() != self.issuer {
      return Err(Error::IssuerMismatch {
        issuer: self.issuer.clone(),
      });
    }
    Ok(
      metadata
        .userinfo_endpoint()
        .ok_or_else(|| Error::MissingUserInfo {
          issuer: self.issuer.clone(),
        })?
        .url()
        .clone(),
    )
  }

  /// The profile of `identity`, whose access token is `token`: the user's id is its issuer and subject, its name the provider's,
  /// else its preferred username, and an email the provider does not say it verified is unverified.
  pub(crate) async fn profile(&self, identity: &Identity, token: &str) -> Result<User> {
    let endpoint = self.endpoint().await?;
    let response = self
      .http
      .get(endpoint.clone())
      .bearer_auth(token)
      .send()
      .await
      .map_err(Error::UserInfoRequest)?;
    if response.status() == StatusCode::UNAUTHORIZED {
      return Err(Error::RejectedToken);
    }
    let body = response
      .error_for_status()
      .map_err(Error::UserInfoRequest)?
      .bytes()
      .await
      .map_err(Error::UserInfoRequest)?;
    let subject = SubjectIdentifier::new(identity.subject.clone());
    let claims = CoreUserInfoClaims::from_json::<HttpError>(&body, Some(&subject)).map_err(Error::UserInfo)?;
    let email = claims
      .email()
      .map(|email| email.as_str().to_owned())
      .ok_or(Error::MissingProfile { claim: "email" })?;
    let username = claims.preferred_username().map(|name| name.as_str().to_owned());
    let name = claims
      .name()
      .and_then(|name| name.get(None))
      .map(|name| name.as_str().to_owned())
      .or_else(|| username.clone())
      .ok_or(Error::MissingProfile { claim: "name" })?;
    Ok(User {
      id: format!("{}|{}", identity.issuer, identity.subject),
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

#[cfg(test)]
mod tests {
  use std::env;

  use super::*;

  fn caller() -> Identity {
    Identity {
      issuer: "issuer".into(),
      subject: "subject".into(),
    }
  }

  #[tokio::test]
  async fn an_unreachable_issuer_fails_each_use_with_a_discovery_error() {
    let userinfo = UserInfo::new(Client::new(), "http://127.0.0.1:1".to_owned());
    for _ in 0..2 {
      let profile = userinfo.profile(&caller(), "token").await;
      assert!(matches!(profile, Err(Error::Discovery { .. })), "{profile:?}");
    }
    assert!(userinfo.endpoint.get().is_none(), "a failed discovery is not kept");
  }

  #[tokio::test]
  async fn the_configured_issuer_is_discovered_and_refuses_a_token_it_did_not_issue() {
    let issuer = env::var("PAIRIDAEZA_AUTH__ISSUER").expect("the configured identity provider");
    let userinfo = UserInfo::new(Client::new(), issuer);
    let profile = userinfo.profile(&caller(), "not-an-access-token").await;
    assert!(matches!(profile, Err(Error::RejectedToken)), "{profile:?}");
    assert!(userinfo.endpoint.get().is_some(), "the discovered endpoint is kept");
  }
}
