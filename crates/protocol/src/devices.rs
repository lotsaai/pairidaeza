//! HTTP representations of where a person's bots get computers: whether this deployment runs them, and the computers and phones the
//! person paired to their account (rakazo `packages/contracts/src/devices/user-devices.ts`).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

/// The most characters a device's name has (rakazo `userDevicePairRequest`).
pub const DEVICE_NAME_MAX: u64 = 128;

/// The most devices of one kind, computers or phones, a person pairs (rakazo `USER_DEVICE_LIMIT`).
pub const DEVICE_LIMIT: i64 = 10;

/// The sandbox provider of a deployment whose computers are off (rakazo `computersAreUnavailable`).
pub const NO_SANDBOX_PROVIDER: &str = "none";

/// Whether this deployment runs computers for bots, and lets people see its computer settings (rakazo `Me.sandboxProvider` and
/// `Me.computerSettingsEnabled`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputerSetup {
  /// The provider new computers run on; `none` while computers are off on this server.
  pub sandbox_provider: String,
  /// The deployment shows its computer settings.
  pub computer_settings_enabled: bool,
}

/// The platform a device runs: an Android phone pairs as a phone, every other platform as a computer.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum DevicePlatform {
  /// macOS.
  Darwin,
  /// Windows.
  Win32,
  /// Linux.
  Linux,
  /// Android.
  Android,
}

impl DevicePlatform {
  /// The device pairs as a phone.
  #[must_use]
  pub const fn is_phone(self) -> bool {
    matches!(self, Self::Android)
  }
}

/// A device asking to pair with the caller's account.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairDevice {
  /// What the device calls itself.
  #[validate(length(min = 1, max = DEVICE_NAME_MAX))]
  pub name: String,
  /// The platform it runs.
  pub platform: DevicePlatform,
}

/// A device just paired: the only answer that carries its token, which the server keeps as a hash.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairedDevice {
  /// The device's identifier.
  pub device_id: String,
  /// The account it was paired for.
  pub user_id: String,
  /// The token the device signs in with.
  pub token: String,
}

/// A computer paired to the account.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserDevice {
  /// The device's identifier.
  pub device_id: String,
  /// What the device calls itself.
  pub name: String,
  /// The platform it runs.
  pub platform: DevicePlatform,
  /// The device is connected now.
  pub connected: bool,
  /// Bots are bound to it.
  pub bound: bool,
}

/// A phone paired to the account.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserPhone {
  /// The phone's identifier.
  pub device_id: String,
  /// What the phone calls itself.
  pub name: String,
}

/// The computers and phones paired to the account; devices belong to the person, not to a space.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserDeviceList {
  /// The computers, oldest first.
  pub devices: Vec<UserDevice>,
  /// The phones, oldest first.
  pub phones: Vec<UserPhone>,
}
