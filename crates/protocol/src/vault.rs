//! HTTP representations of a person's vault: the logins, cards, contacts, API keys and command variables their bots can use, saved in
//! their account's vault or in a space's own vault for them, and the import of logins read from a password manager's export.

use std::{
  collections::HashSet,
  net::{Ipv4Addr, Ipv6Addr},
};

use lazy_regex::{Lazy, Regex, lazy_regex};
use serde::{Deserialize, Serialize};
use url::{Host, Url};
use utoipa::ToSchema;
use validator::{Validate, ValidationError};

/// The most items one vault holds (rakazo `VAULT_ITEM_LIMIT`).
pub const VAULT_ITEM_LIMIT: i64 = 1_000;
/// The most other sites a login fills on (rakazo `VAULT_ALSO_ON_LIMIT`).
pub const VAULT_ALSO_ON_LIMIT: usize = 10;
/// The most logins one import request sends (rakazo `VAULT_IMPORT_BATCH_LIMIT`).
pub const VAULT_IMPORT_BATCH_LIMIT: u64 = 100;
/// The most fields a login has (rakazo `LOGIN_FIELD_LIMIT`).
pub const LOGIN_FIELD_LIMIT: usize = 8;
/// The longest a value is, in UTF-16 units as the apps count them (rakazo `BOT_SECRET_VALUE_MAX_LENGTH`).
const VALUE_MAX: usize = 16_384;
/// The longest an authenticator key is (rakazo `AUTHENTICATOR_KEY_MAX_LENGTH`).
const AUTHENTICATOR_KEY_MAX: usize = 1_024;
/// The longest a title is (rakazo `VaultItemTitle`).
const TITLE_MAX: usize = 80;
/// The longest a note is (rakazo `VaultItemNote`).
const NOTE_MAX: usize = 200;
/// The longest a site is.
const ORIGIN_MAX: usize = 2_048;
/// The most bots an item is chosen for in one save.
const BOTS_MAX: u64 = 1_000;

/// An item's handle: what bots name it by (rakazo `BotSecretName`).
static ITEM_NAME: Lazy<Regex> = lazy_regex!(r"^[a-z][a-z0-9_-]{0,63}$");
/// A header a credential can be sent in (rakazo `SecretHeaderName`).
static HEADER_NAME: Lazy<Regex> = lazy_regex!(r"^[!#$%&'*+.^_`|~0-9A-Za-z-]{1,120}$");
/// Headers the request itself sets, which no credential replaces.
static RESERVED_HEADER: Lazy<Regex> = lazy_regex!(
  r"(?i)^(host|connection|content-length|content-type|transfer-encoding|te|trailer|upgrade|cookie|origin|referer|accept|proxy-.*|sec-.*|.*forwarded.*)$"
);
/// A basic-authentication user name: no colon and no line break.
static BASIC_USERNAME: Lazy<Regex> = lazy_regex!(r"^[^:\r\n]+$");
/// An environment variable a command credential can be exported as (rakazo `AGENT_SECRET_NAME_PATTERN`).
static VARIABLE: Lazy<Regex> = lazy_regex!(r"^[A-Z_][A-Z0-9_]{0,63}$");
/// A base32 authenticator secret.
static BASE32_SECRET: Lazy<Regex> = lazy_regex!(r"^[A-Z2-7]{16,256}$");
/// A card security code, or none.
static CVC: Lazy<Regex> = lazy_regex!(r"^(\d{3,4})?$");
/// Four parts of digits, as an IPv4 address is written.
static DOTTED_NUMBER: Lazy<Regex> = lazy_regex!(r"^(\d+\.){3}\d+$");

/// Names that change how shells and common runtimes start, load code or reach the network: a command variable never overrides them
/// (rakazo `RESERVED_COMMAND_VARIABLE_NAMES`).
const RESERVED_VARIABLES: [&str; 59] = [
  "PATH",
  "HOME",
  "USER",
  "LOGNAME",
  "SHELL",
  "PWD",
  "OLDPWD",
  "TERM",
  "IFS",
  "ENV",
  "BASH_ENV",
  "BASHOPTS",
  "SHELLOPTS",
  "CDPATH",
  "GLOBIGNORE",
  "PROMPT_COMMAND",
  "PS4",
  "TMPDIR",
  "DISPLAY",
  "XAUTHORITY",
  "SSH_AUTH_SOCK",
  "NODE_OPTIONS",
  "NODE_PATH",
  "PYTHONPATH",
  "PYTHONHOME",
  "PYTHONSTARTUP",
  "PERL5LIB",
  "PERL5OPT",
  "RUBYOPT",
  "JAVA_TOOL_OPTIONS",
  "JDK_JAVA_OPTIONS",
  "HTTP_PROXY",
  "HTTPS_PROXY",
  "ALL_PROXY",
  "NO_PROXY",
  "SSL_CERT_FILE",
  "SSL_CERT_DIR",
  "SSLKEYLOGFILE",
  "REQUESTS_CA_BUNDLE",
  "CURL_CA_BUNDLE",
  "NODE_EXTRA_CA_CERTS",
  "NODE_TLS_REJECT_UNAUTHORIZED",
  "GIT_SSL_CAINFO",
  "GIT_SSL_NO_VERIFY",
  "OPENSSL_CONF",
  "OPENSSL_ENGINES",
  "OPENSSL_MODULES",
  "GIT_SSH",
  "GIT_SSH_COMMAND",
  "GIT_ASKPASS",
  "GIT_PROXY_COMMAND",
  "GIT_EXTERNAL_DIFF",
  "GIT_PAGER",
  "GIT_EDITOR",
  "GIT_EXEC_PATH",
  "GIT_TEMPLATE_DIR",
  "GCONV_PATH",
  "SSH_ASKPASS",
  "SSH_ASKPASS_REQUIRE",
];

/// Whole families of names a command variable never takes (rakazo `RESERVED_COMMAND_VARIABLE_PREFIXES`).
const RESERVED_VARIABLE_PREFIXES: [&str; 5] = ["LD_", "DYLD_", "PAIRIDAEZA_", "GIT_CONFIG_", "NPM_CONFIG_"];

/// Cloud metadata services, which no site is (rakazo `CLOUD_METADATA_NAMES` and `CLOUD_METADATA_IPV4`).
const METADATA_NAMES: [&str; 2] = ["metadata.google.internal", "metadata.goog"];
const METADATA_IPV4: [Ipv4Addr; 3] = [
  Ipv4Addr::new(169, 254, 169, 254),
  Ipv4Addr::new(169, 254, 170, 2),
  Ipv4Addr::new(100, 100, 100, 200),
];
/// AWS's metadata service over IPv6.
const AWS_METADATA_IPV6: Ipv6Addr = Ipv6Addr::new(0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x0254);

/// Text's length as the apps count it: in UTF-16 units.
fn utf16_len(text: &str) -> usize {
  text.encode_utf16().count()
}

/// How a saved item authenticates, told by its `type` (rakazo `BotSecretAuth`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum VaultAuth {
  /// An API key sent as a bearer token.
  Bearer,
  /// An API key sent in a header.
  Header {
    /// The header's name.
    name: String,
  },
  /// An API key sent as basic authentication.
  Basic {
    /// The user name.
    username: String,
  },
  /// A website sign-in, typed only into pages of its site.
  Login,
  /// A value exported to shell commands as an environment variable; it has no site.
  Command,
  /// A payment card, typed only into a checkout the person approves; it has no site.
  Card,
  /// A person's name, address, phone or email, which is not secret; it has no site.
  Contact,
}

impl VaultAuth {
  /// Whether items of this kind are saved without a site (rakazo `isSitelessAuth`).
  #[must_use]
  pub fn siteless(&self) -> bool {
    matches!(self, Self::Command | Self::Card | Self::Contact)
  }

  /// What a new item of this kind is named from when its title has no letters to use (rakazo `vaultKind`).
  #[must_use]
  pub fn kind(&self) -> &'static str {
    match self {
      Self::Login => "login",
      Self::Card => "card",
      Self::Contact => "contact",
      Self::Command => "variable",
      Self::Bearer | Self::Header { .. } | Self::Basic { .. } => "api_key",
    }
  }

  /// Whether `value` is a value of this kind.
  fn holds(&self, value: &VaultValue) -> bool {
    matches!(
      (self, value),
      (Self::Login, VaultValue::Login(_))
        | (Self::Card, VaultValue::Card(_))
        | (Self::Contact, VaultValue::Contact(_))
        | (
          Self::Bearer | Self::Header { .. } | Self::Basic { .. } | Self::Command,
          VaultValue::Text(_)
        )
    )
  }
}

/// What bots may do with an item: use it, ask first (a login only), or not use it (rakazo `VaultPolicy`).
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum VaultPolicy {
  /// Bots use it.
  #[default]
  Allow,
  /// Bots ask the person first each time.
  Ask,
  /// Bots may not use it.
  Off,
}

/// Whether an item of kind `auth` can take `policy`: a contact isn't secret, so it takes none, and only a login asks first (rakazo
/// `policyField`).
#[must_use]
pub fn vault_policy_allowed(auth: &VaultAuth, policy: VaultPolicy) -> bool {
  !matches!(auth, VaultAuth::Contact) && (policy != VaultPolicy::Ask || matches!(auth, VaultAuth::Login))
}

/// One value of a website login (rakazo `LoginFieldInput`): a hidden one is typed only into a password field.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoginField {
  /// What the field is called, such as Username.
  pub label: String,
  /// Its value.
  pub value: String,
  /// The value is typed only into a password field.
  pub hidden: bool,
}

/// A website login's fields and authenticator key (rakazo `LoginSecretValue`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultLogin {
  /// The fields, in the order the sign-in asks for them.
  pub fields: Vec<LoginField>,
  /// The authenticator key. Saving a login without it keeps the saved key; an empty key removes it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub otp: Option<String>,
}

/// A payment card (rakazo `CardSecretValue`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardValue {
  /// The card number, digits only.
  pub number: String,
  /// The expiry month, 1 to 12.
  pub exp_month: u32,
  /// The four-digit expiry year.
  pub exp_year: u32,
  /// The security code.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cvc: Option<String>,
  /// The name on the card.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub name: Option<String>,
  /// The name of the saved contact whose address bills the card.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub billing: Option<String>,
}

/// A contact's details; those left out are empty, and at least one is filled (rakazo `ContactFields`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContactFields {
  /// The name.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub name: Option<String>,
  /// The first address line.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub line1: Option<String>,
  /// The second address line.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub line2: Option<String>,
  /// The city.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub city: Option<String>,
  /// The region.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub region: Option<String>,
  /// The postal code.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub postal_code: Option<String>,
  /// The country.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub country: Option<String>,
  /// The phone number.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub phone: Option<String>,
  /// The email address.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub email: Option<String>,
}

/// A saved card.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultCard {
  /// The card.
  pub card: CardValue,
}

/// A saved contact.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultContact {
  /// The contact.
  pub contact: ContactFields,
}

/// A saved single value: an API key or a command variable's value.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultText {
  /// The value.
  pub value: String,
}

/// An item's value: a login's fields, a card, a contact, or a single value (rakazo `VaultRevealed`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(untagged)]
pub enum VaultValue {
  /// A login's fields and key.
  Login(VaultLogin),
  /// A card.
  Card(VaultCard),
  /// A contact.
  Contact(VaultContact),
  /// A single value.
  Text(VaultText),
}

/// `text` trimmed, or none when that leaves nothing.
fn trimmed(text: Option<&String>) -> Option<String> {
  text.map(|text| text.trim()).filter(|text| !text.is_empty()).map(str::to_owned)
}

impl ContactFields {
  /// Each field trimmed, an empty one left out.
  fn normalize(&mut self) {
    for field in [
      &mut self.name,
      &mut self.line1,
      &mut self.line2,
      &mut self.city,
      &mut self.region,
      &mut self.postal_code,
      &mut self.country,
      &mut self.phone,
      &mut self.email,
    ] {
      *field = trimmed(field.as_ref());
    }
  }

  /// Whether a field holds something and none is too long.
  fn valid(&self) -> bool {
    let limits = [
      (&self.name, 200),
      (&self.line1, 200),
      (&self.line2, 200),
      (&self.city, 100),
      (&self.region, 100),
      (&self.postal_code, 20),
      (&self.country, 100),
      (&self.phone, 40),
      (&self.email, 254),
    ];
    limits.iter().any(|(field, _)| field.is_some())
      && limits
        .iter()
        .all(|(field, max)| field.as_ref().is_none_or(|text| utf16_len(text) <= *max))
  }
}

/// Whether a card number passes the Luhn check every issuer's numbers do (rakazo `luhnValid`).
fn luhn_valid(digits: &str) -> bool {
  let mut sum = 0_u32;
  for (index, digit) in digits.chars().rev().enumerate() {
    let Some(mut digit) = digit.to_digit(10) else {
      return false;
    };
    if index % 2 == 1 {
      digit = digit.saturating_mul(2);
      if digit > 9 {
        digit = digit.saturating_sub(9);
      }
    }
    sum = sum.saturating_add(digit);
  }
  sum.is_multiple_of(10)
}

impl CardValue {
  /// The number as digits, its texts trimmed and empty ones left out.
  fn normalize(&mut self) {
    self.number.retain(|c| !c.is_whitespace() && c != '-');
    self.cvc = trimmed(self.cvc.as_ref());
    self.name = trimmed(self.name.as_ref());
  }

  /// Whether it is a card that can be saved.
  fn valid(&self) -> bool {
    let length = self.number.len();
    (12..=19).contains(&length)
      && self.number.bytes().all(|byte| byte.is_ascii_digit())
      && luhn_valid(&self.number)
      && (1..=12).contains(&self.exp_month)
      && (2000..=2100).contains(&self.exp_year)
      && self.cvc.as_deref().is_none_or(|cvc| CVC.is_match(cvc))
      && self.name.as_deref().is_none_or(|name| utf16_len(name) <= 200)
      && self.billing.as_deref().is_none_or(|billing| ITEM_NAME.is_match(billing))
  }

  /// The card network its number belongs to, by its first digits; "Card" when it is not known (rakazo `cardBrand`).
  #[must_use]
  pub fn brand(&self) -> &'static str {
    let digits = self.number.as_str();
    let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| digits.starts_with(prefix));
    let leading = |count: usize| digits.get(..count).and_then(|text| text.parse::<u32>().ok());
    if digits.starts_with('4') {
      "Visa"
    } else if leading(2).is_some_and(|n| (51..=55).contains(&n))
      || leading(4).is_some_and(|n| (2221..=2229).contains(&n))
      || leading(3).is_some_and(|n| (223..=229).contains(&n))
      || leading(2).is_some_and(|n| (23..=26).contains(&n))
      || starts(&["270", "271", "2720"])
    {
      "Mastercard"
    } else if starts(&["34", "37"]) {
      "Amex"
    } else if starts(&["6011", "65", "622"]) || leading(3).is_some_and(|n| (644..=649).contains(&n)) {
      "Discover"
    } else if starts(&["36", "38"]) || leading(3).is_some_and(|n| (300..=305).contains(&n)) {
      "Diners Club"
    } else if leading(4).is_some_and(|n| (3528..=3529).contains(&n)) || leading(3).is_some_and(|n| (353..=358).contains(&n)) {
      "JCB"
    } else if starts(&["62"]) {
      "UnionPay"
    } else {
      "Card"
    }
  }

  /// What anyone who may see the card sees: never its number or security code (rakazo `cardSummary`).
  #[must_use]
  pub fn summary(&self) -> CardSummary {
    let last4 = self.number.get(self.number.len().saturating_sub(4)..).unwrap_or_default();
    CardSummary {
      brand: self.brand().to_owned(),
      last4: last4.to_owned(),
      exp_month: self.exp_month,
      exp_year: self.exp_year,
      name: self.name.clone(),
      billing: self.billing.clone(),
    }
  }
}

/// An authenticator key as people paste it: a base32 secret, spaces, dashes and case ignored, or an otpauth://totp link with its
/// algorithm, digits and period. False when it is neither, or its secret can't be whole bytes (rakazo `authenticatorKey`).
#[must_use]
pub fn authenticator_key_valid(text: &str) -> bool {
  let trimmed = text.trim();
  if utf16_len(trimmed) > AUTHENTICATOR_KEY_MAX {
    return false;
  }
  let mut secret = text.to_owned();
  if trimmed.get(..8).is_some_and(|scheme| scheme.eq_ignore_ascii_case("otpauth:")) {
    let Ok(url) = Url::parse(trimmed) else {
      return false;
    };
    if !url.host_str().is_some_and(|host| host.eq_ignore_ascii_case("totp")) {
      return false;
    }
    let param = |name: &str| {
      url
        .query_pairs()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.into_owned())
    };
    secret = param("secret").unwrap_or_default();
    let algorithm = param("algorithm").unwrap_or_else(|| "SHA1".to_owned()).to_lowercase();
    if !matches!(algorithm.as_str(), "sha1" | "sha256" | "sha512") {
      return false;
    }
    let number = |name: &str, default: f64| param(name).map_or(Some(default), |text| text.trim().parse::<f64>().ok());
    let digits = number("digits", 6.0);
    let period = number("period", 30.0);
    if !matches!(digits, Some(6.0 | 8.0)) || !matches!(period, Some(30.0 | 60.0)) {
      return false;
    }
  }
  let secret = secret
    .chars()
    .filter(|c| !c.is_whitespace() && *c != '-')
    .collect::<String>()
    .to_uppercase();
  let unpadded = secret.trim_end_matches('=');
  let padding = secret.len().saturating_sub(unpadded.len());
  let remainder = unpadded.len() % 8;
  if matches!(remainder, 1 | 3 | 6) || (padding > 0 && padding != (8_usize.saturating_sub(remainder)) % 8) {
    return false;
  }
  BASE32_SECRET.is_match(unpadded)
}

impl VaultLogin {
  /// Labels and the key trimmed, a visible value trimmed; a hidden value is kept as typed.
  fn normalize(&mut self) {
    for field in &mut self.fields {
      field.label = field.label.trim().to_owned();
      if !field.hidden {
        field.value = field.value.trim().to_owned();
      }
    }
    if let Some(otp) = &mut self.otp {
      *otp = otp.trim().to_owned();
    }
  }

  /// Whether every field has a label and a value, each label is its own, and the key can be read (rakazo `LoginSecretValue`).
  fn valid(&self) -> bool {
    let mut labels = HashSet::new();
    (1..=LOGIN_FIELD_LIMIT).contains(&self.fields.len())
      && self.fields.iter().all(|field| {
        (1..=64).contains(&utf16_len(&field.label))
          && utf16_len(&field.value) <= 4_096
          && !field.value.is_empty()
          && labels.insert(field.label.to_lowercase())
      })
      && self
        .otp
        .as_deref()
        .is_none_or(|otp| utf16_len(otp) <= AUTHENTICATOR_KEY_MAX && (otp.is_empty() || authenticator_key_valid(otp)))
      && serde_json::to_string(self).is_ok_and(|text| utf16_len(&text) <= VALUE_MAX)
  }

  /// The first visible field's value, usually the username or email.
  #[must_use]
  pub fn username(&self) -> Option<&str> {
    self.fields.iter().find(|field| !field.hidden).map(|field| field.value.as_str())
  }

  /// Whether it holds an authenticator key.
  #[must_use]
  pub fn has_key(&self) -> bool {
    self.otp.as_deref().is_some_and(|otp| !otp.is_empty())
  }
}

/// Whether `value` can be sent in an HTTP header as it is: Latin-1 only, no line break or NUL, and no space at either end a client
/// would drop (rakazo `credentialHeader`).
fn header_value(value: &str) -> bool {
  value.chars().all(|c| u32::from(c) <= 0xff && !matches!(c, '\r' | '\n' | '\0'))
    && !value.starts_with([' ', '\t'])
    && !value.ends_with([' ', '\t'])
}

impl VaultValue {
  /// The value in the one form every reader gets: texts trimmed where they are not secret.
  fn normalize(&mut self) {
    match self {
      Self::Login(login) => login.normalize(),
      Self::Card(card) => card.card.normalize(),
      Self::Contact(contact) => contact.contact.normalize(),
      Self::Text(_) => {}
    }
  }

  /// Whether it is a value an item of kind `auth` can save.
  fn valid_for(&self, auth: &VaultAuth) -> bool {
    if !auth.holds(self) {
      return false;
    }
    match self {
      Self::Login(login) => login.valid(),
      Self::Card(card) => card.card.valid(),
      Self::Contact(contact) => contact.contact.valid(),
      Self::Text(text) => {
        let length = utf16_len(&text.value);
        (1..=VALUE_MAX).contains(&length)
          && match auth {
            VaultAuth::Command => !text.value.contains('\0'),
            VaultAuth::Bearer | VaultAuth::Header { .. } => header_value(&text.value),
            _ => true,
          }
      }
    }
  }
}

/// Whether `host` is a cloud metadata service (rakazo `isCloudMetadataHost`).
fn metadata_host(host: &Host<&str>) -> bool {
  match host {
    Host::Domain(name) => METADATA_NAMES.contains(&name.trim_end_matches('.')),
    Host::Ipv4(address) => METADATA_IPV4.contains(address),
    Host::Ipv6(address) => {
      let [a, b, c, d, e, f, g, h] = address.segments();
      let embedded = match (a, b, c, d, e, f) {
        (0, 0, 0, 0, 0, 0xffff) | (0x64, 0xff9b, 0, 0, 0, 0) => Some((g, h)),
        (0x2002, ..) => Some((b, c)),
        _ => None,
      };
      *address == AWS_METADATA_IPV6
        || embedded.is_some_and(|(high, low)| {
          let [w, x] = high.to_be_bytes();
          let [y, z] = low.to_be_bytes();
          METADATA_IPV4.contains(&Ipv4Addr::new(w, x, y, z))
        })
    }
  }
}

/// `origin` as an HTTPS origin a credential can be saved for, or none: no user name, password, path, query or fragment, and never a
/// cloud metadata service (rakazo `botSecretOriginSchema`).
#[must_use]
pub fn vault_origin(origin: &str) -> Option<String> {
  if utf16_len(origin) > ORIGIN_MAX {
    return None;
  }
  let url = Url::parse(origin).ok()?;
  let host = url.host()?;
  (url.scheme() == "https"
    && url.username().is_empty()
    && url.password().is_none()
    && url.query().is_none()
    && url.fragment().is_none()
    && url.path() == "/"
    && !metadata_host(&host))
  .then(|| url.origin().ascii_serialization())
}

/// The site a pasted page address is saved under: the origin of an http or https URL without a user name or password (rakazo
/// `pageUrlOrigin`).
fn page_origin(value: &str) -> Option<String> {
  if utf16_len(value) > ORIGIN_MAX {
    return None;
  }
  let url = Url::parse(value).ok()?;
  (matches!(url.scheme(), "http" | "https") && url.username().is_empty() && url.password().is_none())
    .then(|| url.origin().ascii_serialization())
}

/// The origin a login also fills on, from a site as typed, or none when no login could be saved there: an HTTPS address without a user
/// name, no wildcard, never a cloud metadata service (rakazo `otherSiteOrigin`).
#[must_use]
pub fn other_site_origin(site: &str) -> Option<String> {
  if utf16_len(site) > ORIGIN_MAX {
    return None;
  }
  let url = Url::parse(site).ok()?;
  if !url.username().is_empty() || url.password().is_some() || url.host_str().is_some_and(|host| host.contains('*')) {
    return None;
  }
  vault_origin(&url.origin().ascii_serialization())
}

/// The environment variable a command credential is exported as: `deploy-key` → `DEPLOY_KEY` (rakazo `commandVariableName`).
#[must_use]
pub fn command_variable(name: &str) -> String {
  name.to_uppercase().replace('-', "_")
}

/// Whether the item `name` can be saved for `origin` with `auth`: its handle, its header or user name, a siteless kind without a site
/// and a command variable that can be exported, or any other kind for an HTTPS site, as given (rakazo `botSecretDestinationSchema`).
///
/// # Errors
/// Returns the reason the destination can't be saved.
pub fn check_vault_destination(name: &str, origin: &str, auth: &VaultAuth) -> Result<(), ValidationError> {
  if !ITEM_NAME.is_match(name) {
    return Err(ValidationError::new("name"));
  }
  match auth {
    VaultAuth::Header { name } if !HEADER_NAME.is_match(name) || RESERVED_HEADER.is_match(name) => {
      return Err(ValidationError::new("header"));
    }
    VaultAuth::Basic { username } if !BASIC_USERNAME.is_match(username) || utf16_len(username) > 200 => {
      return Err(ValidationError::new("username"));
    }
    _ => {}
  }
  if auth.siteless() {
    if !origin.is_empty() {
      return Err(ValidationError::new("siteless"));
    }
    if matches!(auth, VaultAuth::Command) {
      let variable = command_variable(name);
      if !VARIABLE.is_match(&variable) {
        return Err(ValidationError::new("variable"));
      }
      if RESERVED_VARIABLES.contains(&variable.as_str()) || RESERVED_VARIABLE_PREFIXES.iter().any(|prefix| variable.starts_with(prefix)) {
        return Err(ValidationError::new("reserved_variable"));
      }
    }
    return Ok(());
  }
  if vault_origin(origin).as_deref() != Some(origin) {
    return Err(ValidationError::new("origin"));
  }
  Ok(())
}

/// Where an item is saved: its handle, its site, and how it authenticates.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultDestination {
  /// The handle of a saved item; a new item has none and is named from its title.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub name: Option<String>,
  /// The site, such as `https://www.example.com`; empty for a command variable, card or contact.
  #[serde(default)]
  pub origin: String,
  /// How it authenticates.
  pub auth: VaultAuth,
}

/// An item to save in a vault (rakazo `VaultPutInput`). Without a name it is a new item, named from its title. With a saved item's name,
/// `value` may be left out to change only what is given of the rest; each of the rest left out stays as it is.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[validate(schema(function = "save_target", skip_on_field_errors = false))]
pub struct SaveVaultItem {
  /// Where it is saved.
  pub destination: VaultDestination,
  /// Its value, of its kind.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub value: Option<VaultValue>,
  /// What people call it, such as Home; empty takes one read from the item.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub title: Option<String>,
  /// When a bot should use it, such as For travel.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub note: Option<String>,
  /// What bots may do with it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub policy: Option<VaultPolicy>,
  /// True lets every bot use it and forgets the bots chosen; false limits it to `botIds`.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub all_bots: Option<bool>,
  /// The bots it is limited to.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = BOTS_MAX))]
  pub bot_ids: Option<Vec<String>>,
  /// A login's other sites.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub also_on: Option<Vec<String>>,
}

impl SaveVaultItem {
  /// Trims the texts, saves a pasted page address under its site and other sites as their origins, and brings the value to its one
  /// form, before validation.
  pub fn normalize(&mut self) {
    if let Some(origin) = page_origin(&self.destination.origin) {
      self.destination.origin = origin;
    }
    if let Some(title) = &mut self.title {
      *title = title.trim().to_owned();
    }
    if let Some(note) = &mut self.note {
      *note = note.trim().to_owned();
    }
    if let Some(value) = &mut self.value {
      value.normalize();
    }
    if let Some(sites) = &mut self.also_on {
      for site in sites.iter_mut() {
        if let Some(origin) = other_site_origin(site.trim()) {
          *site = origin;
        }
      }
      let mut seen = HashSet::new();
      sites.retain(|site| seen.insert(site.clone()));
    }
  }
}

/// A new item has a value; a value is of its kind; the destination can be saved; a policy suits the kind; other sites are a login's,
/// each a site a login can be saved for.
fn save_target(request: &SaveVaultItem) -> Result<(), ValidationError> {
  let destination = &request.destination;
  check_vault_destination(
    destination.name.as_deref().unwrap_or("item"),
    &destination.origin,
    &destination.auth,
  )?;
  match &request.value {
    None if destination.name.is_none() => return Err(ValidationError::new("value_required")),
    Some(value) if !value.valid_for(&destination.auth) => return Err(ValidationError::new("value")),
    _ => {}
  }
  if request.title.as_deref().is_some_and(|title| utf16_len(title) > TITLE_MAX)
    || request.note.as_deref().is_some_and(|note| utf16_len(note) > NOTE_MAX)
  {
    return Err(ValidationError::new("label"));
  }
  if request
    .policy
    .is_some_and(|policy| !vault_policy_allowed(&destination.auth, policy))
  {
    return Err(ValidationError::new("policy"));
  }
  if let Some(sites) = &request.also_on
    && (sites.len() > VAULT_ALSO_ON_LIMIT
      || (!sites.is_empty() && destination.auth != VaultAuth::Login)
      || sites.iter().any(|site| other_site_origin(site).as_deref() != Some(site)))
  {
    return Err(ValidationError::new("also_on"));
  }
  Ok(())
}

/// What shows of a saved card: never its number or security code (rakazo `CardSummary`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub name: Option<String>,
  /// The saved contact that bills the card.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub billing: Option<String>,
}

/// What a list shows of an item's value: a login's first visible field and whether it has an authenticator key, a card's summary, or
/// a contact (rakazo `VaultPreview`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultPreview {
  /// A login's first visible field, usually the username or email.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub username: Option<String>,
  /// The login has an authenticator key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub otp: Option<bool>,
  /// A card's summary.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub card: Option<CardSummary>,
  /// A contact.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub contact: Option<ContactFields>,
}

/// What the owner sees of a saved item: never its value (rakazo `BotSecretMetadata`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultItem {
  /// The item's handle.
  pub name: String,
  /// The site it is for; empty for a command variable, card or contact.
  pub origin: String,
  /// How it authenticates; null when its stored settings can't be read, so it can only be removed.
  pub auth: Option<VaultAuth>,
  /// What people call it: the one its owner gave, else one read from the item.
  pub title: String,
  /// When a bot should use it.
  pub note: String,
  /// What shows of its value.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub preview: Option<VaultPreview>,
  /// What bots may do with it.
  pub policy: VaultPolicy,
  /// Every bot may use it.
  pub all_bots: bool,
  /// The bots it is limited to while not every bot may use it.
  pub bot_ids: Vec<String>,
  /// A login's other sites.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub also_on: Option<Vec<String>>,
  /// When it was saved, RFC 3339.
  pub created_at: String,
  /// When it last changed, RFC 3339.
  pub updated_at: String,
}

/// Whether a space replaces the caller's account vault with its own.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceVault {
  /// The space's bots use its own vault for the caller.
  pub overridden: bool,
}

/// One login read from an export file on the person's device; the file itself never leaves it (rakazo `VaultImportRow`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[validate(schema(function = "import_row", skip_on_field_errors = false))]
pub struct VaultImportRow {
  /// What the export calls it.
  pub title: String,
  /// The site, as the export writes it.
  pub origin: String,
  /// The username; empty when it has none.
  pub username: String,
  /// The password.
  pub password: String,
}

/// A row's texts fit what an item holds.
fn import_row(row: &VaultImportRow) -> Result<(), ValidationError> {
  if utf16_len(&row.title) > TITLE_MAX
    || utf16_len(&row.origin) > ORIGIN_MAX
    || utf16_len(&row.username) > 4_096
    || utf16_len(&row.password) > 4_096
  {
    return Err(ValidationError::new("row"));
  }
  Ok(())
}

/// Logins read from an export, saved as new items (rakazo `VaultImportInput`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultImport {
  /// The rows, at most a batch.
  #[validate(length(min = 1, max = VAULT_IMPORT_BATCH_LIMIT), nested)]
  pub rows: Vec<VaultImportRow>,
}

impl VaultImport {
  /// Trims each title before validation.
  pub fn normalize(&mut self) {
    for row in &mut self.rows {
      row.title = row.title.trim().to_owned();
    }
  }
}

/// Why an imported row was not saved (rakazo `VaultImportReason`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum VaultImportReason {
  /// Its site is not an HTTPS address.
  NotHttps,
  /// It has no password.
  NoPassword,
  /// A login for its site and username is saved already.
  Duplicate,
  /// It can't be saved as a login.
  Invalid,
  /// The vault is full.
  Limit,
}

/// How many rows were not saved, by why (rakazo `VaultImportSkipped`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultImportSkipped {
  /// Rows whose site is not an HTTPS address.
  pub not_https: u32,
  /// Rows without a password.
  pub no_password: u32,
  /// Rows saved already.
  pub duplicate: u32,
  /// Rows that can't be saved as a login.
  pub invalid: u32,
  /// Rows that did not fit.
  pub limit: u32,
}

/// A sent row that was not saved, by its place in the rows sent.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultImportMiss {
  /// Its place in the rows sent.
  pub index: u32,
  /// Why it was not saved.
  pub reason: VaultImportReason,
}

/// What an import saved (rakazo `VaultImportResult`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultImportResult {
  /// How many logins were added.
  pub added: u32,
  /// How many rows were not, by why.
  pub skipped: VaultImportSkipped,
  /// Each row not saved.
  pub not_saved: Vec<VaultImportMiss>,
}

impl VaultImportResult {
  /// Counts the row at `index` as not saved for `reason`.
  pub fn skip(&mut self, index: usize, reason: VaultImportReason) {
    let count = match reason {
      VaultImportReason::NotHttps => &mut self.skipped.not_https,
      VaultImportReason::NoPassword => &mut self.skipped.no_password,
      VaultImportReason::Duplicate => &mut self.skipped.duplicate,
      VaultImportReason::Invalid => &mut self.skipped.invalid,
      VaultImportReason::Limit => &mut self.skipped.limit,
    };
    *count = count.saturating_add(1);
    self.not_saved.push(VaultImportMiss {
      index: u32::try_from(index).unwrap_or(u32::MAX),
      reason,
    });
  }
}

/// The site a login read from an export is saved for: the first HTTPS one in a cell that may list several, split by commas or lines.
/// A site written without a scheme is taken as HTTPS when its host has a dot, and a host's trailing dot is dropped (rakazo
/// `vaultImportOrigin`).
#[must_use]
pub fn vault_import_origin(cell: &str) -> Option<String> {
  cell
    .split([',', '\r', '\n'])
    .map(str::trim)
    .filter(|site| !site.is_empty())
    .find_map(|site| {
      let bare = !site.contains("://");
      let mut url = Url::parse(&if bare { format!("https://{site}") } else { site.to_owned() }).ok()?;
      let host = url.host_str()?.trim_end_matches('.').to_owned();
      url.set_host(Some(&host)).ok()?;
      if bare {
        let written: String = site
          .chars()
          .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
          .take_while(|c| !matches!(c, '\\' | '/' | '?' | '#' | ':'))
          .collect();
        let written = written.trim_end_matches('.');
        if !host.contains('.') || (DOTTED_NUMBER.is_match(&host) && !DOTTED_NUMBER.is_match(written)) {
          return None;
        }
      }
      (url.scheme() == "https" && url.username().is_empty() && url.password().is_none()).then(|| url.origin().ascii_serialization())
    })
}

/// The login an import saves for a row: its username, when it has one, and its password (rakazo `vaultImportLogin`).
#[must_use]
pub fn vault_import_login(row: &VaultImportRow) -> VaultValue {
  let mut fields = Vec::with_capacity(2);
  if !row.username.trim().is_empty() {
    fields.push(LoginField {
      label: "Username".to_owned(),
      value: row.username.clone(),
      hidden: false,
    });
  }
  fields.push(LoginField {
    label: "Password".to_owned(),
    value: row.password.clone(),
    hidden: true,
  });
  let mut value = VaultValue::Login(VaultLogin { fields, otp: None });
  value.normalize();
  value
}

/// Whether `value` is a login an item can save.
#[must_use]
pub fn vault_login_valid(value: &VaultValue) -> bool {
  value.valid_for(&VaultAuth::Login)
}

#[cfg(test)]
mod tests {
  use serde_json::{from_value, json};
  use validator::Validate;

  use super::{
    SaveVaultItem, VaultAuth, VaultValue, authenticator_key_valid, check_vault_destination, other_site_origin, vault_import_origin,
    vault_origin,
  };

  fn save(body: serde_json::Value) -> SaveVaultItem {
    let mut request: SaveVaultItem = from_value(body).unwrap();
    request.normalize();
    request
  }

  #[test]
  fn a_site_is_an_https_origin_and_never_a_metadata_service() {
    assert_eq!(vault_origin("https://example.com"), Some("https://example.com".into()));
    for refused in [
      "http://example.com",
      "https://example.com/path",
      "https://user@example.com",
      "https://example.com/?q=1",
      "https://169.254.169.254",
      "https://[::ffff:169.254.169.254]",
      "https://metadata.google.internal",
    ] {
      assert_eq!(vault_origin(refused), None, "{refused}");
    }
    assert_eq!(
      other_site_origin("https://shop.example.com/cart"),
      Some("https://shop.example.com".into())
    );
    assert_eq!(other_site_origin("https://*.example.com"), None);
  }

  #[test]
  fn a_pasted_page_is_saved_under_its_site_and_values_are_of_their_kind() {
    let login = save(json!({
      "destination": { "origin": "https://example.com/login?next=1", "auth": { "type": "login" } },
      "value": { "fields": [{ "label": " Username ", "value": " ada ", "hidden": false }, { "label": "Password", "value": " pw ", "hidden": true }] },
    }));
    login.validate().unwrap();
    assert_eq!(login.destination.origin, "https://example.com");
    let VaultValue::Login(value) = login.value.unwrap() else {
      panic!("a login")
    };
    assert_eq!(
      (value.fields[0].label.as_str(), value.fields[0].value.as_str()),
      ("Username", "ada")
    );
    assert_eq!(value.fields[1].value, " pw ", "a hidden value is kept as typed");

    for (body, why) in [
      (
        json!({ "destination": { "auth": { "type": "login" } }, "value": { "fields": [{ "label": "P", "value": "x", "hidden": true }] } }),
        "a login without a site",
      ),
      (
        json!({ "destination": { "origin": "https://example.com", "auth": { "type": "card" } }, "value": { "card": { "number": "4242424242424242", "expMonth": 1, "expYear": 2030 } } }),
        "a card with a site",
      ),
      (
        json!({ "destination": { "auth": { "type": "card" } }, "value": { "card": { "number": "4242424242424241", "expMonth": 1, "expYear": 2030 } } }),
        "a number that fails Luhn",
      ),
      (
        json!({ "destination": { "auth": { "type": "contact" } }, "value": { "contact": { "name": "  " } } }),
        "an empty contact",
      ),
      (
        json!({ "destination": { "auth": { "type": "command" } }, "value": { "value": "x" }, "title": "x" }),
        "fine",
      ),
      (
        json!({ "destination": { "name": "path", "auth": { "type": "command" } }, "value": { "value": "x" } }),
        "a reserved variable",
      ),
      (
        json!({ "destination": { "auth": { "type": "command" } } }),
        "a new item without its value",
      ),
      (
        json!({ "destination": { "auth": { "type": "contact" } }, "value": { "contact": { "name": "Ada" } }, "policy": "off" }),
        "a contact's policy",
      ),
      (
        json!({ "destination": { "origin": "https://example.com", "auth": { "type": "bearer" } }, "value": { "value": "k" }, "policy": "ask" }),
        "asking first for a key",
      ),
      (
        json!({ "destination": { "origin": "https://example.com", "auth": { "type": "bearer" } }, "value": { "value": "k" }, "alsoOn": ["https://a.example.com"] }),
        "other sites for a key",
      ),
      (
        json!({ "destination": { "origin": "https://example.com", "auth": { "type": "header", "name": "Cookie" } }, "value": { "value": "k" } }),
        "a reserved header",
      ),
      (
        json!({ "destination": { "origin": "https://example.com", "auth": { "type": "bearer" } }, "value": { "fields": [] } }),
        "a login value for a key",
      ),
    ] {
      let request = save(body);
      assert_eq!(request.validate().is_ok(), why == "fine", "{why}");
    }
  }

  #[test]
  fn command_variables_must_be_exportable() {
    check_vault_destination("deploy-key", "", &VaultAuth::Command).unwrap();
    check_vault_destination("ld_preload", "", &VaultAuth::Command).unwrap_err();
    check_vault_destination("pairidaeza_token", "", &VaultAuth::Command).unwrap_err();
  }

  #[test]
  fn authenticator_keys_are_base32_or_totp_links() {
    assert!(authenticator_key_valid("JBSW Y3DP EHPK 3PXP"));
    assert!(authenticator_key_valid(
      "otpauth://totp/Ex:ada?secret=JBSWY3DPEHPK3PXP&issuer=Ex&digits=8"
    ));
    assert!(!authenticator_key_valid("otpauth://hotp/Ex:ada?secret=JBSWY3DPEHPK3PXP"));
    assert!(!authenticator_key_valid("otpauth://totp/Ex:ada?secret=JBSWY3DPEHPK3PXP&digits=7"));
    assert!(!authenticator_key_valid("not a key"));
    assert!(!authenticator_key_valid("JBSWY3DPEHPK3PX"), "a secret that is not whole bytes");
  }

  #[test]
  fn an_import_reads_the_first_https_site_of_a_cell() {
    assert_eq!(vault_import_origin("example.com."), Some("https://example.com".into()));
    assert_eq!(
      vault_import_origin("http://a.example, https://b.example/login"),
      Some("https://b.example".into())
    );
    assert_eq!(vault_import_origin("my bank.com"), None);
    assert_eq!(vault_import_origin("3.14"), None);
    assert_eq!(vault_import_origin("localhost"), None);
  }
}
