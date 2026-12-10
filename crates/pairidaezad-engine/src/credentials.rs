//! Credentials: a user's model connections with their API keys, sealed at rest under the user's own keyring and opened only for the
//! user's runs, and the models each user runs for each purpose, across their account or in one space.

use deadpool_postgres::{GenericClient, Pool};
use pairidaeza_cipher::{ContentCipher, EntityKind, FieldName, FieldSpec, Keyring, Location, SecretValue};
use pairidaezad_storage::{
  DeleteModelCredential, DeleteSpaceChoices, DeleteSpaceModelsOverride, DeleteSpaceRoleChoices, DeleteUserRoleChoices, GetModelCredential,
  GetSpaceMember, GetSpaceModelsOverride, GetUserCredential, GetUserId, InsertSpaceModelsOverride, InsertSpaceRoleChoice,
  InsertUserRoleChoice, ListModelConnections, ListProviderConnections, ListSealedModelCredentials, ListSpaceRoleChoices,
  ListUserRoleChoices, ResealModelCredential, UpdateModelConnection, UpsertModelCredential,
};
use protocol::{
  ModelChoice, ModelConnectionSettings, ModelConnectionView, ModelRole, ModelRoleChoices, ModelRoles, ModelSelection, SaveModelCredential,
  ThinkingLevel,
};
use secrecy::SecretString;
use serde_json::Value;
use uuid::Uuid;

use crate::{Error, Identity, Result, ids::Named};

/// The sealed API key of a model credential, as the authenticated data names it.
static API_KEY: FieldSpec = FieldSpec::new(EntityKind::from_static("model_credential"), FieldName::from_static("api_key"));

/// How many credentials one page of resealing reads.
const PAGE: i64 = 500;

/// Where the key of a user's connection is stored, which is what it is sealed to: the connection `id` of the user `user_id`, each as
/// its text.
struct KeyRow {
  user_id: String,
  id: String,
}

impl KeyRow {
  /// The row of the connection `id` of the user `user_id`, sealed under the user's keyring.
  fn new(user_id: Uuid, id: Uuid) -> Self {
    Self {
      user_id: user_id.to_string(),
      id: id.to_string(),
    }
  }

  /// Where the connection's key is stored.
  fn key(&self) -> Location<'_> {
    Location {
      keyring: Keyring::User(&self.user_id),
      field: &API_KEY,
      row_id: &self.id,
      owner: &self.user_id,
    }
  }
}

/// A thinking level as stored.
fn thinking_text(level: Option<ThinkingLevel>) -> Result<Option<String>> {
  level
    .map(|level| match serde_json::to_value(level)? {
      Value::String(text) => Ok(text),
      other => Ok(other.to_string()),
    })
    .transpose()
}

/// A stored thinking level.
fn thinking_level(text: Option<String>) -> Result<Option<ThinkingLevel>> {
  text.map(|text| Ok(serde_json::from_value(Value::String(text))?)).transpose()
}

/// One stored model choice: its role, then the choice.
struct StoredChoice {
  role: String,
  choice: ModelChoice,
}

/// The choices of every role, in position order, from their stored rows.
fn roles_of(rows: Vec<StoredChoice>) -> ModelRoles {
  let mut roles = ModelRoles::default();
  for row in rows {
    let Some(role) = ModelRole::ALL.into_iter().find(|role| role.as_ref() == row.role) else {
      continue;
    };
    let choices = roles.get_mut(role);
    if choices.primary.is_none() {
      choices.primary = Some(row.choice);
    } else {
      choices.backups.push(row.choice);
    }
  }
  roles
}

/// A connection as a run uses it: what it reaches and with which settings, without its key.
#[derive(Clone, Debug)]
pub(crate) struct Connection {
  /// The connection's identifier.
  pub(crate) id: Uuid,
  /// Its provider.
  pub(crate) provider: String,
  /// The address of its API, when it names one.
  pub(crate) base_url: Option<String>,
  /// Its other settings.
  pub(crate) settings: ModelConnectionSettings,
}

/// A model a run may call: the connection that runs it, the model, and how hard it thinks.
#[derive(Clone, Debug)]
pub(crate) struct Resolved {
  /// The connection.
  pub(crate) connection: Connection,
  /// The provider's model identifier.
  pub(crate) model_id: String,
  /// How hard it thinks, from the choice or else the connection's settings for the model.
  pub(crate) thinking: Option<ThinkingLevel>,
}

/// Each user's model connections, their API keys sealed under the user's keyring, and the models each user runs for each purpose.
#[derive(Clone, Debug)]
pub struct Credentials {
  pool: Pool,
  cipher: ContentCipher,
}

impl Credentials {
  /// The credentials stored behind `pool`, sealed with `cipher`, without accessing either.
  pub fn new(pool: Pool, cipher: ContentCipher) -> Self {
    Self { pool, cipher }
  }

  async fn user_id(&self, client: &impl GenericClient, caller: &Identity) -> Result<Uuid> {
    Ok(
      GetUserId::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .build()
        .query_opt(client)
        .await?
        .ok_or(Error::NotFound)?
        .id,
    )
  }

  /// Store the caller's connection `id`: with a key, replacing any stored before; without one, changing the settings of the stored
  /// connection and keeping its key. The engine has checked that a model adapter serves the provider.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, a missing-key error for a new connection without a key, a cipher error
  /// when the key does not seal, or a database or serialization error.
  pub(crate) async fn save(&self, caller: &Identity, id: &str, request: SaveModelCredential) -> Result<()> {
    let id: Uuid = id.named()?;
    let client = self.pool.get().await?;
    let settings = serde_json::to_value(&request.settings)?;
    let Some(api_key) = request.api_key else {
      return UpdateModelConnection::builder()
        .provider(&request.provider)
        .base_url(request.base_url.as_deref())
        .label(&request.label)
        .settings(&settings)
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .id(id)
        .build()
        .query_opt(&client)
        .await?
        .map(|_| ())
        .ok_or(Error::MissingKey);
    };
    let user_id = self.user_id(&client, caller).await?;
    let sealed = self
      .cipher
      .seal(&KeyRow::new(user_id, id).key(), &SecretValue::from(api_key.into_bytes()))
      .await?;
    UpsertModelCredential::builder()
      .id(id)
      .provider(&request.provider)
      .base_url(request.base_url.as_deref())
      .api_key(&sealed)
      .label(&request.label)
      .settings(&settings)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(())
  }

  /// Delete the caller's connection `id` with its key, and the model choices it ran; deleting one that is not stored changes nothing.
  ///
  /// # Errors
  /// Returns a database error.
  pub async fn delete(&self, caller: &Identity, id: &str) -> Result<()> {
    let id: Uuid = id.named()?;
    let client = self.pool.get().await?;
    DeleteModelCredential::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_many(&client)
      .await?;
    Ok(())
  }

  /// The caller's API key for their connection `id`.
  ///
  /// # Errors
  /// Returns not found when no key is stored, a cipher error when the stored key does not open, or a database error.
  pub async fn api_key(&self, caller: &Identity, id: &str) -> Result<SecretValue> {
    let id: Uuid = id.named()?;
    let client = self.pool.get().await?;
    let row = GetModelCredential::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(self.cipher.open(&KeyRow::new(row.user_id, id).key(), row.api_key).await?)
  }

  /// The caller's connections, oldest first, without their keys.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn connections(&self, caller: &Identity) -> Result<Vec<ModelConnectionView>> {
    let client = self.pool.get().await?;
    let rows = ListModelConnections::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&client)
      .await?;
    rows
      .into_iter()
      .map(|row| {
        Ok(ModelConnectionView {
          id: row.id.to_string(),
          provider: row.provider,
          label: row.label,
          has_key: true,
          base_url: row.base_url,
          settings: serde_json::from_value(row.settings)?,
        })
      })
      .collect()
  }

  /// The models the caller runs for each purpose across their account.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database or stored-data error.
  pub async fn roles(&self, caller: &Identity) -> Result<ModelRoles> {
    let client = self.pool.get().await?;
    let user_id = self.user_id(&client, caller).await?;
    self.account_roles(&client, user_id).await
  }

  async fn account_roles(&self, client: &impl GenericClient, user_id: Uuid) -> Result<ModelRoles> {
    let rows = ListUserRoleChoices::builder().user_id(user_id).build().query_many(client).await?;
    let rows = rows
      .into_iter()
      .map(|row| {
        Ok(StoredChoice {
          role: row.role,
          choice: ModelChoice {
            provider: row.provider,
            model_id: row.model_id,
            credential_id: row.credential_id.map(|id| id.to_string()),
            thinking_level: thinking_level(row.thinking_level)?,
          },
        })
      })
      .collect::<Result<_>>()?;
    Ok(roles_of(rows))
  }

  async fn own_space_roles(&self, client: &impl GenericClient, space_id: Uuid, user_id: Uuid) -> Result<ModelRoles> {
    let rows = ListSpaceRoleChoices::builder()
      .space_id(space_id)
      .user_id(user_id)
      .build()
      .query_many(client)
      .await?;
    let rows = rows
      .into_iter()
      .map(|row| {
        Ok(StoredChoice {
          role: row.role,
          choice: ModelChoice {
            provider: row.provider,
            model_id: row.model_id,
            credential_id: row.credential_id.map(|id| id.to_string()),
            thinking_level: thinking_level(row.thinking_level)?,
          },
        })
      })
      .collect::<Result<_>>()?;
    Ok(roles_of(rows))
  }

  async fn overridden(&self, client: &impl GenericClient, space_id: Uuid, user_id: Uuid) -> Result<bool> {
    Ok(
      GetSpaceModelsOverride::builder()
        .space_id(space_id)
        .user_id(user_id)
        .build()
        .query_one(client)
        .await?
        .overridden,
    )
  }

  /// The models a member runs in a space: the space's own when it overrides their account's models, else their account's.
  pub(crate) async fn applied_roles(&self, client: &impl GenericClient, user_id: Uuid, space_id: Uuid) -> Result<ModelRoles> {
    if self.overridden(client, space_id, user_id).await? {
      self.own_space_roles(client, space_id, user_id).await
    } else {
      self.account_roles(client, user_id).await
    }
  }

  /// Checks that every choice names a connection of the user, when it names one.
  async fn check_connections(&self, client: &impl GenericClient, user_id: Uuid, choices: &ModelRoleChoices) -> Result<()> {
    for choice in choices.primary.iter().chain(&choices.backups) {
      if let Some(id) = &choice.credential_id {
        let id: Uuid = id.related()?;
        if self.connection(client, user_id, id).await?.is_none() {
          return Err(Error::InvalidRelationship);
        }
      }
    }
    Ok(())
  }

  /// Replace the models the caller runs for `role` across their account.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, an invalid relationship for a choice naming a connection the caller does
  /// not have, or a database or serialization error.
  pub async fn save_role(&self, caller: &Identity, role: ModelRole, choices: &ModelRoleChoices) -> Result<()> {
    let mut client = self.pool.get().await?;
    let user_id = self.user_id(&client, caller).await?;
    let transaction = client.transaction().await?;
    self.check_connections(&transaction, user_id, choices).await?;
    DeleteUserRoleChoices::builder()
      .user_id(user_id)
      .role(role.as_ref())
      .build()
      .query_many(&transaction)
      .await?;
    for (position, choice) in choices.primary.iter().chain(&choices.backups).enumerate() {
      let thinking = thinking_text(choice.thinking_level)?;
      let credential_id: Option<Uuid> = choice.credential_id.as_deref().map(Named::related).transpose()?;
      InsertUserRoleChoice::builder()
        .user_id(user_id)
        .role(role.as_ref())
        .position(i32::try_from(position)?)
        .provider(&choice.provider)
        .model_id(&choice.model_id)
        .thinking_level(thinking.as_deref())
        .credential_id(credential_id)
        .build()
        .query_one(&transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
  }

  /// Whether a space overrides the caller's account models, and the space's own choices.
  ///
  /// # Errors
  /// Returns not found for a space the caller does not belong to, or a database or stored-data error.
  pub async fn space_roles(&self, caller: &Identity, space_id: &str) -> Result<(bool, ModelRoles)> {
    let space_id: Uuid = space_id.named()?;
    let client = self.pool.get().await?;
    let user_id = self.member(&client, caller, space_id).await?;
    Ok((
      self.overridden(&client, space_id, user_id).await?,
      self.own_space_roles(&client, space_id, user_id).await?,
    ))
  }

  async fn member(&self, client: &impl GenericClient, caller: &Identity, space_id: Uuid) -> Result<Uuid> {
    Ok(
      GetSpaceMember::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .space_id(space_id)
        .build()
        .query_opt(client)
        .await?
        .ok_or(Error::NotFound)?
        .user_id,
    )
  }

  /// Replace the models the caller runs for `role` in one space; the space then overrides their account's models.
  ///
  /// # Errors
  /// Returns not found for a space the caller does not belong to, an invalid relationship for a choice naming a connection the caller
  /// does not have, or a database or serialization error.
  pub async fn save_space_role(&self, caller: &Identity, space_id: &str, role: ModelRole, choices: &ModelRoleChoices) -> Result<()> {
    let space_id: Uuid = space_id.named()?;
    let mut client = self.pool.get().await?;
    let user_id = self.member(&client, caller, space_id).await?;
    let transaction = client.transaction().await?;
    self.check_connections(&transaction, user_id, choices).await?;
    InsertSpaceModelsOverride::builder()
      .space_id(space_id)
      .user_id(user_id)
      .build()
      .query_many(&transaction)
      .await?;
    DeleteSpaceRoleChoices::builder()
      .space_id(space_id)
      .user_id(user_id)
      .role(role.as_ref())
      .build()
      .query_many(&transaction)
      .await?;
    for (position, choice) in choices.primary.iter().chain(&choices.backups).enumerate() {
      let thinking = thinking_text(choice.thinking_level)?;
      let credential_id: Option<Uuid> = choice.credential_id.as_deref().map(Named::related).transpose()?;
      InsertSpaceRoleChoice::builder()
        .space_id(space_id)
        .user_id(user_id)
        .role(role.as_ref())
        .position(i32::try_from(position)?)
        .provider(&choice.provider)
        .model_id(&choice.model_id)
        .thinking_level(thinking.as_deref())
        .credential_id(credential_id)
        .build()
        .query_one(&transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
  }

  /// Make a space use the caller's own choices for it, or follow their account's models again and forget its own.
  ///
  /// # Errors
  /// Returns not found for a space the caller does not belong to, or a database error.
  pub async fn set_space_override(&self, caller: &Identity, space_id: &str, overridden: bool) -> Result<()> {
    let space_id: Uuid = space_id.named()?;
    let mut client = self.pool.get().await?;
    let user_id = self.member(&client, caller, space_id).await?;
    let transaction = client.transaction().await?;
    if overridden {
      InsertSpaceModelsOverride::builder()
        .space_id(space_id)
        .user_id(user_id)
        .build()
        .query_many(&transaction)
        .await?;
    } else {
      DeleteSpaceModelsOverride::builder()
        .space_id(space_id)
        .user_id(user_id)
        .build()
        .query_many(&transaction)
        .await?;
      DeleteSpaceChoices::builder()
        .space_id(space_id)
        .user_id(user_id)
        .build()
        .query_many(&transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
  }

  /// A user's connection `id`, without its key.
  pub(crate) async fn connection(&self, client: &impl GenericClient, user_id: Uuid, id: Uuid) -> Result<Option<Connection>> {
    let row = GetUserCredential::builder()
      .user_id(user_id)
      .id(id)
      .build()
      .query_opt(client)
      .await?;
    row
      .map(|row| {
        Ok(Connection {
          id: row.id,
          provider: row.provider,
          base_url: row.base_url,
          settings: serde_json::from_value(row.settings)?,
        })
      })
      .transpose()
  }

  /// A user's newest connection of `provider` that runs `model_id`.
  pub(crate) async fn connection_for(
    &self,
    client: &impl GenericClient,
    user_id: Uuid,
    provider: &str,
    model_id: &str,
  ) -> Result<Option<Connection>> {
    let rows = ListProviderConnections::builder()
      .user_id(user_id)
      .provider(provider)
      .build()
      .query_many(client)
      .await?;
    for row in rows {
      let settings: ModelConnectionSettings = serde_json::from_value(row.settings)?;
      if settings.runs(model_id) {
        return Ok(Some(Connection {
          id: row.id,
          provider: provider.to_owned(),
          base_url: row.base_url,
          settings,
        }));
      }
    }
    Ok(None)
  }

  /// The model one choice names, when one of the user's connections runs it: the named connection, else their newest of the provider
  /// that runs the model.
  async fn choose(
    &self,
    client: &impl GenericClient,
    user_id: Uuid,
    provider: &str,
    model_id: &str,
    credential_id: Option<&str>,
    thinking: Option<ThinkingLevel>,
  ) -> Result<Option<Resolved>> {
    let connection = match credential_id {
      Some(id) => {
        // A choice that names no connection of the user's runs nothing.
        let Ok(id) = id.named::<Uuid>() else {
          return Ok(None);
        };
        self
          .connection(client, user_id, id)
          .await?
          .filter(|connection| connection.provider == provider)
      }
      None => self.connection_for(client, user_id, provider, model_id).await?,
    };
    Ok(connection.map(|connection| Resolved {
      thinking: thinking.or_else(|| connection.settings.for_model(model_id).thinking_level),
      model_id: model_id.to_owned(),
      connection,
    }))
  }

  /// The models a user's run of a bot calls in a space, first to last: the bot's own model when one of their connections runs it,
  /// else the primary of their chat role in the space, then the role's backups. Empty when no model is set up for them.
  pub(crate) async fn resolve(
    &self,
    client: &impl GenericClient,
    user_id: Uuid,
    space_id: Uuid,
    bot: Option<&ModelSelection>,
  ) -> Result<Vec<Resolved>> {
    let mut models = Vec::new();
    if let Some(bot) = bot
      && let Some(own) = self
        .choose(client, user_id, &bot.provider, &bot.id, bot.credential_id.as_deref(), None)
        .await?
    {
      models.push(own);
    }
    let roles = self.applied_roles(client, user_id, space_id).await?;
    let main = roles.get(ModelRole::Main);
    let primary = main.primary.as_ref().filter(|_| models.is_empty());
    for choice in primary.into_iter().chain(&main.backups) {
      if let Some(resolved) = self
        .choose(
          client,
          user_id,
          &choice.provider,
          &choice.model_id,
          choice.credential_id.as_deref(),
          choice.thinking_level,
        )
        .await?
      {
        models.push(resolved);
      }
    }
    Ok(models)
  }

  /// The key of a user's connection `id`, opened for one run.
  ///
  /// # Errors
  /// Returns not found when the connection is gone, a cipher error when its key does not open, or a database error.
  pub(crate) async fn open_key(&self, client: &impl GenericClient, user_id: Uuid, id: Uuid) -> Result<SecretString> {
    let row = GetUserCredential::builder()
      .user_id(user_id)
      .id(id)
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::NotFound)?;
    let key: SecretValue = self.cipher.open(&KeyRow::new(user_id, id).key(), row.api_key).await?;
    Ok(SecretString::from(key.as_sensitive_str().to_owned()))
  }

  /// Seal again, under its user keyring's active data key version, every key sealed under another. Answers how many keys were
  /// sealed again.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a key does not open or seal.
  pub async fn reseal(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut resealed = 0_u64;
    let mut after: Option<(Uuid, Uuid)> = None;
    loop {
      let rows = ListSealedModelCredentials::builder()
        .after_user_id(after.map(|(user_id, _)| user_id))
        .after_id(after.map(|(_, id)| id))
        .page_limit(PAGE)
        .build()
        .query_many(&client)
        .await?;
      let Some(last) = rows.last() else {
        return Ok(resealed);
      };
      after = Some((last.user_id, last.id));
      for row in rows {
        let stored = KeyRow::new(row.user_id, row.id);
        let Some(sealed) = self.cipher.reseal::<SecretValue>(&stored.key(), row.api_key.clone()).await? else {
          continue;
        };
        // A key saved since it was read was sealed by its writer under the active version already.
        let replaced = ResealModelCredential::builder()
          .api_key(&sealed)
          .user_id(row.user_id)
          .id(row.id)
          .previous(&row.api_key)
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
  use super::*;
  use crate::test_database::{Database, Person, sign_in, uuid};
  use pairidaeza_cipher::sealed_key_id;
  use test_context::test_context;

  /// The connections the tests save.
  const OPENAI_1: &str = "019b0a00-0000-7000-8000-000000000401";
  const OPENAI_2: &str = "019b0a00-0000-7000-8000-000000000402";

  fn request(api_key: &str) -> SaveModelCredential {
    SaveModelCredential {
      provider: "openai".into(),
      label: String::new(),
      base_url: None,
      api_key: Some(api_key.into()),
      settings: ModelConnectionSettings::default(),
    }
  }

  async fn save(database: &Database, person: &Person, id: &str, api_key: &str) {
    database
      .engine
      .credentials
      .save(&person.identity, id, request(api_key))
      .await
      .expect("save");
  }

  async fn opened(database: &Database, person: &Person, id: &str) -> Result<String> {
    let key = database.engine.credentials.api_key(&person.identity, id).await?;
    Ok(key.as_sensitive_str().to_owned())
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_saved_key_opens_to_the_same_value_for_its_user(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, OPENAI_1, "sk-ada").await;

    assert_eq!(opened(database, &ada, OPENAI_1).await.expect("open"), "sk-ada");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn saving_the_same_connection_again_replaces_the_key(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, OPENAI_1, "sk-old").await;
    save(database, &ada, OPENAI_1, "sk-new").await;

    assert_eq!(opened(database, &ada, OPENAI_1).await.expect("open"), "sk-new");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn another_user_cannot_open_a_key_under_the_same_connection_id(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bea = sign_in(database, "bea").await;
    save(database, &ada, OPENAI_1, "sk-ada").await;

    assert!(matches!(opened(database, &bea, OPENAI_1).await, Err(Error::NotFound)));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_sealed_key_copied_into_another_users_row_does_not_open(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bea = sign_in(database, "bea").await;
    save(database, &ada, OPENAI_1, "sk-ada").await;
    save(database, &bea, OPENAI_1, "sk-bea").await;
    let client = database.pool.get().await.expect("connection");
    client
      .execute(
        "UPDATE model_credentials SET api_key = (SELECT api_key FROM model_credentials WHERE user_id = $1) WHERE user_id = $2",
        &[&uuid(&ada.user_id), &uuid(&bea.user_id)],
      )
      .await
      .expect("copy");

    assert!(matches!(opened(database, &bea, OPENAI_1).await, Err(Error::Cipher(_))));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_key_twice_succeeds_and_leaves_it_not_found(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, OPENAI_1, "sk-ada").await;
    let credentials = &database.engine.credentials;
    credentials.delete(&ada.identity, OPENAI_1).await.expect("delete");
    credentials.delete(&ada.identity, OPENAI_1).await.expect("delete again");

    assert!(matches!(opened(database, &ada, OPENAI_1).await, Err(Error::NotFound)));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_user_deletes_their_keyring(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, OPENAI_1, "sk-ada").await;
    let client = database.pool.get().await.expect("connection");
    // The user's bots name them as creator; their personal organization goes first, taking its bots with it.
    client
      .execute("DELETE FROM organizations WHERE personal_user_id = $1", &[&uuid(&ada.user_id)])
      .await
      .expect("delete organization");
    client
      .execute("DELETE FROM users WHERE id = $1", &[&uuid(&ada.user_id)])
      .await
      .expect("delete user");

    let keyrings = client
      .query_one(
        "SELECT count(*) FROM kms_keyrings WHERE id = $1",
        &[&format!("user.{}", ada.user_id)],
      )
      .await
      .expect("count");
    assert_eq!(keyrings.get::<_, i64>(0), 0);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn resealing_after_a_rotation_moves_keys_to_the_active_version(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, OPENAI_1, "sk-old").await;
    database.engine.keys.rotate().await.expect("rotate");
    save(database, &ada, OPENAI_2, "sk-new").await;

    database.engine.credentials.reseal().await.expect("reseal");

    let client = database.pool.get().await.expect("connection");
    let versions: Vec<u32> = client
      .query("SELECT api_key FROM model_credentials ORDER BY id", &[])
      .await
      .expect("sealed keys")
      .iter()
      .map(|row| sealed_key_id(&row.get::<_, Vec<u8>>(0)).expect("sealed"))
      .collect();
    assert_eq!(versions[0], versions[1], "the old key is sealed under the version new keys use");
  }
}
