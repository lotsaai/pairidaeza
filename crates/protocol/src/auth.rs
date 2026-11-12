//! Authenticated user profile contract.

use serde::{Deserialize, Serialize};
use utoipa::{ToResponse, ToSchema};
use validator::Validate;

/// Profile returned for the authenticated user.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, ToResponse, ToSchema, Validate)]
#[serde(rename_all = "camelCase")]
pub struct User {
  /// Identity qualified by issuer and subject.
  #[validate(length(min = 1))]
  pub id: String,
  /// Display name.
  #[validate(length(min = 1))]
  pub name: String,
  /// Email address supplied by the identity provider.
  #[validate(length(min = 1))]
  pub email: String,
  /// Whether the identity provider verified the email address.
  pub email_verified: bool,
  /// Profile picture URL, when supplied by the identity provider.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub picture: Option<String>,
  /// Preferred username, when supplied by the identity provider.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub username: Option<String>,
  /// Given name, when supplied by the identity provider.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub given_name: Option<String>,
  /// Family name, when supplied by the identity provider.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub family_name: Option<String>,
  /// Locale, when supplied by the identity provider.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub locale: Option<String>,
}

#[cfg(test)]
mod tests {
  use super::User;
  use serde_json::json;
  use utoipa::PartialSchema;
  use validator::Validate;

  #[test]
  fn profile_serialization_and_schema_match_client_contract() {
    let profile = json!({
      "id": "https://issuer.example|subject",
      "name": "Ada Lovelace",
      "email": "ada@example.com",
      "emailVerified": true,
      "picture": "https://example.com/ada.png",
      "username": "ada",
      "givenName": "Ada",
      "familyName": "Lovelace",
      "locale": "en"
    });
    let user: User = serde_json::from_value(profile.clone()).unwrap();
    user.validate().unwrap();
    assert_eq!(serde_json::to_value(&user).unwrap(), profile);

    let schema = serde_json::to_value(User::schema()).unwrap();
    assert!(schema["properties"]["emailVerified"].is_object());
    assert!(schema["properties"]["givenName"].is_object());
    assert!(schema["properties"]["familyName"].is_object());
    assert!(schema["required"].as_array().unwrap().contains(&json!("emailVerified")));
    assert!(!schema["required"].as_array().unwrap().contains(&json!("picture")));

    let mut without_optional = user.clone();
    without_optional.picture = None;
    without_optional.username = None;
    without_optional.given_name = None;
    without_optional.family_name = None;
    without_optional.locale = None;
    assert_eq!(
      serde_json::to_value(&without_optional).unwrap(),
      json!({
        "id": "https://issuer.example|subject",
        "name": "Ada Lovelace",
        "email": "ada@example.com",
        "emailVerified": true
      })
    );
    let decoded: User = serde_json::from_value(serde_json::to_value(&without_optional).unwrap()).unwrap();
    assert_eq!(decoded, without_optional);

    let mut invalid = user;
    invalid.id.clear();
    invalid.name.clear();
    invalid.email.clear();
    let errors = invalid.validate().unwrap_err();
    assert!(errors.field_errors().contains_key("id"));
    assert!(errors.field_errors().contains_key("name"));
    assert!(errors.field_errors().contains_key("email"));
  }
}
