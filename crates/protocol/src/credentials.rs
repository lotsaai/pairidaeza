//! HTTP representations of a user's model API keys. A key goes in and never comes back out.

use std::fmt::{Debug, Formatter, Result as FmtResult};

use lazy_regex::{Lazy, Regex, lazy_regex};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::{Validate, ValidationError};

/// A model API key holds at most this many characters once trimmed.
pub const API_KEY_MAX: usize = 8192;

/// A model connection identifier: 1 to 64 ASCII letters, digits, `.`, `_` or `-`.
static CREDENTIAL_ID: Lazy<Regex> = lazy_regex!(r"^[A-Za-z0-9._-]{1,64}$");

/// An absolute `http` or `https` URL.
static HTTP_URL: Lazy<Regex> = lazy_regex!(r"^[hH][tT][tT][pP][sS]?://");

/// The model connection a stored key belongs to, as the request path names it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Validate)]
pub struct CredentialPath {
  /// The connection's identifier, scoped to the caller: 1 to 64 ASCII letters, digits, `.`, `_` or `-`.
  #[validate(regex(path = *CREDENTIAL_ID))]
  pub id: String,
}

/// A model API key to store for one of the caller's model connections, replacing any stored before.
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[validate(schema(function = "api_key_length", skip_on_field_errors = false))]
pub struct SaveModelCredential {
  /// The connection's provider, 1 to 64 characters.
  #[validate(length(min = 1, max = 64))]
  pub provider: String,
  /// For an OpenAI-compatible connection, the absolute `http` or `https` URL of its API, at most 2048 characters.
  #[validate(length(max = 2048), url, regex(path = *HTTP_URL))]
  pub base_url: Option<String>,
  /// The API key, 1 to 8192 characters once trimmed. Never answered back.
  pub api_key: String,
}

impl SaveModelCredential {
  /// Trims the API key before validation.
  pub fn normalize(&mut self) {
    self.api_key = self.api_key.trim().to_owned();
  }
}

/// Checks the key's length without the derived validators, which copy the checked value into their error.
fn api_key_length(request: &SaveModelCredential) -> Result<(), ValidationError> {
  if (1..=API_KEY_MAX).contains(&request.api_key.chars().count()) {
    Ok(())
  } else {
    Err(ValidationError::new("api_key_length"))
  }
}

impl Debug for SaveModelCredential {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("SaveModelCredential")
      .field("provider", &self.provider)
      .field("base_url", &self.base_url)
      .field("api_key", &"<redacted>")
      .finish()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn request(api_key: &str) -> SaveModelCredential {
    let mut request = SaveModelCredential {
      provider: "openai".into(),
      base_url: None,
      api_key: api_key.into(),
    };
    request.normalize();
    request
  }

  #[test]
  fn a_key_holds_one_to_8192_characters_once_trimmed() {
    request("  sk-kept  ").validate().unwrap();
    assert_eq!(request("  sk-kept  ").api_key, "sk-kept");
    assert!(request("   ").validate().is_err());
    request(&"é".repeat(API_KEY_MAX)).validate().unwrap();
    assert!(request(&"é".repeat(API_KEY_MAX + 1)).validate().is_err());
  }

  #[test]
  fn a_rejected_key_is_not_in_the_validation_error() {
    let error = request(&"k".repeat(API_KEY_MAX + 1)).validate().unwrap_err();
    assert!(!format!("{error:?}").contains("kkkk"));
  }

  #[test]
  fn debug_output_hides_the_key() {
    assert!(!format!("{:?}", request("sk-secret")).contains("sk-secret"));
  }

  #[test]
  fn a_base_url_is_an_absolute_http_url() {
    let with = |base_url: &str| SaveModelCredential {
      base_url: Some(base_url.into()),
      ..request("sk")
    };
    with("https://api.example.com/v1").validate().unwrap();
    assert!(with("ftp://api.example.com").validate().is_err());
    assert!(with("api.example.com").validate().is_err());
  }

  #[test]
  fn a_connection_id_is_one_to_64_ascii_letters_digits_dots_underscores_or_dashes() {
    let path = |id: &str| CredentialPath { id: id.into() };
    path("anthropic-1").validate().unwrap();
    path("cred_deepseek.2").validate().unwrap();
    assert!(path("").validate().is_err());
    assert!(path(&"a".repeat(65)).validate().is_err());
    assert!(path("a/b").validate().is_err());
  }
}
