//! Voice: each person's connections to speech providers, account-wide and sealed under their keyring, and what each copy of their
//! voice chose for them (the account's, or a space's own for them): the connection it speaks with, its voice and speech model. The
//! engine's operations here reach the providers (rakazo `calls/voice.ts`), with the key of the account's model connection when a
//! connection uses one.

mod providers;
mod server;

use bot_runtime::Runtime;
use deadpool_postgres::{GenericClient, Pool};
use pairidaeza_cipher::{ContentCipher, EntityKind, FieldName, FieldSpec, JsonEncoded, Keyring, Location};
use pairidaezad_storage::{
  ClearVoiceDefault, CopyAccountVoicePreferences, DeleteSpaceVoicePreferences, DeleteVoiceConnection, DeleteVoiceOverride, GetDefaultVoice,
  GetVoiceConnection, GetVoiceMember, GetVoiceOverride, GetVoicePreference, GetVoiceUser, InsertVoiceConnection, InsertVoiceOverride,
  ListSealedVoiceConnections, ListVoiceConnections, ListVoicePreferences, LockVoiceUser, MoveStaleVoices, ResealVoiceConnection,
  SaveVoicePreference, UpdateVoiceConnection,
};
use protocol::{
  ConnectVoice, SetSpeechModel, SetVoice, SpaceVoice, VOICE_KEY_MIN, VoiceCatalogEntry, VoiceCredential, VoiceInfo, VoiceModelConnection,
  VoiceModelInfo, VoiceStatus,
};
use reqwest::Client;
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use self::providers::Clip;
use self::{
  providers::{Access, Provider, speech_model_id},
  server::{Server, ServerForm, choices_changed, server_secret},
};
use crate::{Engine, Error, Identity, PostgresHost, Result, ids::Named};

/// A connection's sealed secret, as the authenticated data names it.
static SECRET: FieldSpec = FieldSpec::new(EntityKind::from_static("voice_connection"), FieldName::from_static("secret"));

/// How many values one page of resealing reads.
const PAGE: i64 = 500;

/// What a connection's sealed secret holds.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Secret {
  /// The person's key.
  Key {
    /// The key.
    key: String,
  },
  /// One of the account's model connections to the provider, read at each use so a reconnect there carries over; none names the
  /// newest (rakazo `modelConnectionVoiceSecret`).
  #[serde(rename_all = "camelCase")]
  ModelConnection {
    /// The model connection's id.
    credential_id: Option<String>,
  },
  /// A provider that needs no key.
  Keyless,
  /// A self-hosted server.
  Server(Server),
}

/// A secret as its sealed plaintext.
type SealedSecret = JsonEncoded<Secret>;

/// Which copy of the caller's voice a call reads or writes.
#[derive(Clone, Copy, Debug)]
pub enum VoiceCopy<'a> {
  /// The account's, which every space uses unless it has its own.
  Account,
  /// The space's own, for the caller, who must belong to it.
  Space(&'a str),
}

/// The person a copy belongs to, and the space of a space's own.
#[derive(Clone, Copy, Debug)]
struct Owner {
  user_id: Uuid,
  space_id: Option<Uuid>,
}

/// A connection and what a copy chose for it.
#[derive(Debug)]
struct Loaded {
  provider: Provider,
  secret: Secret,
  voice_id: String,
  speech_model: Option<String>,
}

/// Where a connection's secret is stored: the row `id` of `user`, under the user's keyring.
fn location<'a>(user: &'a str, id: &'a str) -> Location<'a> {
  Location {
    keyring: Keyring::User(user),
    field: &SECRET,
    row_id: id,
    owner: user,
  }
}

/// A speech model override: empty clears it, anything else must be a header-safe id (rakazo `speechModelValue`).
fn speech_model_value(value: &str) -> Result<Option<String>> {
  let trimmed = value.trim();
  if trimmed.is_empty() {
    return Ok(None);
  }
  if !speech_model_id(trimmed) {
    return Err(Error::VoiceSetup {
      message: "That speech model id is not valid.".to_owned(),
    });
  }
  Ok(Some(trimmed.to_owned()))
}

/// A connection as Settings shows it, never its key (rakazo `toVoiceCredential`).
fn credential(
  id: Uuid,
  provider: Provider,
  secret: Option<&Secret>,
  is_default: bool,
  voice_id: String,
  speech_model: Option<String>,
) -> VoiceCredential {
  let server = match secret {
    Some(Secret::Server(server)) => Some(server),
    _ => None,
  };
  let link = match secret {
    Some(Secret::ModelConnection { credential_id }) if provider.model_connection() => Some(credential_id.clone()),
    _ => None,
  };
  VoiceCredential {
    id: id.to_string(),
    provider: provider.id().to_owned(),
    provider_name: Some(provider.name().to_owned()),
    has_key: link.is_none(),
    model_credential_id: link.flatten(),
    is_default,
    voice_id,
    speech_model: speech_model.unwrap_or_default(),
    transcribe: provider.transcribe(),
    endpoint: server.map(|server| server.base_url.clone()).unwrap_or_default(),
    stt_endpoint: server.and_then(|server| server.stt_base_url.clone()).unwrap_or_default(),
    tts_model: server.map(|server| server.tts_model.clone()).unwrap_or_default(),
    stt_model: server.map(|server| server.stt_model.clone()).unwrap_or_default(),
    transcription_vocabulary: server.and_then(|server| server.transcription_vocabulary.clone()),
  }
}

/// What a copy speaks with (rakazo `toVoiceStatus`).
fn status(speaking: Option<(Provider, &str)>) -> VoiceStatus {
  VoiceStatus {
    configured: speaking.is_some(),
    ready: speaking.is_some_and(|(_, voice)| !voice.is_empty()),
    transcribe: speaking.is_some_and(|(provider, _)| provider.transcribe()),
    provider: speaking.map(|(provider, _)| provider.id().to_owned()),
    voice_id: speaking.map(|(_, voice)| voice.to_owned()).unwrap_or_default(),
  }
}

/// Each person's voice connections and the choices of each copy of their voice.
#[derive(Clone, Debug)]
pub struct Voice {
  pool: Pool,
  cipher: ContentCipher,
  http: Client,
}

impl Voice {
  /// Voice in the database behind `pool`, sealed with `cipher`, reaching providers with `http`, without accessing any of them.
  pub(crate) fn new(pool: Pool, cipher: ContentCipher, http: Client) -> Self {
    Self { pool, cipher, http }
  }

  /// The copy `copy` names: the caller's account, or a space they belong to; a write holds the user, and their place in the space,
  /// until its transaction ends, so two writes take turns.
  async fn owner(client: &impl GenericClient, caller: &Identity, copy: VoiceCopy<'_>, write: bool) -> Result<Owner> {
    let user_id = if write {
      LockVoiceUser::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .build()
        .query_opt(client)
        .await?
        .map(|row| row.id)
    } else {
      GetVoiceUser::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .build()
        .query_opt(client)
        .await?
        .map(|row| row.id)
    }
    .ok_or(Error::NotFound)?;
    let space_id = match copy {
      VoiceCopy::Account => None,
      VoiceCopy::Space(space) => {
        let space_id: Uuid = space.named()?;
        GetVoiceMember::builder()
          .space_id(space_id)
          .user_id(user_id)
          .build()
          .query_opt(client)
          .await?
          .ok_or(Error::NotFound)?;
        Some(space_id)
      }
    };
    Ok(Owner { user_id, space_id })
  }

  /// Opens a connection's secret.
  async fn open(&self, user: Uuid, id: Uuid, sealed: Vec<u8>) -> Result<Secret> {
    let (user, id) = (user.to_string(), id.to_string());
    let opened: SealedSecret = self.cipher.open(&location(&user, &id), sealed).await?;
    Ok(opened.0)
  }

  /// Seals a connection's secret.
  async fn seal(&self, user: Uuid, id: Uuid, secret: Secret) -> Result<Vec<u8>> {
    let (user, id) = (user.to_string(), id.to_string());
    Ok(self.cipher.seal(&location(&user, &id), &SealedSecret::new(secret)).await?)
  }

  /// Whether the space uses its own voice for the caller instead of their account's.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database error.
  pub async fn space_override(&self, caller: &Identity, space: &str) -> Result<SpaceVoice> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, VoiceCopy::Space(space), false).await?;
    let overridden = GetVoiceOverride::builder()
      .space_id(owner.space_id.ok_or(Error::NotFound)?)
      .user_id(owner.user_id)
      .build()
      .query_one(&client)
      .await?
      .overridden;
    Ok(SpaceVoice { overridden })
  }

  /// Makes the space use its own voice for the caller, starting from their account's choices, or their account's again, forgetting
  /// the space's own (rakazo `setSpaceSettingOverride` for `voice`). Asking for what already holds changes nothing.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database error.
  pub async fn set_space_override(&self, caller: &Identity, space: &str, overridden: bool) -> Result<()> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, VoiceCopy::Space(space), true).await?;
    let (user_id, space_id) = (owner.user_id, owner.space_id.ok_or(Error::NotFound)?);
    let changed = if overridden {
      !InsertVoiceOverride::builder()
        .space_id(space_id)
        .user_id(user_id)
        .build()
        .query_many(&transaction)
        .await?
        .is_empty()
    } else {
      !DeleteVoiceOverride::builder()
        .space_id(space_id)
        .user_id(user_id)
        .build()
        .query_many(&transaction)
        .await?
        .is_empty()
    };
    if changed {
      DeleteSpaceVoicePreferences::builder()
        .user_id(user_id)
        .space_id(space_id)
        .build()
        .query_many(&transaction)
        .await?;
      if overridden {
        CopyAccountVoicePreferences::builder()
          .space_id(space_id)
          .user_id(user_id)
          .build()
          .query_many(&transaction)
          .await?;
      }
    }
    transaction.commit().await?;
    Ok(())
  }

  /// The caller's connections, newest first, with what the copy chose for each; a secret that cannot be opened still lists its
  /// connection (rakazo `voice.credentials`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database error.
  pub async fn credentials(&self, caller: &Identity, copy: VoiceCopy<'_>) -> Result<Vec<VoiceCredential>> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, copy, false).await?;
    let rows = ListVoiceConnections::builder()
      .user_id(owner.user_id)
      .build()
      .query_many(&client)
      .await?;
    let preferences = ListVoicePreferences::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_many(&client)
      .await?;
    let mut listed = Vec::with_capacity(rows.len());
    for row in rows {
      let Ok(provider) = Provider::of(&row.provider) else {
        continue;
      };
      let secret = self.open(owner.user_id, row.id, row.secret).await.ok();
      let chosen = preferences.iter().find(|preference| preference.connection_id == row.id);
      listed.push(credential(
        row.id,
        provider,
        secret.as_ref(),
        chosen.is_some_and(|preference| preference.is_default),
        chosen.map(|preference| preference.voice_id.clone()).unwrap_or_default(),
        chosen.and_then(|preference| preference.speech_model.clone()),
      ));
    }
    Ok(listed)
  }

  /// What the copy speaks with (rakazo `effectiveVoiceStatus`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database error.
  pub async fn status(&self, caller: &Identity, copy: VoiceCopy<'_>) -> Result<VoiceStatus> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, copy, false).await?;
    let found = GetDefaultVoice::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_opt(&client)
      .await?;
    Ok(match found {
      Some(row) => match Provider::of(&row.provider) {
        Ok(provider) => status(Some((provider, &row.voice_id))),
        Err(_) => status(None),
      },
      None => status(None),
    })
  }

  /// The connection to `provider`, or the one the copy speaks with, and what the copy chose for it; none when there is none.
  async fn load(&self, caller: &Identity, copy: VoiceCopy<'_>, provider: Option<&str>) -> Result<Option<Loaded>> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, copy, false).await?;
    let (provider, id, sealed, voice_id, speech_model) = match provider {
      Some(provider) => {
        let provider = Provider::of(provider)?;
        let Some(row) = GetVoiceConnection::builder()
          .user_id(owner.user_id)
          .provider(provider.id())
          .build()
          .query_opt(&client)
          .await?
        else {
          return Ok(None);
        };
        let chosen = GetVoicePreference::builder()
          .user_id(owner.user_id)
          .space_id(owner.space_id)
          .connection_id(row.id)
          .build()
          .query_opt(&client)
          .await?;
        let (voice_id, speech_model) = chosen.map(|chosen| (chosen.voice_id, chosen.speech_model)).unwrap_or_default();
        (provider, row.id, row.secret, voice_id, speech_model)
      }
      None => {
        let Some(row) = GetDefaultVoice::builder()
          .user_id(owner.user_id)
          .space_id(owner.space_id)
          .build()
          .query_opt(&client)
          .await?
        else {
          return Ok(None);
        };
        (Provider::of(&row.provider)?, row.id, row.secret, row.voice_id, row.speech_model)
      }
    };
    Ok(Some(Loaded {
      provider,
      secret: self.open(owner.user_id, id, sealed).await?,
      voice_id,
      speech_model,
    }))
  }

  /// Saves `secret` as the caller's connection to `provider` and makes it the copy's, with `voice_id` or the one the copy kept, and the
  /// speech model `speech_model` when given; every other copy whose voice the new server or model lacks moves to it.
  #[expect(clippy::too_many_arguments, reason = "one save of a connection and the copy's choice for it")]
  async fn save(
    &self,
    caller: &Identity,
    copy: VoiceCopy<'_>,
    provider: Provider,
    secret: Secret,
    voice_id: String,
    speech_model: Option<Option<String>>,
    changed: Option<Vec<String>>,
  ) -> Result<VoiceCredential> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, copy, true).await?;
    let existing = GetVoiceConnection::builder()
      .user_id(owner.user_id)
      .provider(provider.id())
      .build()
      .query_opt(&transaction)
      .await?;
    let id = existing.as_ref().map_or_else(Uuid::now_v7, |row| row.id);
    let sealed = self.seal(owner.user_id, id, secret.clone()).await?;
    let previous = match existing {
      Some(_) => {
        UpdateVoiceConnection::builder()
          .secret(&sealed)
          .id(id)
          .build()
          .query_one(&transaction)
          .await?;
        GetVoicePreference::builder()
          .user_id(owner.user_id)
          .space_id(owner.space_id)
          .connection_id(id)
          .build()
          .query_opt(&transaction)
          .await?
      }
      None => {
        InsertVoiceConnection::builder()
          .id(id)
          .user_id(owner.user_id)
          .provider(provider.id())
          .secret(&sealed)
          .build()
          .query_one(&transaction)
          .await?;
        None
      }
    };
    let kept = if changed.is_some() {
      None
    } else {
      previous.as_ref().map(|row| row.voice_id.clone())
    };
    let selected = if voice_id.is_empty() { kept.unwrap_or_default() } else { voice_id };
    let speech_model = speech_model.unwrap_or_else(|| previous.and_then(|row| row.speech_model));
    ClearVoiceDefault::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .connection_id(id)
      .build()
      .query_many(&transaction)
      .await?;
    SaveVoicePreference::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .connection_id(id)
      .voice_id(Some(selected.as_str()))
      .speech_model(speech_model.as_deref())
      .is_default(Some(true))
      .set_speech_model(true)
      .build()
      .query_one(&transaction)
      .await?;
    if let Some(valid) = changed {
      MoveStaleVoices::builder()
        .voice_id(&selected)
        .user_id(owner.user_id)
        .connection_id(id)
        .space_id(owner.space_id)
        .voice_ids(&valid)
        .build()
        .query_many(&transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(credential(id, provider, Some(&secret), true, selected, speech_model))
  }

  /// Disconnects the caller's provider, with what every copy chose for it (rakazo `disconnectVoiceCredential`); nothing connected is
  /// nothing to do.
  ///
  /// # Errors
  /// Returns an unknown-provider error for an empty id, not found when the caller has no user record, or a database error.
  pub async fn disconnect(&self, caller: &Identity, provider: &str) -> Result<()> {
    let provider = provider.trim();
    if provider.is_empty() {
      return Err(Error::UnknownVoiceProvider);
    }
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, VoiceCopy::Account, true).await?;
    DeleteVoiceConnection::builder()
      .user_id(owner.user_id)
      .provider(provider)
      .build()
      .query_many(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(())
  }

  /// Makes `voice`'s provider the one the copy speaks with, with that voice (rakazo `voice.setVoice`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, a not-connected error when there is no connection
  /// to pick from, or a database error.
  pub async fn set_voice(&self, caller: &Identity, copy: VoiceCopy<'_>, voice: &SetVoice) -> Result<VoiceStatus> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, copy, true).await?;
    let found = match &voice.provider {
      Some(provider) => GetVoiceConnection::builder()
        .user_id(owner.user_id)
        .provider(provider)
        .build()
        .query_opt(&transaction)
        .await?
        .map(|row| (row.id, provider.clone())),
      None => GetDefaultVoice::builder()
        .user_id(owner.user_id)
        .space_id(owner.space_id)
        .build()
        .query_opt(&transaction)
        .await?
        .map(|row| (row.id, row.provider)),
    };
    let (id, provider) = found.ok_or(Error::VoiceNotConnected)?;
    let provider = Provider::of(&provider)?;
    ClearVoiceDefault::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .connection_id(id)
      .build()
      .query_many(&transaction)
      .await?;
    SaveVoicePreference::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .connection_id(id)
      .voice_id(Some(voice.voice_id.as_str()))
      .speech_model(None)
      .is_default(Some(true))
      .set_speech_model(false)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(status(Some((provider, &voice.voice_id))))
  }

  /// Saves the copy's speech model for its connection to `provider`; a voice the new model lacks is replaced with its first in the same
  /// save, and a copy that never chose for the connection only takes a model, not the default (rakazo `updateVoiceSpeechModel`).
  async fn save_speech_model(
    &self,
    caller: &Identity,
    copy: VoiceCopy<'_>,
    provider: Provider,
    speech_model: Option<String>,
    model_voices: Option<Vec<VoiceInfo>>,
  ) -> Result<VoiceCredential> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, copy, true).await?;
    let found = GetVoiceConnection::builder()
      .user_id(owner.user_id)
      .provider(provider.id())
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::VoiceNotConnected)?;
    let secret = self.open(owner.user_id, found.id, found.secret).await.ok();
    let preference = GetVoicePreference::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .connection_id(found.id)
      .build()
      .query_opt(&transaction)
      .await?;
    if preference.is_none() && speech_model.is_none() {
      return Ok(credential(found.id, provider, secret.as_ref(), false, String::new(), None));
    }
    let current = preference.map(|row| row.voice_id).unwrap_or_default();
    let replacement = model_voices
      .filter(|voices| !voices.is_empty() && !voices.iter().any(|voice| voice.id == current))
      .and_then(|voices| voices.into_iter().next())
      .map(|voice| voice.id);
    let saved = SaveVoicePreference::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .connection_id(found.id)
      .voice_id(replacement.as_deref())
      .speech_model(speech_model.as_deref())
      .is_default(None)
      .set_speech_model(true)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(credential(
      found.id,
      provider,
      secret.as_ref(),
      saved.is_default,
      saved.voice_id,
      saved.speech_model,
    ))
  }

  /// Seal again, under the user's keyring's active data key version, every connection's secret sealed under another. Answers how many
  /// were sealed again.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a secret does not open or seal.
  pub async fn reseal(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut resealed = 0_u64;
    let mut after = None;
    loop {
      let rows = ListSealedVoiceConnections::builder()
        .after(after)
        .page_limit(PAGE)
        .build()
        .query_many(&client)
        .await?;
      let Some(last) = rows.last() else {
        return Ok(resealed);
      };
      after = Some(last.id);
      for row in rows {
        let (user, id) = (row.user_id.to_string(), row.id.to_string());
        let Some(sealed) = self
          .cipher
          .reseal::<SealedSecret>(&location(&user, &id), row.secret.clone())
          .await?
        else {
          continue;
        };
        let replaced = ResealVoiceConnection::builder()
          .sealed(&sealed)
          .id(row.id)
          .previous(&row.secret)
          .build()
          .query_opt(&client)
          .await?;
        if replaced.is_some() {
          resealed = resealed.saturating_add(1);
        }
      }
    }
  }
}

/// A failure while voice used a model connection, kept safe to show (rakazo `withVoiceConnection`): an outage stays one, a rejected
/// connection says to paste a key, anything else to try again.
fn through_link(provider: Provider, linked: bool, error: Error) -> Error {
  match error {
    error @ Error::VoiceUnavailable(_) => error,
    error if !linked => error,
    Error::VoiceAccount { rejected_key: true, .. } => Error::VoiceAccount {
      message: format!(
        "{} didn't accept the Models connection for voice. Disconnect and paste an API key.",
        provider.name()
      ),
      rejected_key: true,
    },
    error @ Error::VoiceAccount { .. } => error,
    _ => Error::VoiceAccount {
      message: format!("Couldn't use the {} connection from Models. Try again.", provider.name()),
      rejected_key: false,
    },
  }
}

impl<R: Runtime<Host = PostgresHost>> Engine<R> {
  /// The providers voice connects to as the caller sees them: one that can use a model connection lists the caller's connections to
  /// it, or offers its Models sign-in when there are none (rakazo `accountVoiceCatalog`).
  ///
  /// # Errors
  /// Returns a cipher error when a model connection's secret does not open, or a database error.
  pub async fn voice_catalog(&self, caller: &Identity) -> Result<Vec<VoiceCatalogEntry>> {
    let connections = self.credentials.connections(caller).await?;
    let models = self.model_catalog().providers;
    Ok(
      Provider::ALL
        .into_iter()
        .filter(|provider| provider.available())
        .map(|provider| {
          let mut entry = provider.catalog();
          entry.model_connection = None;
          if !provider.model_connection() {
            return entry;
          }
          let name = models
            .iter()
            .find(|model| model.id == provider.id())
            .map_or(provider.name(), |model| model.name.as_str());
          let rows: Vec<VoiceModelConnection> = connections
            .iter()
            .rev()
            .filter(|connection| connection.provider == provider.id())
            .map(|connection| VoiceModelConnection {
              id: connection.id.clone(),
              label: if connection.label.is_empty() {
                name.to_owned()
              } else {
                connection.label.clone()
              },
            })
            .collect();
          if rows.is_empty() {
            entry.model_sign_in = models
              .iter()
              .find(|model| model.id == provider.id() && model.sign_in.is_some())
              .and_then(|model| model.oauth_label.clone());
          } else {
            entry.model_connection = Some(true);
            entry.model_connections = Some(rows);
          }
          entry
        })
        .collect(),
    )
  }

  /// What reaches `provider` for `secret`, and whether it is a model connection's key (rakazo `resolveVoiceKey`).
  async fn access(&self, caller: &Identity, provider: Provider, secret: Secret) -> Result<(Access, bool)> {
    let credential_id = match secret {
      Secret::Key { key } => return Ok((Access::Key(key), false)),
      Secret::Keyless => return Ok((Access::Keyless, false)),
      Secret::Server(server) => return Ok((Access::Server(server), false)),
      Secret::ModelConnection { credential_id } if provider.model_connection() => credential_id,
      Secret::ModelConnection { .. } => return Ok((Access::Key(String::new()), false)),
    };
    let missing = || Error::VoiceAccount {
      message: format!("Connect {} in Models settings.", provider.name()),
      rejected_key: false,
    };
    let id = match credential_id {
      Some(id) => id,
      None => self
        .credentials
        .connections(caller)
        .await?
        .into_iter()
        .rev()
        .find(|connection| connection.provider == provider.id())
        .map(|connection| connection.id)
        .ok_or_else(missing)?,
    };
    let access = match self.credentials.access(caller, &id).await {
      Ok(access) if access.provider == provider.id() => access,
      Ok(_) | Err(Error::NotFound | Error::NoKey | Error::UnknownId(_)) => return Err(missing()),
      Err(error) => return Err(error),
    };
    Ok((Access::Key(access.api_key.expose_secret().to_owned()), true))
  }

  /// Connects the caller's `provider`, or replaces its connection, and makes it the copy's voice (rakazo `persistVoiceCredential`): the
  /// key is checked with the provider first, and a voice is picked from its list when none is kept.
  ///
  /// # Errors
  /// Returns an unknown-provider or setup error for a form the provider does not take, the provider's refusal of the key, not found when
  /// the caller is not in the space, or a database or cipher error.
  pub async fn connect_voice(
    &self,
    caller: &Identity,
    copy: VoiceCopy<'_>,
    provider: &str,
    request: ConnectVoice,
  ) -> Result<VoiceCredential> {
    let provider = Provider::of(provider)?;
    let previous = if provider == Provider::SelfHosted {
      match self.voice.load(caller, VoiceCopy::Account, Some(provider.id())).await {
        Ok(Some(Loaded {
          secret: Secret::Server(server),
          ..
        })) => Some(server),
        _ => None,
      }
    } else {
      None
    };
    let secret = if provider.keyless() {
      Secret::Keyless
    } else if provider == Provider::SelfHosted {
      Secret::Server(server_secret(
        &ServerForm {
          base_url: request.base_url.as_deref().unwrap_or_default(),
          stt_base_url: request.stt_base_url.as_deref(),
          api_key: &request.api_key,
          stt_api_key: request.stt_api_key.as_deref(),
          tts_model: request.tts_model.as_deref(),
          stt_model: request.stt_model.as_deref(),
          transcription_vocabulary: request.transcription_vocabulary.as_deref(),
        },
        previous.as_ref(),
      )?)
    } else {
      let key = request.api_key.trim();
      if key.is_empty() && provider.model_connection() {
        Secret::ModelConnection {
          credential_id: request.model_credential_id.clone(),
        }
      } else if key.chars().count() < VOICE_KEY_MIN {
        return Err(Error::VoiceSetup {
          message: "Enter an API key.".to_owned(),
        });
      } else {
        Secret::Key { key: key.to_owned() }
      }
    };
    let changed = match &secret {
      Secret::Server(next) => choices_changed(previous.as_ref(), next),
      _ => false,
    };
    let speech_model = match (&request.speech_model, provider.speech_model()) {
      (Some(model), true) => Some(speech_model_value(model)?),
      _ => None,
    };
    let linked_secret = matches!(secret, Secret::ModelConnection { .. });
    let (access, linked) = self.access(caller, provider, secret.clone()).await.map_err(|error| match error {
      error @ (Error::VoiceAccount { .. } | Error::Pool(_) | Error::Postgres(_) | Error::Cipher(_)) => error,
      _ => Error::VoiceAccount {
        message: format!("Couldn't use the {} connection from Models. Try again.", provider.name()),
        rejected_key: false,
      },
    })?;
    provider.verify(&self.voice.http, &access).await.map_err(|error| match error {
      Error::VoiceAccount { rejected_key: true, .. } if linked_secret => Error::VoiceRefused {
        message: format!(
          "{} didn't accept the Models connection for voice. Paste an API key.",
          provider.name()
        ),
      },
      error => error,
    })?;
    let mut voice_id = if changed {
      String::new()
    } else {
      request.voice_id.as_deref().map(str::trim).unwrap_or_default().to_owned()
    };
    let mut valid = Vec::new();
    if voice_id.is_empty() {
      let voices = provider
        .voices(&self.voice.http, &access, speech_model.clone().flatten().as_deref())
        .await
        .map_err(|error| through_link(provider, linked, error))?;
      voice_id = voices.first().map(|voice| voice.id.clone()).unwrap_or_default();
      valid = voices.into_iter().map(|voice| voice.id).collect();
    }
    self
      .voice
      .save(caller, copy, provider, secret, voice_id, speech_model, changed.then_some(valid))
      .await
  }

  /// The voices of the caller's connection to `provider`, of the speech model the copy chose; none when it is not connected (rakazo
  /// `voice.voices`).
  ///
  /// # Errors
  /// Returns an unknown-provider error, not found when the caller is not in the space, the provider's failure, or a database or cipher
  /// error.
  pub async fn voice_voices(&self, caller: &Identity, copy: VoiceCopy<'_>, provider: &str) -> Result<Vec<VoiceInfo>> {
    let Some(loaded) = self.voice.load(caller, copy, Some(provider)).await? else {
      return Ok(Vec::new());
    };
    let (access, linked) = self.access(caller, loaded.provider, loaded.secret).await?;
    loaded
      .provider
      .voices(&self.voice.http, &access, loaded.speech_model.as_deref())
      .await
      .map_err(|error| through_link(loaded.provider, linked, error))
  }

  /// The speech models the caller's connection to `provider` lists; none when it is not connected or lists none (rakazo
  /// `voice.models`).
  ///
  /// # Errors
  /// Returns an unknown-provider error, not found when the caller is not in the space, the provider's failure, or a database or cipher
  /// error.
  pub async fn voice_models(&self, caller: &Identity, copy: VoiceCopy<'_>, provider: &str) -> Result<Vec<VoiceModelInfo>> {
    let Some(loaded) = self.voice.load(caller, copy, Some(provider)).await? else {
      return Ok(Vec::new());
    };
    let (access, linked) = self.access(caller, loaded.provider, loaded.secret).await?;
    loaded
      .provider
      .models(&self.voice.http, &access)
      .await
      .map_err(|error| through_link(loaded.provider, linked, error))
  }

  /// Saves the copy's speech model for the caller's connection to `provider` (rakazo `updateVoiceSpeechModel`); the new model's voices
  /// only pick a replacement voice, so a listing that fails does not block the save.
  ///
  /// # Errors
  /// Returns an unknown-provider or no-speech-model error, a setup error for a malformed id, a not-connected error, not found when the
  /// caller is not in the space, or a database or cipher error.
  pub async fn set_speech_model(
    &self,
    caller: &Identity,
    copy: VoiceCopy<'_>,
    provider: &str,
    request: &SetSpeechModel,
  ) -> Result<VoiceCredential> {
    let provider = Provider::of(provider)?;
    if !provider.speech_model() {
      return Err(Error::NoSpeechModel);
    }
    let speech_model = speech_model_value(&request.speech_model)?;
    let model_voices = if provider.speech_models() {
      match self.voice.load(caller, copy, Some(provider.id())).await {
        Ok(Some(loaded)) => match self.access(caller, provider, loaded.secret).await {
          Ok((access, _)) => provider.voices(&self.voice.http, &access, speech_model.as_deref()).await.ok(),
          Err(_) => None,
        },
        _ => None,
      }
    } else {
      None
    };
    self
      .voice
      .save_speech_model(caller, copy, provider, speech_model, model_voices)
      .await
  }

  /// Speaks `text` with the voice the copy speaks with (rakazo `synthesizeVoice`).
  ///
  /// # Errors
  /// Returns a setup error for nothing to speak, a not-configured error when no provider or voice is chosen, the provider's failure, not
  /// found when the caller is not in the space, or a database or cipher error.
  pub async fn speak(&self, caller: &Identity, copy: VoiceCopy<'_>, text: &str) -> Result<Clip> {
    let text = text.trim();
    if text.is_empty() {
      return Err(Error::VoiceSetup {
        message: "Nothing to speak.".to_owned(),
      });
    }
    let loaded = self
      .voice
      .load(caller, copy, None)
      .await?
      .ok_or(Error::VoiceNotConfigured { voice: false })?;
    if loaded.voice_id.is_empty() {
      return Err(Error::VoiceNotConfigured { voice: true });
    }
    let (access, linked) = self.access(caller, loaded.provider, loaded.secret).await?;
    loaded
      .provider
      .speak(&self.voice.http, &access, text, &loaded.voice_id, loaded.speech_model.as_deref())
      .await
      .map_err(|error| through_link(loaded.provider, linked, error))
  }
}
