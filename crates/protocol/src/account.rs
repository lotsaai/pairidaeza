//! HTTP representations of a person's own account: their name, preferences, trusted sites, API keys, MCP clients and data export.

use lazy_regex::{Lazy, Regex, lazy_regex};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use validator::Validate;

use crate::AvatarSet;

/// The most characters a person's name has (rakazo `GeneralSettingsPanels`, `maxLength={80}`).
pub const PROFILE_NAME_MAX: u64 = 80;

/// The most characters an API key's name has (rakazo `API_KEY_NAME_LIMIT`).
pub const API_KEY_NAME_MAX: u64 = 64;

/// A site as trusted: a lowercase host name, with its port when it has one.
static SITE: Lazy<Regex> = lazy_regex!(r"^[a-z0-9](?:[a-z0-9.-]{0,251}[a-z0-9])?(?::[0-9]{1,5})?$");

/// A time zone's IANA name, such as `Pacific/Auckland`: never a fixed offset (rakazo `isValidTimeZone`).
static TIME_ZONE: Lazy<Regex> = lazy_regex!(r"^[A-Za-z][A-Za-z0-9_+\-]*(?:/[A-Za-z0-9_+\-]+)*$");

/// The person's name and email, as the app shows them.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Profile {
  /// The name they chose, else their identity provider's.
  pub name: String,
  /// Their identity provider's email address.
  pub email: String,
}

/// A new name for the person; their identity provider keeps its own.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RenameProfile {
  /// The name, trimmed.
  #[validate(length(min = 1, max = PROFILE_NAME_MAX))]
  pub name: String,
}

impl RenameProfile {
  /// Trims the name before validation.
  pub fn normalize(&mut self) {
    self.name = self.name.trim().to_owned();
  }
}

/// How the app is coloured.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
  /// Follows the system.
  System,
  /// Light.
  Light,
  /// Dark.
  Dark,
}

/// How the sidebar lists chats.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum SidebarDensity {
  /// Rows with previews and times.
  Comfortable,
  /// Rows with a status line only.
  Compact,
}

/// An app language (rakazo `AppLocaleSchema`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
pub enum AppLocale {
  /// English.
  #[serde(rename = "en")]
  En,
  /// German.
  #[serde(rename = "de")]
  De,
  /// Korean.
  #[serde(rename = "ko")]
  Ko,
  /// Turkish.
  #[serde(rename = "tr")]
  Tr,
  /// Hindi.
  #[serde(rename = "hi")]
  Hi,
  /// Brazilian Portuguese.
  #[serde(rename = "pt-BR")]
  PtBr,
  /// Simplified Chinese.
  #[serde(rename = "zh-CN")]
  ZhCn,
  /// Traditional Chinese.
  #[serde(rename = "zh-TW")]
  ZhTw,
  /// Spanish.
  #[serde(rename = "es")]
  Es,
  /// Russian.
  #[serde(rename = "ru")]
  Ru,
  /// French.
  #[serde(rename = "fr")]
  Fr,
  /// Arabic.
  #[serde(rename = "ar")]
  Ar,
  /// Hebrew.
  #[serde(rename = "he")]
  He,
  /// Indonesian.
  #[serde(rename = "id")]
  Id,
  /// Italian.
  #[serde(rename = "it")]
  It,
  /// Dutch.
  #[serde(rename = "nl")]
  Nl,
  /// Japanese.
  #[serde(rename = "ja")]
  Ja,
  /// Polish.
  #[serde(rename = "pl")]
  Pl,
  /// Thai.
  #[serde(rename = "th")]
  Th,
  /// Ukrainian.
  #[serde(rename = "uk")]
  Uk,
  /// Vietnamese.
  #[serde(rename = "vi")]
  Vi,
}

/// A person's preferences.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
  /// How the app is coloured.
  pub appearance: Appearance,
  /// The avatar collection new bots wear.
  pub bot_avatar_set: AvatarSet,
  /// How the sidebar lists chats.
  pub sidebar_density: SidebarDensity,
  /// The app language.
  pub language: AppLocale,
  /// The IANA time zone dates show in; null until the person picks one, when the device's shows.
  pub timezone: Option<String>,
  /// Enter sends a message; Shift+Enter breaks the line.
  pub send_with_enter: bool,
  /// The composer offers a model picker.
  pub composer_model_picker: bool,
  /// Replies appear as they are written.
  pub stream_replies: bool,
  /// Chats show the tools bots use and their thinking.
  pub show_tool_activity: bool,
  /// Chats load images from the web without asking.
  pub load_web_images: bool,
  /// The desktop app plays a sound for alerts that need attention.
  pub notification_sounds: bool,
  /// Calls transcribe without a language hint, so the language spoken is detected.
  pub call_auto_language: bool,
  /// The Labs features the person turned on, in the order the app lists them.
  pub labs: Vec<LabFeature>,
}

/// A finished feature each person opts into from Settings > Labs (rakazo `LAB_FEATURES`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LabFeature {
  /// Mail.
  Mail,
  /// Calendar.
  Calendar,
  /// Tasks.
  Board,
  /// CRM.
  Collections,
  /// Short texts.
  BriefUpdates,
}

/// One Labs feature turned on or off.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabToggle {
  /// The feature.
  pub feature: LabFeature,
  /// Whether it is on.
  pub enabled: bool,
}

/// The preferences to change; those left out stay as they are.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreferencesPatch {
  /// How the app is coloured.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub appearance: Option<Appearance>,
  /// The avatar collection new bots wear.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub bot_avatar_set: Option<AvatarSet>,
  /// How the sidebar lists chats.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sidebar_density: Option<SidebarDensity>,
  /// The app language.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub language: Option<AppLocale>,
  /// An IANA time zone name.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(min = 1, max = 64), regex(path = *TIME_ZONE))]
  pub timezone: Option<String>,
  /// Enter sends a message.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub send_with_enter: Option<bool>,
  /// The composer offers a model picker.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub composer_model_picker: Option<bool>,
  /// Replies appear as they are written.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub stream_replies: Option<bool>,
  /// Chats show the tools bots use and their thinking.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub show_tool_activity: Option<bool>,
  /// Chats load images from the web without asking.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub load_web_images: Option<bool>,
  /// The desktop app plays a sound for alerts that need attention.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub notification_sounds: Option<bool>,
  /// Calls transcribe without a language hint.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub call_auto_language: Option<bool>,
  /// A Labs feature to turn on or off; the others stay as they are.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lab_toggle: Option<LabToggle>,
}

/// A site to always open from chat links.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate, IntoParams)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrustedSite {
  /// Its host name, lowercase, with its port when it has one.
  #[validate(length(min = 1, max = 260), regex(path = *SITE))]
  pub site: String,
}

impl TrustedSite {
  /// Lowercases and trims the site before validation.
  pub fn normalize(&mut self) {
    self.site = self.site.trim().to_lowercase();
  }
}

/// One of the person's API keys, without the key.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiKey {
  /// Key identifier.
  pub id: String,
  /// What the person named it.
  pub name: String,
  /// The key's first characters, to tell it apart.
  pub start: String,
  /// When it was last used, RFC 3339; null when never.
  pub last_used_at: Option<String>,
  /// When it was made, RFC 3339.
  pub created_at: String,
}

/// A new API key's name.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateApiKey {
  /// The name, trimmed.
  #[validate(length(min = 1, max = API_KEY_NAME_MAX))]
  pub name: String,
}

impl CreateApiKey {
  /// Trims the name before validation.
  pub fn normalize(&mut self) {
    self.name = self.name.trim().to_owned();
  }
}

/// A key just made: the only answer that carries the key, which the server keeps as a hash.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreatedApiKey {
  /// The key as listed.
  #[serde(flatten)]
  pub listed: ApiKey,
  /// The key.
  pub key: String,
}

/// An MCP client that acts for the person.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpClient {
  /// Client identifier.
  pub id: String,
  /// What the client calls itself; null when it gave no name.
  pub label: Option<String>,
}

/// A one-time token for downloading the person's data export from `GET /me/export?token=`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportToken {
  /// The token; it works once, for a few minutes.
  pub token: String,
}

/// The export download's query.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate, IntoParams)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportQuery {
  /// A token from `POST /me/export-token`.
  #[validate(length(min = 1, max = 128))]
  pub token: String,
}

/// A space an import made.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportedSpace {
  /// Space identifier.
  pub id: String,
  /// Its name.
  pub name: String,
}

/// What an import made (rakazo `AccountImportResult`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportResult {
  /// The spaces made, one for each space of the archive.
  pub spaces: Vec<ImportedSpace>,
}
