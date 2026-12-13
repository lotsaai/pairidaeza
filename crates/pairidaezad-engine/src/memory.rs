//! Memory: each space's shared memory documents, which every bot in the space reads and keeps up to date, sealed under the space's
//! keyring; and each person's memory provider connection, in their account, which every space they belong to uses unless it has its
//! own for them, or in a space's own copy, its secrets sealed under the user's keyring in the account's and the space's in a space's.

use std::collections::{BTreeMap, BTreeSet};

use deadpool_postgres::{GenericClient, Pool};
use jiff::Timestamp;
use pairidaeza_cipher::{ContentCipher, EntityKind, FieldName, FieldSpec, JsonEncoded, Keyring, Location};
use pairidaezad_storage::{
  DeleteMemoryDocument, DeleteMemoryProvider, GetMemoryBotSpace, GetMemoryDocumentAt, GetMemoryMember, GetMemoryProvider,
  GetMemoryProviderRow, GetMemoryUser, InsertMemoryDocument, InsertMemoryDownloadToken, ListMemoryDocuments, ListSealedMemoryDocuments,
  ListSealedMemoryProviders, LockMemoryDocument, ResealMemoryDocument, ResealMemoryProvider, SetMemoryProviderScope,
  TakeMemoryDownloadToken, UpdateMemoryDocument, UpsertMemoryProvider,
};
use protocol::{
  ConnectMemoryProvider, ExportToken, MEMORY_SETTING_MAX, MemoryConfig, MemoryDocument, MemoryFieldKind, MemoryProvider, MemoryScope,
  MemorySettingsField, SaveMemoryDocument, UpdateMemoryProvider, memory_document_deletable,
};
use serde_json::{from_value, to_value};
use uuid::Uuid;

use crate::{
  Error, Identity, Result,
  accounts::{EXPORT_TOKEN_LIFETIME, digest, parsed, random_secret, spelled},
  ids::Named,
};

/// A document's sealed content, as the authenticated data names it.
static CONTENT: FieldSpec = FieldSpec::new(EntityKind::from_static("memory_document"), FieldName::from_static("content"));

/// A connection's sealed secrets, as the authenticated data names them.
static CREDENTIALS: FieldSpec = FieldSpec::new(EntityKind::from_static("memory_provider"), FieldName::from_static("credentials"));

/// A document's content as its sealed plaintext.
type SealedContent = JsonEncoded<String>;

/// A connection's secrets as their sealed plaintext.
type SealedCredentials = JsonEncoded<BTreeMap<String, String>>;

/// How many values one page of resealing reads.
const PAGE: i64 = 500;

/// Which copy of the caller's memory provider a call reads or writes.
#[derive(Clone, Copy, Debug)]
pub enum MemoryCopy<'a> {
  /// The account's, which every space the caller belongs to uses unless it has its own.
  Account,
  /// The space's own, for the caller, who must belong to it.
  Space(&'a str),
}

/// The person a connection belongs to, and the space of a space's own.
#[derive(Clone, Copy, Debug)]
struct Owner {
  user_id: Uuid,
  space_id: Option<Uuid>,
}

/// What a sealed value is bound to, each as its text: the row `id`, owned by `owner`, under `keyring`.
struct Row {
  keyring: String,
  space: bool,
  owner: String,
  id: String,
}

impl Row {
  /// A shared document `id` of `space`, which the space owns.
  fn document(space: Uuid, id: Uuid) -> Self {
    let space = space.to_string();
    Self {
      keyring: space.clone(),
      space: true,
      owner: space,
      id: id.to_string(),
    }
  }

  /// The connection `id` of `owner`.
  fn connection(owner: Owner, id: Uuid) -> Self {
    Self {
      keyring: owner.space_id.unwrap_or(owner.user_id).to_string(),
      space: owner.space_id.is_some(),
      owner: owner.user_id.to_string(),
      id: id.to_string(),
    }
  }

  /// Where the value is stored.
  fn location<'a>(&'a self, field: &'a FieldSpec) -> Location<'a> {
    Location {
      keyring: if self.space {
        Keyring::Space(&self.keyring)
      } else {
        Keyring::User(&self.keyring)
      },
      field,
      row_id: &self.id,
      owner: &self.owner,
    }
  }
}

/// The memory providers a connection can be made to, with the settings form each one asks for.
///
/// # Panics
/// Never: the list is checked by its test.
#[must_use]
pub fn memory_providers() -> Vec<MemoryProvider> {
  #[expect(clippy::expect_used, reason = "the compiled-in provider list is checked by its test")]
  serde_json::from_str(include_str!("memory_providers.json")).expect("the memory provider list parses")
}

/// A field's value as the form reads it: a select's or toggle's only when it is one of its choices, else its default; a list's items
/// trimmed; anything else trimmed (rakazo `fieldValue`).
fn field_value(field: &MemorySettingsField, values: &BTreeMap<String, String>) -> String {
  let raw = values.get(&field.key).map_or("", String::as_str);
  match field.kind {
    MemoryFieldKind::Select => {
      if field.options.iter().flatten().any(|option| option.value == raw) {
        raw.to_owned()
      } else {
        field.default.clone().unwrap_or_default()
      }
    }
    MemoryFieldKind::Toggle => {
      if raw == "true" || raw == "false" {
        raw.to_owned()
      } else {
        field.default.clone().unwrap_or_else(|| "false".to_owned())
      }
    }
    MemoryFieldKind::List => list_items(raw).collect::<Vec<_>>().join(","),
    _ => raw.trim().to_owned(),
  }
}

/// The non-empty, trimmed items of a comma-separated list.
fn list_items(value: &str) -> impl Iterator<Item = &str> {
  value.split(',').map(str::trim).filter(|item| !item.is_empty())
}

/// Whether the form shows `field` for `values` (rakazo `shown`).
fn shown(field: &MemorySettingsField, fields: &[MemorySettingsField], values: &BTreeMap<String, String>) -> bool {
  let Some(when) = &field.visible_when else {
    return true;
  };
  let value = match fields.iter().find(|candidate| candidate.key == when.key) {
    Some(controller) => field_value(controller, values),
    None => values.get(&when.key).map_or("", |value| value.trim()).to_owned(),
  };
  when.equals.as_ref().map_or(!value.is_empty(), |equals| value == *equals)
}

/// What a field that decides where the secrets go names, as the server compares it (rakazo `scopeValue`).
fn scope_value(field: &MemorySettingsField, fields: &[MemorySettingsField], values: &BTreeMap<String, String>) -> String {
  if !shown(field, fields, values) {
    return String::new();
  }
  let value = field_value(field, values);
  match field.kind {
    MemoryFieldKind::Url => value.trim_end_matches('/').to_owned(),
    MemoryFieldKind::List => list_items(&value)
      .collect::<BTreeSet<_>>()
      .into_iter()
      .collect::<Vec<_>>()
      .join(","),
    _ => value,
  }
}

/// Whether secrets saved with `saved` still reach what `values` names (rakazo `keepsSavedSecrets`).
fn keeps_secrets(fields: &[MemorySettingsField], values: &BTreeMap<String, String>, saved: &BTreeMap<String, String>) -> bool {
  fields
    .iter()
    .filter(|field| field.scopes_secrets == Some(true))
    .all(|field| scope_value(field, fields, values) == scope_value(field, fields, saved))
}

/// The provider `id` describes.
fn provider(id: &str) -> Result<MemoryProvider> {
  memory_providers()
    .into_iter()
    .find(|provider| provider.id == id)
    .ok_or(Error::InvalidMemorySettings)
}

/// The settings and secrets of a connection to `provider`, each field the form shows with its value as the form sends it: refused when a
/// key is no field of the provider's, a secret is given as a setting or a setting as a secret, a choice is none of the field's, or a
/// shown field is missing or the wrong length (rakazo `fieldProblem`). `keeps` lets a secret left empty keep the stored one.
fn checked(
  provider: &MemoryProvider,
  settings: &BTreeMap<String, String>,
  credentials: &BTreeMap<String, String>,
  stored: Option<&BTreeMap<String, String>>,
) -> Result<(BTreeMap<String, String>, BTreeMap<String, String>)> {
  let fields = &provider.fields;
  for (key, value) in settings.iter().chain(credentials) {
    let secret = credentials.contains_key(key);
    let known = fields
      .iter()
      .any(|field| field.key == *key && (field.kind == MemoryFieldKind::Secret) == secret);
    if !known || (secret && settings.contains_key(key)) || value.chars().count() > MEMORY_SETTING_MAX as usize {
      return Err(Error::InvalidMemorySettings);
    }
  }
  let keeps = stored.is_some();
  let mut values = settings.clone();
  for (key, value) in credentials {
    values.insert(key.clone(), value.clone());
  }
  let mut kept_settings = BTreeMap::new();
  let mut kept_credentials = BTreeMap::new();
  for field in fields.iter().filter(|field| shown(field, fields, &values)) {
    let raw = values.get(&field.key).map_or("", String::as_str);
    let choices = match field.kind {
      MemoryFieldKind::Toggle => Some(vec!["true", "false"]),
      MemoryFieldKind::Select => Some(field.options.iter().flatten().map(|option| option.value.as_str()).collect()),
      _ => None,
    };
    if let Some(choices) = choices
      && !raw.is_empty()
      && !choices.contains(&raw)
    {
      return Err(Error::InvalidMemorySettings);
    }
    let mut value = field_value(field, &values);
    if value.is_empty() && field.kind == MemoryFieldKind::Secret && keeps {
      value = stored.and_then(|stored| stored.get(&field.key)).cloned().unwrap_or_default();
    }
    if value.is_empty() {
      if field.required {
        return Err(Error::InvalidMemorySettings);
      }
      continue;
    }
    let length = value.chars().count();
    if field.min_length.is_some_and(|min| length < min as usize) || field.max_length.is_some_and(|max| length > max as usize) {
      return Err(Error::InvalidMemorySettings);
    }
    if field.kind == MemoryFieldKind::Secret {
      kept_credentials.insert(field.key.clone(), value);
    } else {
      kept_settings.insert(field.key.clone(), value);
    }
  }
  Ok((kept_settings, kept_credentials))
}

/// One line naming a connection: where it goes and, for Serenity, whether bots may write (rakazo `connectionLabel` of each provider).
fn connection_label(provider: &str, settings: &BTreeMap<String, String>) -> String {
  let setting = |key: &str| settings.get(key).map(String::as_str);
  let self_hosted = || format!("Self-hosted ({})", setting("baseUrl").unwrap_or_default());
  match provider {
    "supermemory" if setting("mode") == Some("cloud") => "Supermemory Cloud".to_owned(),
    "supermemory" => self_hosted(),
    "serenity" => {
      let brain = setting("brainLabel")
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .or_else(|| setting("endpoint"))
        .unwrap_or("Serenity");
      let access = if setting("allowWrites") == Some("true") {
        "read/write"
      } else {
        "recall only"
      };
      format!("{brain}, {access}")
    }
    "honcho" if setting("mode") == Some("local") => match setting("workspaceId").filter(|id| !id.is_empty()) {
      Some(workspace) => format!("{}, {workspace}", self_hosted()),
      None => self_hosted(),
    },
    "honcho" => match setting("workspaceId").filter(|id| !id.is_empty()) {
      Some(workspace) => format!("Honcho Cloud ({workspace})"),
      None => "Honcho Cloud".to_owned(),
    },
    "hindsight" if setting("mode") == Some("local") => self_hosted(),
    "hindsight" => "Hindsight Cloud".to_owned(),
    _ => "Mnemoverse".to_owned(),
  }
}

/// A stored connection as its owner sees it.
fn config(provider: String, settings: BTreeMap<String, String>, scope: MemoryScope, updated_at: Timestamp) -> MemoryConfig {
  MemoryConfig {
    connection_label: connection_label(&provider, &settings),
    provider,
    settings,
    default_memory_scope: scope,
    updated_at: updated_at.to_string(),
  }
}

/// Each space's shared memory documents and each person's memory provider connection.
#[derive(Clone, Debug)]
pub struct Memory {
  pool: Pool,
  cipher: ContentCipher,
}

impl Memory {
  /// Memory in the database behind `pool`, sealed with `cipher`, without accessing either.
  pub(crate) fn new(pool: Pool, cipher: ContentCipher) -> Self {
    Self { pool, cipher }
  }

  /// The caller's user id and the space's identifier and organization, when the caller belongs to the space.
  async fn member(client: &impl GenericClient, caller: &Identity, space: &str) -> Result<(Uuid, Uuid, Uuid)> {
    let space_id: Uuid = space.named()?;
    let row = GetMemoryMember::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(space_id)
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok((row.user_id, space_id, row.organization_id))
  }

  /// A document as its readers see it.
  async fn document(
    &self,
    space: Uuid,
    id: Uuid,
    path: String,
    content: Vec<u8>,
    revision: i64,
    updated_at: Timestamp,
  ) -> Result<MemoryDocument> {
    let row = Row::document(space, id);
    let opened: SealedContent = self.cipher.open(&row.location(&CONTENT), content).await?;
    Ok(MemoryDocument {
      id: id.to_string(),
      path,
      content: opened.0,
      revision,
      updated_at: updated_at.to_string(),
    })
  }

  /// The space's shared memory documents, by path (rakazo `memory.list` with scope "user").
  ///
  /// # Errors
  /// Returns not found when the caller is not in the space, or a database or cipher error.
  pub async fn documents(&self, caller: &Identity, space: &str) -> Result<Vec<MemoryDocument>> {
    let client = self.pool.get().await?;
    let (_, space_id, _) = Self::member(&client, caller, space).await?;
    let rows = ListMemoryDocuments::builder()
      .space_id(space_id)
      .build()
      .query_many(&client)
      .await?;
    let mut documents = Vec::with_capacity(rows.len());
    for row in rows {
      documents.push(
        self
          .document(space_id, row.id, row.path, row.content, row.revision, row.updated_at)
          .await?,
      );
    }
    Ok(documents)
  }

  /// Saves the text of one of the space's shared memory documents, unless it was saved since the revision the caller edited (rakazo
  /// `memory.update`).
  ///
  /// # Errors
  /// Returns not found when the caller is not in the space or the space has no such document, a conflict when it was saved since the
  /// revision given, or a database or cipher error.
  pub async fn save_document(&self, caller: &Identity, space: &str, id: &str, request: SaveMemoryDocument) -> Result<MemoryDocument> {
    let id: Uuid = id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let (_, space_id, _) = Self::member(&transaction, caller, space).await?;
    let stored = LockMemoryDocument::builder()
      .space_id(space_id)
      .id(id)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    if request.expected_revision.is_some_and(|expected| expected != stored.revision) {
      return Err(Error::MemoryConflict);
    }
    let sealed = self
      .cipher
      .seal(
        &Row::document(space_id, id).location(&CONTENT),
        &SealedContent::new(request.content.clone()),
      )
      .await?;
    let saved = UpdateMemoryDocument::builder()
      .content(&sealed)
      .id(id)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(MemoryDocument {
      id: id.to_string(),
      path: stored.path,
      content: request.content,
      revision: saved.revision,
      updated_at: saved.updated_at.to_string(),
    })
  }

  /// Removes one of the space's shared memory documents; the index stays (rakazo `memory.remove`).
  ///
  /// # Errors
  /// Returns not found when the caller is not in the space or the space has no such document, a refusal for the index, or a database
  /// error.
  pub async fn remove_document(&self, caller: &Identity, space: &str, id: &str) -> Result<()> {
    let id: Uuid = id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let (_, space_id, _) = Self::member(&transaction, caller, space).await?;
    let stored = LockMemoryDocument::builder()
      .space_id(space_id)
      .id(id)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    if !memory_document_deletable(&stored.path) {
      return Err(Error::MemoryIndex);
    }
    DeleteMemoryDocument::builder().id(id).build().query_many(&transaction).await?;
    transaction.commit().await?;
    Ok(())
  }

  /// Writes `content` at `path` in the shared memory of the space of the bot `bot`, as the bot's memory tool does: a new document, or
  /// the next revision of the one there.
  ///
  /// # Errors
  /// Returns not found when there is no such bot, or a database or cipher error.
  pub async fn remember(&self, bot: &str, path: &str, content: &str) -> Result<()> {
    let bot: Uuid = bot.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let space = GetMemoryBotSpace::builder()
      .id(bot)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    let (space_id, organization_id) = (space.space_id, space.organization_id);
    let existing = GetMemoryDocumentAt::builder()
      .space_id(space_id)
      .path(path)
      .build()
      .query_opt(&transaction)
      .await?;
    let id = existing.as_ref().map_or_else(Uuid::now_v7, |row| row.id);
    let sealed = self
      .cipher
      .seal(
        &Row::document(space_id, id).location(&CONTENT),
        &SealedContent::new(content.to_owned()),
      )
      .await?;
    match existing {
      Some(_) => {
        UpdateMemoryDocument::builder()
          .content(&sealed)
          .id(id)
          .build()
          .query_one(&transaction)
          .await?;
      }
      None => {
        InsertMemoryDocument::builder()
          .id(id)
          .organization_id(organization_id)
          .space_id(space_id)
          .path(path)
          .content(&sealed)
          .build()
          .query_one(&transaction)
          .await?;
      }
    }
    transaction.commit().await?;
    Ok(())
  }

  /// A token that downloads one of the space's shared memory documents once, within a few minutes; only its hash is kept.
  ///
  /// # Errors
  /// Returns not found when the caller is not in the space or the space has no such document, or a randomness, time or database error.
  pub async fn download_token(&self, caller: &Identity, space: &str, id: &str) -> Result<ExportToken> {
    let id: Uuid = id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let (user_id, space_id, _) = Self::member(&transaction, caller, space).await?;
    LockMemoryDocument::builder()
      .space_id(space_id)
      .id(id)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    let token = random_secret()?;
    let expires_at = Timestamp::now().checked_add(EXPORT_TOKEN_LIFETIME)?;
    InsertMemoryDownloadToken::builder()
      .token_hash(&digest(&token))
      .user_id(user_id)
      .document_id(id)
      .expires_at(&expires_at)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(ExportToken { token })
  }

  /// Uses a download token: answers the document's file name, the last part of its path, and its text, while the person it was made for
  /// still belongs to its space.
  ///
  /// # Errors
  /// Returns not found for a token that expired, was used or was never made, or whose person left the space, or a database or cipher
  /// error.
  pub async fn download(&self, token: &str) -> Result<(String, String)> {
    let client = self.pool.get().await?;
    let row = TakeMemoryDownloadToken::builder()
      .token_hash(&digest(token))
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    let opened: SealedContent = self
      .cipher
      .open(&Row::document(row.space_id, row.id).location(&CONTENT), row.content)
      .await?;
    let name = row.path.rsplit('/').next().unwrap_or(&row.path).to_owned();
    Ok((name, opened.0))
  }

  /// The connection `copy` names: the caller's account's, or their own in a space they belong to.
  async fn owner(client: &impl GenericClient, caller: &Identity, copy: MemoryCopy<'_>) -> Result<Owner> {
    match copy {
      MemoryCopy::Account => {
        let row = GetMemoryUser::builder()
          .issuer(&caller.issuer)
          .subject(&caller.subject)
          .build()
          .query_opt(client)
          .await?
          .ok_or(Error::NotFound)?;
        Ok(Owner {
          user_id: row.id,
          space_id: None,
        })
      }
      MemoryCopy::Space(space) => {
        let (user_id, space_id, _) = Self::member(client, caller, space).await?;
        Ok(Owner {
          user_id,
          space_id: Some(space_id),
        })
      }
    }
  }

  /// The stored connection of `owner`, held until the transaction ends.
  async fn stored(client: &impl GenericClient, owner: Owner) -> Result<Option<GetMemoryProviderRow>> {
    Ok(
      GetMemoryProvider::builder()
        .user_id(owner.user_id)
        .space_id(owner.space_id)
        .build()
        .query_opt(client)
        .await?,
    )
  }

  /// The memory provider connection of the copy `copy` names, none when nothing is connected (rakazo `readMemoryProviderConfig`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database or stored-data error.
  pub async fn provider(&self, caller: &Identity, copy: MemoryCopy<'_>) -> Result<Option<MemoryConfig>> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, copy).await?;
    let Some(row) = Self::stored(&client, owner).await? else {
      return Ok(None);
    };
    Ok(Some(config(
      row.provider,
      from_value(row.settings)?,
      parsed(row.default_scope)?,
      row.updated_at,
    )))
  }

  /// Saves a connection to `provider` in `owner`'s copy, its secrets sealed, replacing the one there.
  async fn save(
    &self,
    client: &impl GenericClient,
    owner: Owner,
    provider: String,
    settings: BTreeMap<String, String>,
    credentials: BTreeMap<String, String>,
    scope: MemoryScope,
  ) -> Result<MemoryConfig> {
    let id = Uuid::now_v7();
    let sealed = self
      .cipher
      .seal(
        &Row::connection(owner, id).location(&CREDENTIALS),
        &SealedCredentials::new(credentials),
      )
      .await?;
    let saved = UpsertMemoryProvider::builder()
      .id(id)
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .provider(&provider)
      .settings(&to_value(&settings)?)
      .credentials(&sealed)
      .default_scope(&spelled(scope)?)
      .build()
      .query_one(client)
      .await?;
    Ok(config(provider, settings, scope, saved.updated_at))
  }

  /// Connects `request`'s provider in the copy `copy` names, replacing the connection it had (rakazo `persistMemoryProviderConfig`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, a refusal for settings the provider does not take, or
  /// a database or cipher error.
  pub async fn connect(&self, caller: &Identity, copy: MemoryCopy<'_>, request: ConnectMemoryProvider) -> Result<MemoryConfig> {
    let described = provider(&request.provider)?;
    let (settings, credentials) = checked(&described, &request.settings, &request.credentials, None)?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, copy).await?;
    let saved = self
      .save(
        &transaction,
        owner,
        request.provider,
        settings,
        credentials,
        request.default_memory_scope,
      )
      .await?;
    transaction.commit().await?;
    Ok(saved)
  }

  /// Changes the connected provider's settings; secrets left out or empty keep the stored ones while the settings that decide where
  /// they go are unchanged (rakazo `updateMemoryProviderConfig`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, is not in the space or has nothing connected, a refusal for settings the
  /// provider does not take, or a database, cipher or stored-data error.
  pub async fn update(&self, caller: &Identity, copy: MemoryCopy<'_>, request: UpdateMemoryProvider) -> Result<MemoryConfig> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, copy).await?;
    let stored = Self::stored(&transaction, owner).await?.ok_or(Error::NotFound)?;
    let described = provider(&stored.provider)?;
    let saved_settings: BTreeMap<String, String> = from_value(stored.settings)?;
    let opened: SealedCredentials = self
      .cipher
      .open(&Row::connection(owner, stored.id).location(&CREDENTIALS), stored.credentials)
      .await?;
    let keeps = keeps_secrets(&described.fields, &request.settings, &saved_settings);
    let (settings, credentials) = checked(&described, &request.settings, &request.credentials, keeps.then_some(&opened.0))?;
    let saved = self
      .save(
        &transaction,
        owner,
        stored.provider,
        settings,
        credentials,
        parsed(stored.default_scope)?,
      )
      .await?;
    transaction.commit().await?;
    Ok(saved)
  }

  /// Sets whether new bots keep their own memory or share it, for the connection of the copy `copy` names (rakazo
  /// `updateMemoryProviderDefaultScope`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, is not in the space or has nothing connected, or a database or stored-data
  /// error.
  pub async fn set_scope(&self, caller: &Identity, copy: MemoryCopy<'_>, scope: MemoryScope) -> Result<MemoryConfig> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, copy).await?;
    let stored = Self::stored(&transaction, owner).await?.ok_or(Error::NotFound)?;
    let saved = SetMemoryProviderScope::builder()
      .default_scope(&spelled(scope)?)
      .id(stored.id)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(config(stored.provider, from_value(stored.settings)?, scope, saved.updated_at))
  }

  /// Disconnects the provider of the copy `copy` names, forgetting its secrets; nothing connected is nothing to do (rakazo
  /// `disconnectMemoryProvider`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database error.
  pub async fn disconnect(&self, caller: &Identity, copy: MemoryCopy<'_>) -> Result<()> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, copy).await?;
    DeleteMemoryProvider::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_many(&client)
      .await?;
    Ok(())
  }

  /// Seal again, under its keyring's active data key version, every memory document and provider secret sealed under another. Answers
  /// how many were sealed again.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a value does not open or seal.
  pub async fn reseal(&self) -> Result<u64> {
    let documents = self.reseal_documents().await?;
    let providers = self.reseal_providers().await?;
    Ok(documents.saturating_add(providers))
  }

  /// Seal again every document sealed under another than its keyring's active data key version.
  async fn reseal_documents(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut resealed = 0_u64;
    let mut after = None;
    loop {
      let rows = ListSealedMemoryDocuments::builder()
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
        let location = Row::document(row.space_id, row.id);
        let Some(sealed) = self
          .cipher
          .reseal::<SealedContent>(&location.location(&CONTENT), row.content.clone())
          .await?
        else {
          continue;
        };
        let replaced = ResealMemoryDocument::builder()
          .sealed(&sealed)
          .id(row.id)
          .previous(&row.content)
          .build()
          .query_opt(&client)
          .await?;
        if replaced.is_some() {
          resealed = resealed.saturating_add(1);
        }
      }
    }
  }

  /// Seal again every connection's secrets sealed under another than its keyring's active data key version.
  async fn reseal_providers(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut resealed = 0_u64;
    let mut after = None;
    loop {
      let rows = ListSealedMemoryProviders::builder()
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
        let owner = Owner {
          user_id: row.user_id,
          space_id: row.space_id,
        };
        let location = Row::connection(owner, row.id);
        let Some(sealed) = self
          .cipher
          .reseal::<SealedCredentials>(&location.location(&CREDENTIALS), row.credentials.clone())
          .await?
        else {
          continue;
        };
        let replaced = ResealMemoryProvider::builder()
          .sealed(&sealed)
          .id(row.id)
          .previous(&row.credentials)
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

#[cfg(test)]
mod tests {
  use std::collections::BTreeMap;

  use super::{checked, connection_label, keeps_secrets, memory_providers, provider};

  fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect()
  }

  #[test]
  fn the_provider_list_parses() {
    assert_eq!(memory_providers().len(), 5);
  }

  #[test]
  fn a_connection_keeps_only_the_fields_shown_and_refuses_what_the_provider_does_not_take() {
    let supermemory = provider("supermemory").unwrap();
    let (settings, credentials) = checked(
      &supermemory,
      &values(&[("mode", "cloud"), ("baseUrl", "https://ignored.example")]),
      &values(&[("apiKey", "sm_12345678")]),
      None,
    )
    .unwrap();
    assert_eq!(settings, values(&[("mode", "cloud")]));
    assert_eq!(credentials, values(&[("apiKey", "sm_12345678")]));
    checked(&supermemory, &values(&[("mode", "cloud")]), &values(&[("apiKey", "short")]), None).unwrap_err();
    checked(&supermemory, &values(&[("mode", "cloud")]), &BTreeMap::new(), None).unwrap_err();
    checked(
      &supermemory,
      &values(&[("mode", "elsewhere")]),
      &values(&[("apiKey", "sm_12345678")]),
      None,
    )
    .unwrap_err();
    checked(&supermemory, &values(&[("apiKey", "sm_12345678")]), &BTreeMap::new(), None).unwrap_err();
    checked(
      &supermemory,
      &values(&[("other", "x")]),
      &values(&[("apiKey", "sm_12345678")]),
      None,
    )
    .unwrap_err();
  }

  #[test]
  fn an_empty_secret_keeps_the_stored_one_until_its_destination_changes() {
    let supermemory = provider("supermemory").unwrap();
    let saved = values(&[("mode", "local"), ("baseUrl", "https://memory.example")]);
    let stored = values(&[("apiKey", "sm_12345678")]);
    assert!(keeps_secrets(
      &supermemory.fields,
      &values(&[("mode", "local"), ("baseUrl", "https://memory.example/")]),
      &saved
    ));
    let (_, credentials) = checked(&supermemory, &saved, &BTreeMap::new(), Some(&stored)).unwrap();
    assert_eq!(credentials, stored);
    assert!(!keeps_secrets(
      &supermemory.fields,
      &values(&[("mode", "local"), ("baseUrl", "https://other.example")]),
      &saved
    ));
  }

  #[test]
  fn a_connection_is_named_by_where_it_goes() {
    assert_eq!(connection_label("supermemory", &values(&[("mode", "cloud")])), "Supermemory Cloud");
    assert_eq!(
      connection_label("hindsight", &values(&[("mode", "local"), ("baseUrl", "https://h.example")])),
      "Self-hosted (https://h.example)"
    );
    assert_eq!(
      connection_label("serenity", &values(&[("endpoint", "https://s.example/mcp")])),
      "https://s.example/mcp, recall only"
    );
    assert_eq!(
      connection_label("honcho", &values(&[("mode", "cloud"), ("workspaceId", "team")])),
      "Honcho Cloud (team)"
    );
  }
}
