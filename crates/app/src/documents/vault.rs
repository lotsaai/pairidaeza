//! The `vault` namespace document: the items the account saved, what their owner may reveal, and how bots used them.

use nsh_core::{
  element::{JsHost, JsIn, JsOwned, PropError, TsTypes},
  prelude::*,
};
use serde::{Deserialize, Serialize};

use crate::record::StringRecord;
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

/// A saved value shown to its owner: a login's fields, a card, or the value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VaultRevealed {
  /// A login's fields.
  Login(VaultRevealedLogin),
  /// A card.
  Card(VaultRevealedCard),
  /// A single value.
  Value(VaultRevealedValue),
}

impl JsValue for VaultRevealed {
  fn ts_type(types: &mut TsTypes) -> String {
    let variants = [
      VaultRevealedLogin::ts_type(types),
      VaultRevealedCard::ts_type(types),
      VaultRevealedValue::ts_type(types),
    ];
    declare(
      types,
      "VaultRevealed",
      "A saved value shown to its owner: a login's fields, a card, or the value.",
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
        |v| VaultRevealedValue::from_js(v).map(Self::Value),
      ],
    )
  }

  fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
    match self {
      Self::Login(revealed) => revealed.to_js(host),
      Self::Card(revealed) => revealed.to_js(host),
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

/// What the owner can see about a saved credential: never the protected value.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultItem {
  /// The item's handle.
  pub name: String,
  /// The site it is for.
  pub origin: String,
  /// How it authenticates.
  pub auth: Option<VaultAuth>,
  /// The title it shows.
  pub title: String,
  /// The owner's note.
  pub note: String,
  /// What shows without revealing it.
  pub preview: Option<VaultPreview>,
  /// What bots may do with it.
  pub policy: Option<VaultPolicy>,
  /// Every bot may use it.
  pub all_bots: Option<bool>,
  /// The bots that may use it when not every bot may.
  pub bot_ids: Option<Vec<String>>,
  /// The other sites a login is saved for.
  pub also_on: Option<Vec<String>>,
}

/// The chat a use happened in.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultUseChat {
  /// The chat's title.
  pub title: String,
}

/// A time a bot used an item.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultUse {
  /// When, as an ISO timestamp.
  pub at: String,
  /// The bot.
  pub bot_name: String,
  /// The site it was used on.
  pub site: Option<String>,
  /// The chat it happened in.
  pub chat: Option<VaultUseChat>,
}

/// An email address a bot has.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BotEmail {
  /// The bot's id.
  pub bot_id: String,
  /// The bot's name.
  pub bot_name: String,
  /// The address.
  pub address: String,
}

/// Everything the Vault settings page shows and saves.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultState {
  /// This Space keeps its own vault.
  pub own_vault: bool,
  /// The saved items.
  pub items: Vec<VaultItem>,
  /// Item handle to the value its owner may reveal.
  pub secrets: StringRecord<VaultRevealed>,
  /// Item handle to the times bots used it.
  pub uses: StringRecord<Vec<VaultUse>>,
  /// The bots' email addresses.
  pub bot_emails: Vec<BotEmail>,
}

/// The `vault` document as the server holds it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VaultDocument {
  /// The document's revision.
  pub revision: u64,
  /// The state at that revision.
  pub state: VaultState,
}

/// Decodes the vault document a save answers with.
#[module]
pub struct VaultDecoder;

#[module]
impl VaultDecoder {
  /// The vault document in `text`.
  pub fn decode(text: String) -> Result<VaultDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::{VaultAuth, VaultDecoder, VaultState};

  const FIXTURE: &str = include_str!("../../../pairidaezad/fixtures/vault.json");

  #[test]
  fn fixture_round_trips() {
    let state: VaultState = serde_json::from_str(FIXTURE).unwrap();
    let text = format!(r#"{{"revision":1,"state":{}}}"#, serde_json::to_string(&state).unwrap());
    let document = VaultDecoder::decode(text).unwrap();
    assert_eq!(document.state, state);
    VaultDecoder::decode("{}".into()).unwrap_err();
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
