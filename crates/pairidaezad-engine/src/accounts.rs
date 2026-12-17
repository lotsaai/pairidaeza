use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use deadpool_postgres::{GenericClient, Pool};
use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use pairidaezad_storage::{
  DeleteApiKey, DeleteMcpClient, DeleteTrustedSite, DeleteUserDevice, GetDisplayName, GetPreferences, GetPreferencesRow, GetProfile,
  InsertApiKey, InsertExportToken, InsertTrustedSite, InsertUserDevice, ListApiKeys, ListMcpClients, ListTrustedSites, ListUserDevices,
  LockDeviceOwner, SetDisplayName, TakeExportToken, UpdatePreferences,
};
use protocol::{
  ApiKey, CreateApiKey, CreatedApiKey, DEVICE_LIMIT, DevicePlatform, ExportToken, McpClient, PairDevice, PairedDevice, Preferences,
  PreferencesPatch, Profile, RenameProfile, TrustedSite, User, UserDevice, UserDeviceList, UserPhone,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;
use validator::Validate;

use crate::{Error, Identity, Result, ids::Named};

const API_KEY_PREFIX: &str = "pdz_";
const SECRET_BYTES: usize = 32;
const API_KEY_START_CHARS: usize = 10;
pub(crate) const EXPORT_TOKEN_LIFETIME: SignedDuration = SignedDuration::from_mins(5);

/// Each person's own name, preferences, trusted sites, API keys, MCP clients, paired devices and export tokens.
#[derive(Clone, Debug)]
pub struct Accounts {
  pool: Pool,
}

pub(crate) fn spelled(value: impl Serialize) -> Result<String> {
  Ok(serde_json::from_value(serde_json::to_value(value)?)?)
}

pub(crate) fn parsed<T: DeserializeOwned>(text: String) -> Result<T> {
  Ok(serde_json::from_value(Value::String(text))?)
}

pub(crate) fn random_secret() -> Result<String> {
  let mut bytes = [0_u8; SECRET_BYTES];
  getrandom::fill(&mut bytes)?;
  Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}

pub(crate) fn digest(secret: &str) -> Vec<u8> {
  Sha256::digest(secret.as_bytes()).to_vec()
}

impl Accounts {
  pub(crate) fn new(pool: Pool) -> Self {
    Self { pool }
  }

  /// `user` as the identity provider tells who they are, with the name the caller chose, when they chose one, in place of the
  /// provider's, read on `client`.
  ///
  /// # Errors
  /// Returns a database error.
  pub(crate) async fn named(&self, client: &impl GenericClient, caller: &Identity, mut user: User) -> Result<User> {
    let chosen = GetDisplayName::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(client)
      .await?
      .and_then(|row| row.display_name);
    if let Some(name) = chosen {
      user.name = name;
    }
    Ok(user)
  }

  /// The caller's name and email.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database error.
  pub async fn profile(&self, caller: &Identity) -> Result<Profile> {
    let client = self.pool.get().await?;
    let row = GetProfile::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(Profile {
      name: row.name,
      email: row.email,
    })
  }

  /// Gives the caller the name `request` holds, in place of their identity provider's.
  ///
  /// # Errors
  /// Returns an invalid request, not found when the caller has no user record, or a database error.
  pub async fn rename(&self, caller: &Identity, mut request: RenameProfile) -> Result<Profile> {
    request.normalize();
    request.validate()?;
    let client = self.pool.get().await?;
    let row = SetDisplayName::builder()
      .display_name(Some(&request.name))
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(Profile {
      name: row.name,
      email: row.email,
    })
  }

  /// The caller's preferences.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database error.
  pub async fn preferences(&self, caller: &Identity) -> Result<Preferences> {
    self.preferences_in(&self.pool.get().await?, caller).await
  }

  /// The caller's preferences, read on `client`.
  pub(crate) async fn preferences_in(&self, client: &impl GenericClient, caller: &Identity) -> Result<Preferences> {
    let row = GetPreferences::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::NotFound)?;
    Self::preferences_of(row)
  }

  /// Changes the preferences `patch` holds and answers them all.
  ///
  /// # Errors
  /// Returns an invalid request, an unknown-time-zone error for a zone this server cannot convert dates into, not found when the
  /// caller has no user record, or a database error.
  pub async fn update_preferences(&self, caller: &Identity, patch: &PreferencesPatch) -> Result<Preferences> {
    patch.validate()?;
    if let Some(zone) = &patch.timezone {
      TimeZone::get(zone).map_err(|source| Error::UnknownTimeZone {
        zone: zone.clone(),
        source,
      })?;
    }
    let appearance = patch.appearance.map(spelled).transpose()?;
    let bot_avatar_set = patch.bot_avatar_set.map(spelled).transpose()?;
    let sidebar_density = patch.sidebar_density.map(spelled).transpose()?;
    let language = patch.language.map(spelled).transpose()?;
    let lab = patch.lab_toggle.map(|toggle| spelled(toggle.feature)).transpose()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    GetPreferences::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    let row = UpdatePreferences::builder()
      .appearance(appearance.as_deref())
      .bot_avatar_set(bot_avatar_set.as_deref())
      .sidebar_density(sidebar_density.as_deref())
      .language(language.as_deref())
      .timezone(patch.timezone.as_deref())
      .send_with_enter(patch.send_with_enter)
      .composer_model_picker(patch.composer_model_picker)
      .stream_replies(patch.stream_replies)
      .show_tool_activity(patch.show_tool_activity)
      .load_web_images(patch.load_web_images)
      .notification_sounds(patch.notification_sounds)
      .call_auto_language(patch.call_auto_language)
      .lab(lab.as_deref())
      .lab_enabled(patch.lab_toggle.map(|toggle| toggle.enabled))
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Self::preferences_of(GetPreferencesRow {
      appearance: row.appearance,
      bot_avatar_set: row.bot_avatar_set,
      sidebar_density: row.sidebar_density,
      language: row.language,
      timezone: row.timezone,
      send_with_enter: row.send_with_enter,
      composer_model_picker: row.composer_model_picker,
      stream_replies: row.stream_replies,
      show_tool_activity: row.show_tool_activity,
      load_web_images: row.load_web_images,
      notification_sounds: row.notification_sounds,
      call_auto_language: row.call_auto_language,
      labs: row.labs,
    })
  }

  fn preferences_of(row: GetPreferencesRow) -> Result<Preferences> {
    Ok(Preferences {
      appearance: parsed(row.appearance)?,
      bot_avatar_set: parsed(row.bot_avatar_set)?,
      sidebar_density: parsed(row.sidebar_density)?,
      language: parsed(row.language)?,
      timezone: row.timezone,
      send_with_enter: row.send_with_enter,
      composer_model_picker: row.composer_model_picker,
      stream_replies: row.stream_replies,
      show_tool_activity: row.show_tool_activity,
      load_web_images: row.load_web_images,
      notification_sounds: row.notification_sounds,
      call_auto_language: row.call_auto_language,
      labs: row.labs.into_iter().map(parsed).collect::<Result<_>>()?,
    })
  }

  /// The sites the caller trusts, in the order they trusted them.
  ///
  /// # Errors
  /// Returns a database error.
  pub async fn trusted_sites(&self, caller: &Identity) -> Result<Vec<String>> {
    let client = self.pool.get().await?;
    Ok(
      ListTrustedSites::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .build()
        .query_many(&client)
        .await?
        .into_iter()
        .map(|row| row.site)
        .collect(),
    )
  }

  /// Trusts the caller's `site`; trusting it again changes nothing. Answers the sites trusted after.
  ///
  /// # Errors
  /// Returns an invalid request, or a database error.
  pub async fn trust_site(&self, caller: &Identity, mut site: TrustedSite) -> Result<Vec<String>> {
    site.normalize();
    site.validate()?;
    let client = self.pool.get().await?;
    InsertTrustedSite::builder()
      .site(&site.site)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&client)
      .await?;
    drop(client);
    self.trusted_sites(caller).await
  }

  /// Stops trusting `site`.
  ///
  /// # Errors
  /// Returns an invalid request, not found when the caller does not trust it, or a database error.
  pub async fn distrust_site(&self, caller: &Identity, mut site: TrustedSite) -> Result<()> {
    site.normalize();
    site.validate()?;
    let client = self.pool.get().await?;
    let deleted = DeleteTrustedSite::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .site(&site.site)
      .build()
      .query_many(&client)
      .await?;
    if deleted.is_empty() { Err(Error::NotFound) } else { Ok(()) }
  }

  /// The caller's API keys, oldest first, without the keys.
  ///
  /// # Errors
  /// Returns a database error.
  pub async fn api_keys(&self, caller: &Identity) -> Result<Vec<ApiKey>> {
    let client = self.pool.get().await?;
    Ok(
      ListApiKeys::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .build()
        .query_many(&client)
        .await?
        .into_iter()
        .map(|row| ApiKey {
          id: row.id.to_string(),
          name: row.name,
          start: row.start,
          last_used_at: row.last_used_at.map(|at| at.to_string()),
          created_at: row.created_at.to_string(),
        })
        .collect(),
    )
  }

  /// Makes the caller a new API key named as `request` asks: the answer is the only place the key appears, as only its hash is kept.
  ///
  /// # Errors
  /// Returns an invalid request, not found when the caller has no user record, a randomness error, or a database error.
  pub async fn create_api_key(&self, caller: &Identity, mut request: CreateApiKey) -> Result<CreatedApiKey> {
    request.normalize();
    request.validate()?;
    let key = format!("{API_KEY_PREFIX}{}", random_secret()?);
    let start: String = key.chars().take(API_KEY_START_CHARS).collect();
    let id = Uuid::now_v7();
    let client = self.pool.get().await?;
    let row = InsertApiKey::builder()
      .id(id)
      .name(&request.name)
      .start(&start)
      .key_hash(&digest(&key))
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(CreatedApiKey {
      listed: ApiKey {
        id: id.to_string(),
        name: request.name,
        start,
        last_used_at: None,
        created_at: row.created_at.to_string(),
      },
      key,
    })
  }

  /// Revokes the caller's API key `id`: anything using it stops working.
  ///
  /// # Errors
  /// Returns not found for a key that is not the caller's, or a database error.
  pub async fn revoke_api_key(&self, caller: &Identity, id: &str) -> Result<()> {
    let id: Uuid = id.named()?;
    let client = self.pool.get().await?;
    let deleted = DeleteApiKey::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_many(&client)
      .await?;
    if deleted.is_empty() { Err(Error::NotFound) } else { Ok(()) }
  }

  /// The MCP clients that act for the caller, oldest first.
  ///
  /// # Errors
  /// Returns a database error.
  pub async fn mcp_clients(&self, caller: &Identity) -> Result<Vec<McpClient>> {
    let client = self.pool.get().await?;
    Ok(
      ListMcpClients::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .build()
        .query_many(&client)
        .await?
        .into_iter()
        .map(|row| McpClient {
          id: row.id.to_string(),
          label: row.label,
        })
        .collect(),
    )
  }

  /// Disconnects the caller's MCP client `id`: it can no longer act for them.
  ///
  /// # Errors
  /// Returns not found for a client that is not the caller's, or a database error.
  pub async fn disconnect_mcp_client(&self, caller: &Identity, id: &str) -> Result<()> {
    let id: Uuid = id.named()?;
    let client = self.pool.get().await?;
    let deleted = DeleteMcpClient::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_many(&client)
      .await?;
    if deleted.is_empty() { Err(Error::NotFound) } else { Ok(()) }
  }

  /// Pairs the device `request` describes with the caller's account; the answer is the only place its token appears, as only its
  /// hash is kept.
  ///
  /// # Errors
  /// Returns an invalid request, not found when the caller has no user record, a device limit error when they already paired as many
  /// devices of its kind as a person may, a randomness error, or a database error.
  pub async fn pair_device(&self, caller: &Identity, request: &PairDevice) -> Result<PairedDevice> {
    request.validate()?;
    let token = random_secret()?;
    let id = Uuid::now_v7();
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = LockDeviceOwner::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    InsertUserDevice::builder()
      .id(id)
      .user_id(owner.id)
      .name(&request.name)
      .platform(&spelled(request.platform)?)
      .token_hash(&digest(&token))
      .device_limit(DEVICE_LIMIT)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::DeviceLimit {
        phone: request.platform.is_phone(),
      })?;
    transaction.commit().await?;
    Ok(PairedDevice {
      device_id: id.to_string(),
      user_id: owner.id.to_string(),
      token,
    })
  }

  /// The computers and phones paired to the caller's account, oldest first. Nothing connects a device here yet, so none is connected
  /// or bound to bots.
  ///
  /// # Errors
  /// Returns a database error, or a stored platform this version does not know.
  pub async fn devices(&self, caller: &Identity) -> Result<UserDeviceList> {
    let client = self.pool.get().await?;
    let rows = ListUserDevices::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&client)
      .await?;
    let mut list = UserDeviceList {
      devices: Vec::new(),
      phones: Vec::new(),
    };
    for row in rows {
      let platform: DevicePlatform = parsed(row.platform)?;
      if platform.is_phone() {
        list.phones.push(UserPhone {
          device_id: row.id.to_string(),
          name: row.name,
        });
      } else {
        list.devices.push(UserDevice {
          device_id: row.id.to_string(),
          name: row.name,
          platform,
          connected: false,
          bound: false,
        });
      }
    }
    Ok(list)
  }

  /// Removes the caller's device `id`: its token stops working.
  ///
  /// # Errors
  /// Returns not found for a device that is not the caller's, or a database error.
  pub async fn remove_device(&self, caller: &Identity, id: &str) -> Result<()> {
    let id: Uuid = id.named()?;
    let client = self.pool.get().await?;
    let deleted = DeleteUserDevice::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_many(&client)
      .await?;
    if deleted.is_empty() { Err(Error::NotFound) } else { Ok(()) }
  }

  /// A token that downloads the caller's data export once, within a few minutes; only its hash is kept.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, a randomness or time error, or a database error.
  pub async fn export_token(&self, caller: &Identity) -> Result<ExportToken> {
    let token = random_secret()?;
    let expires_at = Timestamp::now().checked_add(EXPORT_TOKEN_LIFETIME)?;
    let client = self.pool.get().await?;
    InsertExportToken::builder()
      .token_hash(&digest(&token))
      .expires_at(&expires_at)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(ExportToken { token })
  }

  pub(crate) async fn take_export_token(&self, token: &str) -> Result<Uuid> {
    let client = self.pool.get().await?;
    TakeExportToken::builder()
      .token_hash(&digest(token))
      .build()
      .query_opt(&client)
      .await?
      .map(|row| row.user_id)
      .ok_or(Error::NotFound)
  }
}
