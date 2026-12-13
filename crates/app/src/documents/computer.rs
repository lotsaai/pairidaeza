//! What the computer routes answer: whether this deployment runs computers and shows their settings, and the computers and phones
//! paired to the account.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

/// Whether this deployment runs computers for bots, and shows its computer settings.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputerSetup {
  /// The provider new computers run on; `none` while computers are off on this server.
  pub sandbox_provider: String,
  /// The deployment shows its computer settings.
  pub computer_settings_enabled: bool,
}

/// The platform a computer runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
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

/// A computer paired to the account.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserPhone {
  /// The phone's identifier.
  pub device_id: String,
  /// What the phone calls itself.
  pub name: String,
}

/// The computers and phones paired to the account.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserDeviceList {
  /// The computers, oldest first.
  pub devices: Vec<UserDevice>,
  /// The phones, oldest first.
  pub phones: Vec<UserPhone>,
}

/// Decodes what the computer routes answer.
#[module]
pub struct ComputerDecoder;

#[module]
impl ComputerDecoder {
  /// Whether computers run and their settings show.
  pub fn setup(text: String) -> Result<ComputerSetup, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// The paired computers and phones.
  pub fn devices(text: String) -> Result<UserDeviceList, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::{ComputerDecoder, DevicePlatform};

  #[test]
  fn devices_decode_and_an_unknown_platform_is_refused() {
    let list = ComputerDecoder::devices(
      r#"{"devices":[{"deviceId":"d","name":"Mac","platform":"darwin","connected":false,"bound":false}],
        "phones":[{"deviceId":"p","name":"Pixel"}]}"#
        .into(),
    )
    .unwrap();
    assert_eq!(
      (list.devices[0].platform, list.phones[0].name.as_str()),
      (DevicePlatform::Darwin, "Pixel")
    );
    ComputerDecoder::devices(
      r#"{"devices":[{"deviceId":"d","name":"Mac","platform":"ios","connected":false,"bound":false}],"phones":[]}"#.into(),
    )
    .unwrap_err();
    ComputerDecoder::setup(r#"{"sandboxProvider":"none"}"#.into()).unwrap_err();
  }
}
