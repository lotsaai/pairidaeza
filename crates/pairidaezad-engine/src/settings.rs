//! What a deployment configures for the engine's operations.

use crate::{Admins, UserInfo};

/// What a deployment configures for the engine: who administers it, where people open invitation links, whether people see
/// computer settings, and the identity provider that tells who a person is.
#[derive(Clone, Debug)]
pub struct Settings {
  /// The accounts that administer the deployment.
  pub admins: Admins,
  /// The web app's address, which invitation links open.
  pub web_url: String,
  /// People see the computer settings.
  pub computer_settings_enabled: bool,
  /// The identity provider's UserInfo endpoint.
  pub userinfo: UserInfo,
}
