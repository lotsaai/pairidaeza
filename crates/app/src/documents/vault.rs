//! What the vault routes answer: the items of a vault, a revealed value, and what an import saved.

use nsh_core::{
  element::{JsHost, JsIn, JsOwned, PropError, TsTypes},
  prelude::*,
};
use serde::{Deserialize, Serialize};
use serde_json::from_str;

use crate::union::{declare, first};

/// The kinds of credential that take no more than their kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultPlainAuthType {
  /// A login.
  Login,
  /// A payment card.
  Card,
  /// A contact.
  Contact,
  /// A command credential.
  Command,
  /// A bearer token.
  Bearer,
}

/// The literal `header`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultHeaderType {
  /// A credential sent in a header.
  Header,
}

/// The literal `basic`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultBasicType {
  /// A credential sent as basic authentication.
  Basic,
}

/// A credential that is only its kind.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultPlainAuth {
  /// The kind of credential.
  #[prop(rename = "type")]
  #[serde(rename = "type")]
  pub kind: VaultPlainAuthType,
}

/// A credential sent in a header.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultHeaderAuth {
  /// The kind of credential.
  #[prop(rename = "type")]
  #[serde(rename = "type")]
  pub kind: VaultHeaderType,
  /// The header's name.
  pub name: String,
}

/// A credential sent as basic authentication.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBasicAuth {
  /// The kind of credential.
  #[prop(rename = "type")]
  #[serde(rename = "type")]
  pub kind: VaultBasicType,
  /// The user name.
  pub username: String,
}

/// How a saved item authenticates, told by its `type`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VaultAuth {
  /// A credential that is only its kind.
  Plain(VaultPlainAuth),
  /// A credential sent in a header.
  Header(VaultHeaderAuth),
  /// A credential sent as basic authentication.
  Basic(VaultBasicAuth),
}

impl JsValue for VaultAuth {
  fn ts_type(types: &mut TsTypes) -> String {
    let variants = [
      VaultPlainAuth::ts_type(types),
      VaultHeaderAuth::ts_type(types),
      VaultBasicAuth::ts_type(types),
    ];
    declare(types, "VaultAuth", "How a saved item authenticates, told by its `type`.", &variants)
  }

  fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
    first(
      value,
      "VaultAuth",
      &[
        |v| VaultPlainAuth::from_js(v).map(Self::Plain),
        |v| VaultHeaderAuth::from_js(v).map(Self::Header),
        |v| VaultBasicAuth::from_js(v).map(Self::Basic),
      ],
    )
  }

  fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
    match self {
      Self::Plain(auth) => auth.to_js(host),
      Self::Header(auth) => auth.to_js(host),
      Self::Basic(auth) => auth.to_js(host),
    }
  }
}

/// What bots may do with an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultPolicy {
  /// Bots use it freely.
  Allow,
  /// Bots ask first.
  Ask,
  /// Bots may not use it.
  Off,
}

/// A contact's details; those left out are empty.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContactFields {
  /// The name.
  pub name: Option<String>,
  /// The first address line.
  pub line1: Option<String>,
  /// The second address line.
  pub line2: Option<String>,
  /// The city.
  pub city: Option<String>,
  /// The region.
  pub region: Option<String>,
  /// The postal code.
  pub postal_code: Option<String>,
  /// The country.
  pub country: Option<String>,
  /// The phone number.
  pub phone: Option<String>,
  /// The email address.
  pub email: Option<String>,
}

/// What shows of a saved card.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardSummary {
  /// The card network.
  pub brand: String,
  /// The last four digits.
  pub last4: String,
  /// The expiry month.
  pub exp_month: u32,
  /// The expiry year.
  pub exp_year: u32,
  /// The name on the card.
  pub name: Option<String>,
  /// The contact the card bills to.
  pub billing: Option<String>,
}

/// One field of a login.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoginFieldInput {
  /// The field's label.
  pub label: String,
  /// The field's value.
  pub value: String,
  /// The value is hidden until revealed.
  pub hidden: bool,
}

/// A card as saved.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardSecret {
  /// The card number.
  pub number: String,
  /// The expiry month.
  pub exp_month: u32,
  /// The expiry year.
  pub exp_year: u32,
  /// The security code.
  pub cvc: Option<String>,
  /// The name on the card.
  pub name: Option<String>,
  /// The contact the card bills to.
  pub billing: Option<String>,
}

/// A saved login's fields and authenticator key.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultRevealedLogin {
  /// The login's fields.
  pub fields: Vec<LoginFieldInput>,
  /// The authenticator key.
  pub otp: Option<String>,
}

/// A saved card shown to its owner.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultRevealedCard {
  /// The card.
  pub card: CardSecret,
}

/// A saved single value shown to its owner.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultRevealedValue {
  /// The value.
  pub value: String,
}

/// A saved contact shown to its owner.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultRevealedContact {
  /// The contact.
  pub contact: ContactFields,
}

/// A saved value shown to its owner: a login's fields, a card, a contact, or the value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VaultRevealed {
  /// A login's fields.
  Login(VaultRevealedLogin),
  /// A card.
  Card(VaultRevealedCard),
  /// A contact.
  Contact(VaultRevealedContact),
  /// A single value.
  Value(VaultRevealedValue),
}

impl JsValue for VaultRevealed {
  fn ts_type(types: &mut TsTypes) -> String {
    let variants = [
      VaultRevealedLogin::ts_type(types),
      VaultRevealedCard::ts_type(types),
      VaultRevealedContact::ts_type(types),
      VaultRevealedValue::ts_type(types),
    ];
    declare(
      types,
      "VaultRevealed",
      "A saved value shown to its owner: a login's fields, a card, a contact, or the value.",
      &variants,
    )
  }

  fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
    first(
      value,
      "VaultRevealed",
      &[
        |v| VaultRevealedLogin::from_js(v).map(Self::Login),
        |v| VaultRevealedCard::from_js(v).map(Self::Card),
        |v| VaultRevealedContact::from_js(v).map(Self::Contact),
        |v| VaultRevealedValue::from_js(v).map(Self::Value),
      ],
    )
  }

  fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
    match self {
      Self::Login(revealed) => revealed.to_js(host),
      Self::Card(revealed) => revealed.to_js(host),
      Self::Contact(revealed) => revealed.to_js(host),
      Self::Value(revealed) => revealed.to_js(host),
    }
  }
}

/// What the owner sees of an item without revealing it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultPreview {
  /// A login's user name.
  pub username: Option<String>,
  /// The login has an authenticator key.
  pub otp: Option<bool>,
  /// A card's summary.
  pub card: Option<CardSummary>,
  /// A contact's details.
  pub contact: Option<ContactFields>,
}

/// What the owner can see about a saved item: never its value (`/api/v1/me/vault/items`).
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultItem {
  /// The item's handle.
  pub name: String,
  /// The site it is for.
  pub origin: String,
  /// How it authenticates; none when its stored settings can't be read.
  pub auth: Option<VaultAuth>,
  /// The title it shows.
  pub title: String,
  /// The owner's note.
  pub note: String,
  /// What shows without revealing it.
  pub preview: Option<VaultPreview>,
  /// What bots may do with it.
  pub policy: VaultPolicy,
  /// Every bot may use it.
  pub all_bots: bool,
  /// The bots that may use it when not every bot may.
  pub bot_ids: Vec<String>,
  /// The other sites a login is saved for.
  pub also_on: Option<Vec<String>>,
  /// When it was saved.
  pub created_at: String,
  /// When it last changed.
  pub updated_at: String,
}

/// Why an imported row was not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultImportReason {
  /// Its site is not an HTTPS address.
  NotHttps,
  /// It has no password.
  NoPassword,
  /// It is saved already.
  Duplicate,
  /// It can't be saved as a login.
  Invalid,
  /// The vault is full.
  Limit,
}

/// How many rows an import left out, by why.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultImportSkipped {
  /// Rows whose site is not HTTPS.
  pub not_https: u32,
  /// Rows without a password.
  pub no_password: u32,
  /// Rows saved already.
  pub duplicate: u32,
  /// Rows that can't be a login.
  pub invalid: u32,
  /// Rows that did not fit.
  pub limit: u32,
}

/// A sent row that was not saved.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultImportMiss {
  /// Its place in the rows sent.
  pub index: u32,
  /// Why it was not saved.
  pub reason: VaultImportReason,
}

/// What an import saved (`/api/v1/me/vault/import`).
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultImportResult {
  /// How many logins were added.
  pub added: u32,
  /// How many rows were not, by why.
  pub skipped: VaultImportSkipped,
  /// Each row not saved.
  pub not_saved: Vec<VaultImportMiss>,
}

/// Decodes what the vault routes answer.
#[module]
pub struct VaultDecoder;

#[module]
impl VaultDecoder {
  /// A vault's items.
  pub fn items(text: String) -> Result<Vec<VaultItem>, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// A saved item.
  pub fn item(text: String) -> Result<VaultItem, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// A revealed value.
  pub fn revealed(text: String) -> Result<VaultRevealed, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// What an import saved.
  pub fn imported(text: String) -> Result<VaultImportResult, String> {
    from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::{VaultAuth, VaultDecoder, VaultRevealed};

  #[test]
  fn reads_the_routes_answers_and_refuses_unknown_fields() {
    let items = VaultDecoder::items(
      r#"[{"name":"help-desk","origin":"https://help.example.com","auth":{"type":"login"},"title":"Help desk","note":"",
        "preview":{"username":"ada"},"policy":"ask","allBots":false,"botIds":["b"],"alsoOn":[],"createdAt":"t","updatedAt":"t"},
        {"name":"x","origin":"","auth":null,"title":"x","note":"","policy":"allow","allBots":true,"botIds":[],"createdAt":"t",
        "updatedAt":"t"}]"#
        .into(),
    )
    .unwrap();
    assert_eq!(
      items[0].preview.as_ref().and_then(|preview| preview.username.as_deref()),
      Some("ada")
    );
    assert_eq!(items[1].auth, None);
    assert!(matches!(
      VaultDecoder::revealed(r#"{"contact":{"name":"Ada"}}"#.into()),
      Ok(VaultRevealed::Contact(_))
    ));
    assert!(matches!(
      VaultDecoder::revealed(r#"{"value":"k"}"#.into()),
      Ok(VaultRevealed::Value(_))
    ));
    VaultDecoder::item(r#"{"name":"x"}"#.into()).unwrap_err();
  }

  #[test]
  fn auth_is_told_by_its_type() {
    assert!(matches!(
      serde_json::from_str(r#"{"type":"header","name":"x"}"#),
      Ok(VaultAuth::Header(_))
    ));
    assert!(matches!(
      serde_json::from_str(r#"{"type":"basic","username":"u"}"#),
      Ok(VaultAuth::Basic(_))
    ));
    serde_json::from_str::<VaultAuth>(r#"{"type":"header"}"#).unwrap_err();
    serde_json::from_str::<VaultAuth>(r#"{"type":"other"}"#).unwrap_err();
  }
}
