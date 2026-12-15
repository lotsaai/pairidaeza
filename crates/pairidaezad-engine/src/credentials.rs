//! Credentials: a user's model connections, everything about each but its identity sealed at rest under the user's own keyring and
//! opened only for the user, and the models each user runs for each purpose, across their account or in one space.

use std::result::Result as StdResult;

use bot_runtime::{ConnectionId, Credential, HeldModel, ProviderAccess, RunFailure};
use deadpool_postgres::{GenericClient, Pool};
use pairidaeza_cipher::{ContentCipher, EntityKind, FieldName, FieldSpec, JsonEncoded, Keyring, Location};
use pairidaezad_storage::{
  CopyAccountChoicesToSpace, DeleteDeploymentModel, DeleteModelCredential, DeleteOrganizationModelChoice,
  DeleteOrganizationModelConnection, DeleteSpaceChoices, DeleteSpaceModelsOverride, DeleteSpaceOrganizationModelChoice,
  DeleteSpaceRoleChoices, DeleteUnnamedAccountChoices, DeleteUnnamedSpaceChoices, DeleteUserRoleChoices, GetDeploymentModel,
  GetModelCredential, GetOrganizationMember, GetOrganizationModelChoice, GetSpaceMember, GetSpaceModelsOverride, GetSpaceOrganizationModel,
  GetSpacePolicyModel, GetUserCredential, GetUserCredentialRow, GetUserEmail, GetUserId, InsertOrganizationModelConnection,
  InsertSpaceModelsOverride, InsertSpaceRoleChoice, InsertUserRoleChoice, ListConnectionChoices, ListConnectionChoicesRow,
  ListMediaModelChoices, ListModelConnections, ListOrganizationModelConnections, ListProviderBots, ListProviderConnections,
  ListProviderRoutines, ListSealedModelCredentials, ListSpaceRoleChoices, ListUserRoleChoices, LockModelCredential, LockUserCredential,
  ResealModelCredential, UpdateModelConnection, UpsertDeploymentModel, UpsertMediaModelChoice, UpsertModelCredential,
  UpsertOrganizationModelChoice,
};
use protocol::{
  AddOrganizationModel, BotDefinition, DisconnectPreview, MediaKind, MediaSelection, ModelAuthKind, ModelChoice, ModelChoicePatch,
  ModelConnectionSettings, ModelConnectionView, ModelRole, ModelRolePatch, ModelRoles, ModelSetup, OrganizationConnection,
  OrganizationModels, SaveModelCredential, StartModelSignIn, ThinkingLevel,
};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;
use uuid::Uuid;

use crate::{Error, Identity, Result, ids::Named};

/// The provider of an endpoint the person runs at their own address.
pub(crate) const OPENAI_COMPATIBLE: &str = "openai-compatible";

/// One copy of a person's model roles: their account's, or their own for one space.
#[derive(Clone, Copy, Debug)]
enum RoleOwner {
  /// The account's, by user.
  Account(Uuid),
  /// A space's, by space and user.
  Space(Uuid, Uuid),
}

/// What a run starts on, as the person's settings select it.
#[derive(Debug)]
pub(crate) enum Start {
  /// It calls `model`, then `backups` in order when a model fails before its reply says anything. `held` marks a pinned or locked
  /// run, whose model the runtime checks it knows.
  Ready {
    /// The model it starts on; boxed, as a refusal carries far less.
    model: Box<Resolved>,
    /// The models that take over.
    backups: Vec<Resolved>,
    /// The run is pinned or locked to its model.
    held: bool,
  },
  /// Nothing it may call can start.
  Refused(RunFailure),
}

/// The sealed secret of a model connection, as the authenticated data names it.
static SECRET: FieldSpec = FieldSpec::new(EntityKind::from_static("model_credential"), FieldName::from_static("secret"));

/// The sealed key of an organization's shared connection, as the authenticated data names it.
static SHARED_SECRET: FieldSpec = FieldSpec::new(
  EntityKind::from_static("organization_model_connection"),
  FieldName::from_static("secret"),
);

/// What an organization's shared connection keeps sealed: its key.
#[derive(Debug, Deserialize, Serialize)]
struct SharedSecret {
  /// The key.
  #[serde(serialize_with = "exposed")]
  key: SecretString,
}

/// Where an organization connection's key is stored, which is what it is sealed to: the connection `id` of the organization.
struct SharedRow {
  organization_id: String,
  id: String,
}

impl SharedRow {
  /// The row of the connection `id` of `organization_id`, sealed under the organization's keyring.
  fn new(organization_id: Uuid, id: Uuid) -> Self {
    Self {
      organization_id: organization_id.to_string(),
      id: id.to_string(),
    }
  }

  /// Where the connection's key is stored.
  fn secret(&self) -> Location<'_> {
    Location {
      keyring: Keyring::Organization(&self.organization_id),
      field: &SHARED_SECRET,
      row_id: &self.id,
      owner: &self.organization_id,
    }
  }
}

/// The sealed key of the deployment's default model, as the authenticated data names it.
static DEPLOYMENT_SECRET: FieldSpec = FieldSpec::new(EntityKind::from_static("deployment_model"), FieldName::from_static("secret"));

/// Where the deployment's default model's key is stored, which is what it is sealed to.
fn deployment_row() -> Location<'static> {
  Location {
    keyring: Keyring::Deployment,
    field: &DEPLOYMENT_SECRET,
    row_id: "default",
    owner: "deployment",
  }
}

/// The email addresses whose owners administer the deployment once their identity provider verified them, lowercased.
#[derive(Clone, Debug, Default)]
pub struct Admins(Vec<String>);

impl Admins {
  /// The admins named by `emails`, trimmed and lowercased; blank ones are left out.
  pub fn new(emails: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
    Self(
      emails
        .into_iter()
        .map(|email| email.as_ref().trim().to_lowercase())
        .filter(|email| !email.is_empty())
        .collect(),
    )
  }
}

/// How many credentials one page of resealing reads.
const PAGE: i64 = 500;

/// What a connection keeps sealed: everything about it but its identity, by how it authenticates: a key, a sign-in, or a sign-in
/// that must be made again, each with the connection's settings.
#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Secret {
  /// An API key, with the connection's settings.
  ApiKey {
    /// The key.
    #[serde(serialize_with = "exposed")]
    key: SecretString,
    /// The connection's settings besides its provider, name and address.
    settings: ModelConnectionSettings,
  },
  /// A sign-in to the provider, with the connection's settings.
  Oauth {
    /// The sign-in as the bot runtime keeps it; nothing here reads it.
    #[serde(serialize_with = "exposed")]
    credential: SecretString,
    /// The connection's settings besides its provider, name and address.
    settings: ModelConnectionSettings,
  },
  /// A sign-in the provider no longer honours, which the person must make again, with the connection's settings.
  ReconnectRequired {
    /// The connection's settings besides its provider, name and address.
    settings: ModelConnectionSettings,
  },
}

impl Secret {
  /// The connection's settings, keeping nothing else.
  fn into_settings(self) -> ModelConnectionSettings {
    match self {
      Self::ApiKey { settings, .. } | Self::Oauth { settings, .. } | Self::ReconnectRequired { settings } => settings,
    }
  }

  /// How a run reaches the provider of the connection `id`, with the connection's settings.
  fn into_credential(self, id: Uuid) -> (Credential, ModelConnectionSettings) {
    match self {
      Self::ApiKey { key, settings } => (Credential::ApiKey(key), settings),
      Self::Oauth { settings, .. } => (Credential::SignIn(ConnectionId::from(id)), settings),
      Self::ReconnectRequired { settings } => (Credential::ReconnectRequired, settings),
    }
  }

  /// Whether the connection holds a key, and its settings as its owner reads them: how it authenticates and whether it must be
  /// signed in again come from the secret. A key keeps the kind its owner saved, which tells an OpenAI-compatible endpoint apart.
  fn into_view(self) -> (bool, ModelConnectionSettings) {
    match self {
      Self::ApiKey { mut settings, .. } => {
        settings.auth_kind = settings.auth_kind.or(Some(ModelAuthKind::ApiKey));
        settings.reconnect_required = None;
        (true, settings)
      }
      Self::Oauth { mut settings, .. } => {
        settings.auth_kind = Some(ModelAuthKind::Oauth);
        settings.reconnect_required = None;
        (false, settings)
      }
      Self::ReconnectRequired { mut settings } => {
        settings.auth_kind = Some(ModelAuthKind::Oauth);
        settings.reconnect_required = Some(true);
        (false, settings)
      }
    }
  }

  /// The same credential with `settings`.
  fn with_settings(self, settings: ModelConnectionSettings) -> Self {
    match self {
      Self::ApiKey { key, .. } => Self::ApiKey { key, settings },
      Self::Oauth { credential, .. } => Self::Oauth { credential, settings },
      Self::ReconnectRequired { .. } => Self::ReconnectRequired { settings },
    }
  }
}

/// A key or sign-in as its sealed JSON spells it; nothing else writes it out.
fn exposed<S: Serializer>(key: &SecretString, serializer: S) -> StdResult<S::Ok, S::Error> {
  serializer.serialize_str(key.expose_secret())
}

/// A connection's secret as its sealed plaintext: its JSON.
type SealedSecret = JsonEncoded<Secret>;

/// Where the secret of a user's connection is stored, which is what it is sealed to: the connection `id` of the user `user_id`, each
/// as its text.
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

  /// Where the connection's secret is stored.
  fn secret(&self) -> Location<'_> {
    Location {
      keyring: Keyring::User(&self.user_id),
      field: &SECRET,
      row_id: &self.id,
      owner: &self.user_id,
    }
  }
}

/// A thinking level as stored.
pub(crate) fn thinking_text(level: Option<ThinkingLevel>) -> Result<Option<String>> {
  level
    .map(|level| match serde_json::to_value(level)? {
      Value::String(text) => Ok(text),
      other => Ok(other.to_string()),
    })
    .transpose()
}

/// A stored thinking level.
pub(crate) fn thinking_level(text: Option<String>) -> Result<Option<ThinkingLevel>> {
  text.map(|text| Ok(serde_json::from_value(Value::String(text))?)).transpose()
}

/// One stored model choice: its role and position, then the choice.
struct StoredChoice {
  role: String,
  position: i32,
  choice: ModelChoice,
}

/// The choices of every role from their stored rows in position order: the row at position 0 runs first, the others take over.
fn roles_of(rows: Vec<StoredChoice>) -> ModelRoles {
  let mut roles = ModelRoles::default();
  for row in rows {
    let Some(role) = ModelRole::ALL.into_iter().find(|role| role.as_ref() == row.role) else {
      continue;
    };
    let choices = roles.get_mut(role);
    if row.position == 0 {
      choices.primary = Some(row.choice);
    } else {
      choices.backups.push(row.choice);
    }
  }
  roles
}

/// The same model on the same connection.
fn same_row(a: &ModelChoice, b: &ModelChoice) -> bool {
  a.provider == b.provider && a.model_id == b.model_id && a.credential_id == b.credential_id
}

/// The same model, on any connection.
fn same_model(a: &ModelChoice, b: &ModelChoice) -> bool {
  a.provider == b.provider && a.model_id == b.model_id
}

/// A connection as a run uses it: what it reaches, with its credential and settings opened.
#[derive(Clone, Debug)]
pub(crate) struct Connection {
  /// The person's connection it is; `None` for the deployment's default model and an organization's shared connection.
  pub(crate) id: Option<Uuid>,
  /// Its provider.
  pub(crate) provider: String,
  /// The address of its API, when it names one.
  pub(crate) base_url: Option<String>,
  /// How a run reaches its provider.
  pub(crate) credential: Credential,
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

impl Resolved {
  /// The model `model_id` on `connection`, thinking at `thinking` or else as the connection sets for the model.
  fn on(connection: Connection, model_id: &str, thinking: Option<ThinkingLevel>) -> Self {
    Self {
      thinking: thinking.or_else(|| connection.settings.for_model(model_id).thinking_level),
      model_id: model_id.to_owned(),
      connection,
    }
  }
}

/// Which of a person's connections a choice runs on.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Serving {
  /// Only this one.
  Exactly(Uuid),
  /// This one while it exists, else as [`Serving::Any`].
  Preferred(Uuid),
  /// The provider's connection that saved the model, else its newest; an OpenAI-compatible model only on a connection that turns it
  /// on.
  Any,
}

impl Serving {
  /// How a choice naming `credential_id`, or none, runs.
  pub(crate) fn exactly(credential_id: Option<&str>) -> Result<Self> {
    Ok(match credential_id {
      Some(id) => Self::Exactly(id.related()?),
      None => Self::Any,
    })
  }
}

/// A person's main model in a space, and the connection that serves it.
#[derive(Clone, Debug)]
pub(crate) enum MainModel {
  /// The organization connection they chose in the space's organization, opened.
  Organization(Resolved),
  /// The primary of their main role as it applies in the space, with their connection that serves it, when one does.
  Own {
    /// The choice.
    choice: ModelChoice,
    /// Their connection that serves it.
    connection: Option<Connection>,
  },
}

impl MainModel {
  /// Its provider and model.
  fn model(&self) -> (&str, &str) {
    match self {
      Self::Organization(resolved) => (&resolved.connection.provider, &resolved.model_id),
      Self::Own { choice, .. } => (&choice.provider, &choice.model_id),
    }
  }

  /// Whether it can run: an organization connection, or a connection of the person's serves it.
  fn runnable(&self) -> bool {
    match self {
      Self::Organization(_) => true,
      Self::Own { connection, .. } => connection.is_some(),
    }
  }
}

/// What a run asks to run on before a space's lock: a provider and model when it names one, the connection it
/// prefers, and how hard it thinks.
struct OwnChoice<'a> {
  model: Option<(&'a str, &'a str)>,
  preferred: Option<Uuid>,
  thinking: Option<ThinkingLevel>,
}

/// Each user's model connections, sealed under the user's keyring but for their identity, and the models each user runs for each
/// purpose.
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

  pub(crate) async fn user_id(&self, client: &impl GenericClient, caller: &Identity) -> Result<Uuid> {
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

  /// `secret`, sealed for the connection `id` of the user `user_id`.
  async fn seal(&self, user_id: Uuid, id: Uuid, secret: Secret) -> Result<Vec<u8>> {
    Ok(
      self
        .cipher
        .seal(&KeyRow::new(user_id, id).secret(), &JsonEncoded::new(secret))
        .await?,
    )
  }

  /// The secret `sealed` holds for the connection `id` of the user `user_id`.
  async fn open(&self, user_id: Uuid, id: Uuid, sealed: Vec<u8>) -> Result<Secret> {
    let opened: SealedSecret = self.cipher.open(&KeyRow::new(user_id, id).secret(), sealed).await?;
    Ok(opened.0)
  }

  /// Whether the caller administers the deployment: their identity provider verified their email, and `admins` names it.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database error.
  pub async fn is_admin(&self, caller: &Identity, admins: &Admins) -> Result<bool> {
    if admins.0.is_empty() {
      return Ok(false);
    }
    let client = self.pool.get().await?;
    let row = GetUserEmail::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(row.email_verified && admins.0.contains(&row.email.to_lowercase()))
  }

  /// Refuses a caller who does not administer the deployment.
  async fn require_admin(&self, caller: &Identity, admins: &Admins) -> Result<()> {
    if self.is_admin(caller, admins).await? {
      Ok(())
    } else {
      Err(Error::Forbidden)
    }
  }

  /// The deployment's default model, when an admin set one: what members without a model of their own run on.
  ///
  /// # Errors
  /// Returns a database error.
  pub async fn deployment_choice(&self) -> Result<Option<ModelChoice>> {
    let client = self.pool.get().await?;
    Ok(
      GetDeploymentModel::builder()
        .build()
        .query_opt(&client)
        .await?
        .map(|row| ModelChoice {
          provider: row.provider,
          model_id: row.model_id,
          credential_id: None,
          thinking_level: None,
        }),
    )
  }

  /// The deployment's default model as an admin sees it, without its key; only admins may read it.
  ///
  /// # Errors
  /// Returns forbidden for a caller who is not an admin, or the errors of [`Self::is_admin`].
  pub(crate) async fn admin_deployment_choice(&self, caller: &Identity, admins: &Admins) -> Result<Option<ModelChoice>> {
    self.require_admin(caller, admins).await?;
    self.deployment_choice().await
  }

  /// Sets the deployment's default model to `model_id` of `provider` with `key`, or with the saved key when `key` is none, which
  /// only the provider it was saved for can; only admins may. The engine has checked the provider and the model.
  ///
  /// # Errors
  /// Returns forbidden for a caller who is not an admin, a missing-key error when no key of this provider is saved, a cipher error,
  /// or a database error.
  pub(crate) async fn save_deployment_model(
    &self,
    caller: &Identity,
    admins: &Admins,
    provider: &str,
    model_id: &str,
    key: Option<SecretString>,
  ) -> Result<()> {
    self.require_admin(caller, admins).await?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let secret = match key {
      Some(key) => self.cipher.seal(&deployment_row(), &JsonEncoded::new(SharedSecret { key })).await?,
      None => match GetDeploymentModel::builder().build().query_opt(&transaction).await? {
        Some(row) if row.provider == provider => row.secret,
        _ => return Err(Error::MissingKey),
      },
    };
    UpsertDeploymentModel::builder()
      .provider(provider)
      .model_id(model_id)
      .secret(&secret)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(())
  }

  /// Removes the deployment's default model and its key; only admins may. Removing none changes nothing.
  ///
  /// # Errors
  /// Returns forbidden for a caller who is not an admin, or a database error.
  pub(crate) async fn clear_deployment_model(&self, caller: &Identity, admins: &Admins) -> Result<()> {
    self.require_admin(caller, admins).await?;
    let client = self.pool.get().await?;
    DeleteDeploymentModel::builder().build().query_many(&client).await?;
    Ok(())
  }

  /// The deployment's default model, opened: what a run calls when the person chose no main model.
  async fn deployment_model(&self, client: &impl GenericClient) -> Result<Option<Resolved>> {
    let Some(row) = GetDeploymentModel::builder().build().query_opt(client).await? else {
      return Ok(None);
    };
    let opened: JsonEncoded<SharedSecret> = self.cipher.open(&deployment_row(), row.secret).await?;
    Ok(Some(Resolved {
      connection: Connection {
        id: None,
        provider: row.provider,
        base_url: None,
        credential: Credential::ApiKey(opened.0.key),
        settings: ModelConnectionSettings::default(),
      },
      model_id: row.model_id,
      thinking: None,
    }))
  }

  /// Store the caller's connection `id`: with a key, replacing any stored before; without one, changing the stored connection's
  /// settings and keeping its key, sealed again with them. The engine has checked that a model adapter serves the provider.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, a missing-key error for a new connection without a key, a cipher error
  /// when the secret does not open or seal, or a database or serialization error.
  pub(crate) async fn save(&self, caller: &Identity, id: &str, request: SaveModelCredential) -> Result<()> {
    let id: Uuid = id.named()?;
    let SaveModelCredential {
      provider,
      label,
      base_url,
      api_key,
      settings,
    } = request;
    let mut client = self.pool.get().await?;
    let Some(api_key) = api_key else {
      let transaction = client.transaction().await?;
      let stored = LockModelCredential::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .id(id)
        .build()
        .query_opt(&transaction)
        .await?
        .ok_or(Error::MissingKey)?;
      let secret = self.open(stored.user_id, id, stored.secret).await?.with_settings(settings);
      let sealed = self.seal(stored.user_id, id, secret).await?;
      UpdateModelConnection::builder()
        .provider(&provider)
        .base_url(base_url.as_deref())
        .label(&label)
        .secret(&sealed)
        .user_id(stored.user_id)
        .id(id)
        .build()
        .query_one(&transaction)
        .await?;
      transaction.commit().await?;
      return Ok(());
    };
    let user_id = self.user_id(&client, caller).await?;
    let secret = Secret::ApiKey {
      key: SecretString::from(api_key),
      settings,
    };
    let sealed = self.seal(user_id, id, secret).await?;
    UpsertModelCredential::builder()
      .id(id)
      .provider(&provider)
      .base_url(base_url.as_deref())
      .label(&label)
      .secret(&sealed)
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
    let mut client = self.pool.get().await?;
    let user_id = self.user_id(&client, caller).await?;
    let transaction = client.transaction().await?;
    if let Some(stored) = self.stored(&transaction, user_id, id).await? {
      let others = ListProviderConnections::builder()
        .user_id(user_id)
        .provider(&stored.provider)
        .build()
        .query_many(&transaction)
        .await?;
      // Choices naming no connection ran on the provider's last one, and go with it in the account and every space; choices naming
      // this connection go with it by its foreign key.
      if others.iter().all(|other| other.id == id) {
        DeleteUnnamedAccountChoices::builder()
          .user_id(user_id)
          .provider(&stored.provider)
          .build()
          .query_many(&transaction)
          .await?;
        DeleteUnnamedSpaceChoices::builder()
          .user_id(user_id)
          .provider(&stored.provider)
          .build()
          .query_many(&transaction)
          .await?;
      }
    }
    DeleteModelCredential::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_many(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(())
  }

  /// What disconnecting the caller's connection `id` takes with it: whether it
  /// runs a main model or another choice, in the account or any space, and the caller's bots and active routines on its provider,
  /// named only when it is the provider's last connection. Nothing for a connection that is not the caller's.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database error.
  pub async fn disconnect_preview(&self, caller: &Identity, id: &str) -> Result<DisconnectPreview> {
    let id: Uuid = id.named()?;
    let client = self.pool.get().await?;
    let user_id = self.user_id(&client, caller).await?;
    let Some(stored) = self.stored(&client, user_id, id).await? else {
      return Ok(DisconnectPreview::default());
    };
    let last = ListProviderConnections::builder()
      .user_id(user_id)
      .provider(&stored.provider)
      .build()
      .query_many(&client)
      .await?
      .len()
      == 1;
    let served = ListConnectionChoices::builder()
      .user_id(user_id)
      .provider(&stored.provider)
      .credential_id(id)
      .last(last)
      .build()
      .query_many(&client)
      .await?;
    let runs_main = |row: &ListConnectionChoicesRow| row.role == ModelRole::Main.as_ref() && row.position == 0;
    let bots = ListProviderBots::builder()
      .user_id(user_id)
      .provider(&stored.provider)
      .build()
      .query_many(&client)
      .await?;
    let routines = ListProviderRoutines::builder()
      .user_id(user_id)
      .provider(&stored.provider)
      .build()
      .query_many(&client)
      .await?;
    let total = |totals: Option<i64>| u64::try_from(totals.unwrap_or(0));
    let used_by_total = total(bots.first().map(|row| row.total))?.saturating_add(total(routines.first().map(|row| row.total))?);
    let used_by = if last {
      bots
        .into_iter()
        .map(|row| row.name)
        .chain(routines.into_iter().map(|row| row.name))
        .take(3)
        .collect()
    } else {
      Vec::new()
    };
    Ok(DisconnectPreview {
      main_model: served.iter().any(runs_main),
      other_choice: served.iter().any(|row| !runs_main(row)),
      used_by,
      used_by_total,
    })
  }

  /// What reaches the provider of the caller's connection `id`: the provider, its address and the key, opened.
  ///
  /// # Errors
  /// Returns not found when the caller has no such connection, a no-key error for a connection signed in to its provider, a cipher
  /// error when its secret does not open, or a database error.
  pub async fn access(&self, caller: &Identity, id: &str) -> Result<ProviderAccess> {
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
    let Secret::ApiKey { key: api_key, .. } = self.open(row.user_id, id, row.secret).await? else {
      return Err(Error::NoKey);
    };
    Ok(ProviderAccess {
      provider: row.provider,
      base_url: row.base_url,
      api_key,
    })
  }

  /// The caller's connections, oldest first, without their keys or sign-ins.
  ///
  /// # Errors
  /// Returns a cipher error when a secret does not open, or a database error.
  pub async fn connections(&self, caller: &Identity) -> Result<Vec<ModelConnectionView>> {
    let client = self.pool.get().await?;
    let rows = ListModelConnections::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&client)
      .await?;
    let mut connections = Vec::with_capacity(rows.len());
    for row in rows {
      let (has_key, settings) = self.open(row.user_id, row.id, row.secret).await?.into_view();
      connections.push(ModelConnectionView {
        id: row.id.to_string(),
        provider: row.provider,
        label: row.label,
        has_key,
        base_url: row.base_url,
        settings,
      });
    }
    Ok(connections)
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
          position: row.position,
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
          position: row.position,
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

  /// The models of one copy of a person's roles.
  async fn owned_roles(&self, client: &impl GenericClient, owner: RoleOwner) -> Result<ModelRoles> {
    match owner {
      RoleOwner::Account(user_id) => self.account_roles(client, user_id).await,
      RoleOwner::Space(space_id, user_id) => self.own_space_roles(client, space_id, user_id).await,
    }
  }

  /// Rewrites one role's list in one copy of a person's roles as `patch` changes it:
  /// what it leaves out stays; a choice without a thinking level keeps the one saved for the same row, else for the same model; a
  /// choice without a connection keeps the one its model ran on when only one did; a backup that repeats the primary or an earlier
  /// backup is dropped.
  async fn write_role(&self, client: &impl GenericClient, owner: RoleOwner, role: ModelRole, patch: &ModelRolePatch) -> Result<()> {
    let current = self.owned_roles(client, owner).await?.get(role).clone();
    let saved: Vec<&ModelChoice> = current.primary.iter().chain(&current.backups).collect();
    let with_thinking = |choice: &ModelChoicePatch| {
      let asked = ModelChoice {
        provider: choice.provider.clone(),
        model_id: choice.model_id.clone(),
        credential_id: choice.credential_id.clone(),
        thinking_level: None,
      };
      let thinking_level = match choice.thinking_level {
        Some(level) => level,
        None => saved
          .iter()
          .find(|saved| same_row(saved, &asked))
          .or_else(|| saved.iter().find(|saved| same_model(saved, &asked)))
          .and_then(|saved| saved.thinking_level),
      };
      let owners: Vec<&&ModelChoice> = saved.iter().filter(|saved| same_model(saved, &asked)).collect();
      let credential_id = match (&asked.credential_id, owners.as_slice()) {
        (Some(id), _) => Some(id.clone()),
        (None, [only]) => only.credential_id.clone(),
        (None, _) => None,
      };
      ModelChoice {
        credential_id,
        thinking_level,
        ..asked
      }
    };
    let primary = match &patch.primary {
      None => current.primary.clone(),
      Some(None) => None,
      Some(Some(choice)) => Some(with_thinking(choice)),
    };
    let requested: Vec<ModelChoice> = match &patch.backups {
      Some(backups) => backups.iter().map(with_thinking).collect(),
      None => current.backups.clone(),
    };
    let mut backups: Vec<ModelChoice> = Vec::with_capacity(requested.len());
    for backup in requested {
      if primary.as_ref().is_some_and(|primary| same_row(primary, &backup)) || backups.iter().any(|kept| same_row(kept, &backup)) {
        continue;
      }
      backups.push(backup);
    }
    match owner {
      RoleOwner::Account(user_id) => {
        DeleteUserRoleChoices::builder()
          .user_id(user_id)
          .role(role.as_ref())
          .build()
          .query_many(client)
          .await?;
      }
      RoleOwner::Space(space_id, user_id) => {
        DeleteSpaceRoleChoices::builder()
          .space_id(space_id)
          .user_id(user_id)
          .role(role.as_ref())
          .build()
          .query_many(client)
          .await?;
      }
    }
    // The primary takes position 0; without one, the backups start at 1, so none of them becomes the primary.
    let rows = primary.iter().map(|choice| (0, choice)).chain((1..).zip(&backups));
    for (position, choice) in rows {
      let thinking = thinking_text(choice.thinking_level)?;
      let credential_id: Option<Uuid> = choice.credential_id.as_deref().map(Named::related).transpose()?;
      match owner {
        RoleOwner::Account(user_id) => {
          InsertUserRoleChoice::builder()
            .user_id(user_id)
            .role(role.as_ref())
            .position(position)
            .provider(&choice.provider)
            .model_id(&choice.model_id)
            .thinking_level(thinking.as_deref())
            .credential_id(credential_id)
            .build()
            .query_one(client)
            .await?;
        }
        RoleOwner::Space(space_id, user_id) => {
          InsertSpaceRoleChoice::builder()
            .space_id(space_id)
            .user_id(user_id)
            .role(role.as_ref())
            .position(position)
            .provider(&choice.provider)
            .model_id(&choice.model_id)
            .thinking_level(thinking.as_deref())
            .credential_id(credential_id)
            .build()
            .query_one(client)
            .await?;
        }
      }
    }
    Ok(())
  }

  /// Changes the models the caller runs for `role` across their account as `patch` says. A new main model there replaces the
  /// organization model of `space_id`, the space they are in, when that space follows their account's models.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or does not belong to `space_id`, or a database or serialization error.
  pub async fn save_role(&self, caller: &Identity, role: ModelRole, patch: &ModelRolePatch, space_id: Option<&str>) -> Result<()> {
    let space_id: Option<Uuid> = space_id.map(Named::named).transpose()?;
    let mut client = self.pool.get().await?;
    let user_id = self.user_id(&client, caller).await?;
    let transaction = client.transaction().await?;
    self.write_role(&transaction, RoleOwner::Account(user_id), role, patch).await?;
    if role == ModelRole::Main
      && patch.primary.is_some()
      && let Some(space_id) = space_id
    {
      self.member(&transaction, caller, space_id).await?;
      if !self.overridden(&transaction, space_id, user_id).await? {
        self.forget_organization_model(&transaction, space_id, user_id).await?;
      }
    }
    transaction.commit().await?;
    Ok(())
  }

  /// Forgets the organization model a member chose in the organization of `space_id`.
  async fn forget_organization_model(&self, client: &impl GenericClient, space_id: Uuid, user_id: Uuid) -> Result<()> {
    DeleteSpaceOrganizationModelChoice::builder()
      .space_id(space_id)
      .user_id(user_id)
      .build()
      .query_many(client)
      .await?;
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

  pub(crate) async fn member(&self, client: &impl GenericClient, caller: &Identity, space_id: Uuid) -> Result<Uuid> {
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

  /// Changes the models the caller runs for `role` in one space as `patch` says. When the patch requires it, a space that does not
  /// override the caller's account models is refused. A new main model replaces the space's organization model while the space overrides the account's models.
  ///
  /// # Errors
  /// Returns not found for a space the caller does not belong to, a customization-off error, or a database or serialization error.
  pub async fn save_space_role(&self, caller: &Identity, space_id: &str, role: ModelRole, patch: &ModelRolePatch) -> Result<()> {
    let space_id: Uuid = space_id.named()?;
    let mut client = self.pool.get().await?;
    let user_id = self.member(&client, caller, space_id).await?;
    let transaction = client.transaction().await?;
    let overridden = self.overridden(&transaction, space_id, user_id).await?;
    if patch.require_active_override && !overridden {
      return Err(Error::ModelCustomizationOff);
    }
    self
      .write_role(&transaction, RoleOwner::Space(space_id, user_id), role, patch)
      .await?;
    if role == ModelRole::Main && patch.primary.is_some() && overridden {
      self.forget_organization_model(&transaction, space_id, user_id).await?;
    }
    transaction.commit().await?;
    Ok(())
  }

  /// Make a space use the caller's own choices for it, starting from a copy of their account's, or follow their account's models
  /// again and forget its own. Asking for what the space already does changes nothing.
  ///
  /// # Errors
  /// Returns not found for a space the caller does not belong to, or a database error.
  pub async fn set_space_override(&self, caller: &Identity, space_id: &str, overridden: bool) -> Result<()> {
    let space_id: Uuid = space_id.named()?;
    let mut client = self.pool.get().await?;
    let user_id = self.member(&client, caller, space_id).await?;
    let transaction = client.transaction().await?;
    if self.overridden(&transaction, space_id, user_id).await? == overridden {
      return Ok(());
    }
    DeleteSpaceChoices::builder()
      .space_id(space_id)
      .user_id(user_id)
      .build()
      .query_many(&transaction)
      .await?;
    if overridden {
      CopyAccountChoicesToSpace::builder()
        .space_id(space_id)
        .user_id(user_id)
        .build()
        .query_many(&transaction)
        .await?;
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
    }
    transaction.commit().await?;
    Ok(())
  }

  /// A user's stored connection `id`, sealed.
  async fn stored(&self, client: &impl GenericClient, user_id: Uuid, id: Uuid) -> Result<Option<GetUserCredentialRow>> {
    Ok(
      GetUserCredential::builder()
        .user_id(user_id)
        .id(id)
        .build()
        .query_opt(client)
        .await?,
    )
  }

  /// A user's connection `id`, opened.
  pub(crate) async fn connection(&self, client: &impl GenericClient, user_id: Uuid, id: Uuid) -> Result<Option<Connection>> {
    let Some(row) = self.stored(client, user_id, id).await? else {
      return Ok(None);
    };
    let (credential, settings) = self.open(user_id, row.id, row.secret).await?.into_credential(row.id);
    Ok(Some(Connection {
      id: Some(row.id),
      provider: row.provider,
      base_url: row.base_url,
      credential,
      settings,
    }))
  }

  /// A user's connections of `provider`, newest first, opened.
  pub(crate) async fn provider_connections(&self, client: &impl GenericClient, user_id: Uuid, provider: &str) -> Result<Vec<Connection>> {
    let rows = ListProviderConnections::builder()
      .user_id(user_id)
      .provider(provider)
      .build()
      .query_many(client)
      .await?;
    let mut connections = Vec::with_capacity(rows.len());
    for row in rows {
      let (credential, settings) = self.open(user_id, row.id, row.secret).await?.into_credential(row.id);
      connections.push(Connection {
        id: Some(row.id),
        provider: provider.to_owned(),
        base_url: row.base_url,
        credential,
        settings,
      });
    }
    Ok(connections)
  }

  /// The user's connection a choice of `model_id` of `provider` runs on, as `serving` says: a named connection only when it is of the provider; otherwise the connection that saved the model,
  /// else the newest; an OpenAI-compatible model only on a connection that turns it on.
  pub(crate) async fn serving(
    &self,
    client: &impl GenericClient,
    user_id: Uuid,
    provider: &str,
    model_id: &str,
    serving: Serving,
  ) -> Result<Option<Connection>> {
    let named = match serving {
      Serving::Exactly(id) | Serving::Preferred(id) => self
        .connection(client, user_id, id)
        .await?
        .filter(|connection| connection.provider == provider),
      Serving::Any => None,
    };
    if named.is_some() || matches!(serving, Serving::Exactly(_)) {
      return Ok(named);
    }
    let connections = self.provider_connections(client, user_id, provider).await?;
    let mut at = connections
      .iter()
      .position(|connection| connection.settings.model_id.as_deref() == Some(model_id))
      .unwrap_or(0);
    if provider == OPENAI_COMPATIBLE && connections.get(at).is_some_and(|chosen| !chosen.settings.runs(model_id)) {
      let Some(enabling) = connections.iter().position(|connection| connection.settings.runs(model_id)) else {
        return Ok(None);
      };
      at = enabling;
    }
    Ok(connections.into_iter().nth(at))
  }

  /// Store the caller's sign-in `credential` as the connection `start` names, replacing a key or sign-in stored there before and
  /// keeping its settings.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, a cipher error when a stored secret does not open or the new one does not
  /// seal, or a database error.
  pub async fn save_sign_in(&self, caller: &Identity, start: &StartModelSignIn, credential: SecretString) -> Result<()> {
    let id: Uuid = start.credential_id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let user_id = self.user_id(&transaction, caller).await?;
    let stored = LockModelCredential::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&transaction)
      .await?;
    let settings = match stored {
      Some(stored) => self.open(stored.user_id, id, stored.secret).await?.into_settings(),
      None => ModelConnectionSettings::default(),
    };
    let sealed = self.seal(user_id, id, Secret::Oauth { credential, settings }).await?;
    UpsertModelCredential::builder()
      .id(id)
      .provider(start.provider.as_ref())
      .base_url(None)
      .label(&start.label)
      .secret(&sealed)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    transaction.commit().await?;
    Ok(())
  }

  /// The sign-in of a user's connection `id`, the connection's row locked until `client`'s transaction ends. `None` when the
  /// connection does not exist or holds no sign-in.
  pub(crate) async fn sign_in(&self, client: &impl GenericClient, user_id: Uuid, id: Uuid) -> Result<Option<SecretString>> {
    let Some(row) = LockUserCredential::builder()
      .user_id(user_id)
      .id(id)
      .build()
      .query_opt(client)
      .await?
    else {
      return Ok(None);
    };
    Ok(match self.open(user_id, id, row.secret).await? {
      Secret::Oauth { credential, .. } => Some(credential),
      Secret::ApiKey { .. } | Secret::ReconnectRequired { .. } => None,
    })
  }

  /// Seal the user's connection `id` again with the secret `change` makes of its own, in place; nothing when it does not exist.
  async fn replace(&self, client: &impl GenericClient, user_id: Uuid, id: Uuid, change: impl FnOnce(Secret) -> Secret) -> Result<()> {
    let Some(row) = LockUserCredential::builder()
      .user_id(user_id)
      .id(id)
      .build()
      .query_opt(client)
      .await?
    else {
      return Ok(());
    };
    let secret = change(self.open(user_id, id, row.secret).await?);
    let sealed = self.seal(user_id, id, secret).await?;
    UpdateModelConnection::builder()
      .provider(&row.provider)
      .base_url(row.base_url.as_deref())
      .label(&row.label)
      .secret(&sealed)
      .user_id(user_id)
      .id(id)
      .build()
      .query_one(client)
      .await?;
    Ok(())
  }

  /// Replace the sign-in of a user's connection `id` with `credential`, refreshed, keeping its settings.
  pub(crate) async fn keep_sign_in(&self, client: &impl GenericClient, user_id: Uuid, id: Uuid, credential: &SecretString) -> Result<()> {
    let credential = credential.clone();
    self
      .replace(client, user_id, id, |secret| Secret::Oauth {
        credential,
        settings: secret.into_settings(),
      })
      .await
  }

  /// Forget the sign-in of a user's connection `id`, keeping its settings: the person must sign in again.
  pub(crate) async fn lose_sign_in(&self, client: &impl GenericClient, user_id: Uuid, id: Uuid) -> Result<()> {
    self
      .replace(client, user_id, id, |secret| Secret::ReconnectRequired {
        settings: secret.into_settings(),
      })
      .await
  }

  /// A person's main model in a space: the organization connection they
  /// chose in the space's organization, else the primary of their main role as it applies in the space, with the connection of
  /// theirs that serves it.
  pub(crate) async fn main_model(&self, client: &impl GenericClient, user_id: Uuid, space_id: Uuid) -> Result<Option<MainModel>> {
    if let Some(shared) = self.organization_model(client, user_id, space_id).await? {
      return Ok(Some(MainModel::Organization(shared)));
    }
    let roles = self.applied_roles(client, user_id, space_id).await?;
    let Some(choice) = roles.main.primary else {
      return Ok(None);
    };
    let serving = Serving::exactly(choice.credential_id.as_deref())?;
    let connection = self.serving(client, user_id, &choice.provider, &choice.model_id, serving).await?;
    Ok(Some(MainModel::Own { choice, connection }))
  }

  /// The backups of a person's main role as it applies in a space that a connection of theirs runs, each at its own thinking level,
  /// in order.
  async fn backups(&self, client: &impl GenericClient, user_id: Uuid, space_id: Uuid) -> Result<Vec<Resolved>> {
    let roles = self.applied_roles(client, user_id, space_id).await?;
    let mut backups = Vec::with_capacity(roles.main.backups.len());
    for choice in &roles.main.backups {
      let serving = Serving::exactly(choice.credential_id.as_deref())?;
      if let Some(connection) = self.serving(client, user_id, &choice.provider, &choice.model_id, serving).await? {
        backups.push(Resolved::on(connection, &choice.model_id, choice.thinking_level));
      }
    }
    Ok(backups)
  }

  /// What a person's run of a bot with `bot`'s settings starts on in a space.
  ///
  /// The run's own choice is the model it is pinned to, else its bot's. A space that runs every bot on one model replaces it,
  /// keeping its thinking level only for that model. The choice runs on a connection of the person's that serves it; else their
  /// main model, when it is an organization's, names a connection, or one of theirs serves it; else the deployment's default. A
  /// pinned or locked run whose model has no connection of theirs fails instead. Thinking: none for a choice that cannot run; else
  /// the choice's, else the main model's when the run is on that model. When the model cannot start, the first backup that can
  /// starts instead; backups never stand in for a pinned or locked run, a bot's own connection or an organization's. A paused turn
  /// that ran on a backup resumes on it, unless the space now runs every bot on another model.
  pub(crate) async fn start(
    &self,
    client: &impl GenericClient,
    user_id: Uuid,
    space_id: Uuid,
    bot: &BotDefinition,
    held: Option<&HeldModel>,
  ) -> Result<Start> {
    let lock = GetSpacePolicyModel::builder().space_id(space_id).build().query_opt(client).await?;
    if let Some(HeldModel::Resumed { pin, connection }) = held {
      if let Some(lock) = &lock
        && (lock.provider != pin.provider || lock.model_id != pin.model)
      {
        return Ok(Start::Refused(RunFailure::ModelLocked));
      }
      let resumed = match connection {
        Some(id) => self.connection(client, user_id, *id.as_ref()).await?,
        None => None,
      };
      let Some(resumed) = resumed.filter(|connection| connection.provider == pin.provider) else {
        return Ok(Start::Refused(RunFailure::PausedModelLost));
      };
      let model = Resolved::on(resumed, &pin.model, pin.thinking);
      let backups = if lock.is_some() {
        Vec::new()
      } else {
        self.backups(client, user_id, space_id).await?
      };
      return Ok(Self::ready(Some(model), backups, false));
    }
    let (own, pinned) = match held {
      Some(HeldModel::Pinned(pin)) => (
        OwnChoice {
          model: Some((&pin.provider, &pin.model)),
          preferred: None,
          thinking: pin.thinking,
        },
        true,
      ),
      _ => (
        OwnChoice {
          model: bot.model.as_ref().map(|model| (model.provider.as_str(), model.id.as_str())),
          preferred: bot.model.as_ref().and_then(|model| model.credential_id.as_deref()?.named().ok()),
          thinking: bot.thinking_level,
        },
        false,
      ),
    };
    let choice = match &lock {
      Some(lock) => OwnChoice {
        model: Some((&lock.provider, &lock.model_id)),
        preferred: None,
        thinking: own.thinking.filter(|_| {
          own
            .model
            .is_none_or(|(provider, model)| provider == lock.provider && model == lock.model_id)
        }),
      },
      None => own,
    };
    let held_choice = pinned || lock.is_some();
    let chosen = match choice.model {
      Some((provider, model)) => {
        let serving = choice.preferred.map_or(Serving::Any, Serving::Preferred);
        self.serving(client, user_id, provider, model, serving).await?
      }
      None => None,
    };
    if held_choice && chosen.is_none() {
      return Ok(Start::Refused(RunFailure::ProviderRequired));
    }
    let main = self.main_model(client, user_id, space_id).await?;
    // The bot's or pin's model when a connection serves it; else the main model when it can be tried; else the deployment's. A main
    // model naming a connection that no longer serves it is tried and cannot start.
    let (selected, fixed, organization) = match (choice.model, chosen) {
      (Some((_, model)), Some(connection)) => {
        let fixed = connection.id.is_some() && connection.id == choice.preferred;
        (Some(Some((connection, model.to_owned()))), fixed, false)
      }
      _ => match &main {
        Some(MainModel::Organization(shared)) => (Some(Some((shared.connection.clone(), shared.model_id.clone()))), false, true),
        Some(MainModel::Own { choice, connection }) if choice.credential_id.is_some() || connection.is_some() => (
          Some(connection.clone().map(|connection| (connection, choice.model_id.clone()))),
          false,
          false,
        ),
        _ => (
          self
            .deployment_model(client)
            .await?
            .map(|deployment| Some((deployment.connection, deployment.model_id))),
          false,
          false,
        ),
      },
    };
    let runs_choice = matches!(
      (&selected, choice.model),
      (Some(Some((connection, model))), Some((provider, chosen))) if connection.provider == provider && model == chosen
    );
    let thinking = if choice.model.is_some() && !runs_choice {
      // The bot's own model cannot run, and its thinking level belongs to that model.
      None
    } else {
      let main_thinking = match (&main, &selected) {
        (Some(MainModel::Own { choice, .. }), Some(Some((connection, model))))
          if choice.provider == connection.provider && choice.model_id == *model =>
        {
          choice.thinking_level
        }
        _ => None,
      };
      choice.thinking.or(main_thinking)
    };
    let model = selected
      .flatten()
      .map(|(connection, model)| Resolved::on(connection, &model, thinking));
    let backups = if held_choice || fixed || organization {
      Vec::new()
    } else {
      self.backups(client, user_id, space_id).await?
    };
    Ok(Self::ready(model, backups, held_choice))
  }

  /// The run's start: `model`, else the first of `backups`, with the backups after it that are not the model it runs; or a run that
  /// needs a model when nothing can start.
  fn ready(model: Option<Resolved>, backups: Vec<Resolved>, held: bool) -> Start {
    let mut backups = backups.into_iter();
    let Some(model) = model.or_else(|| backups.next()) else {
      return Start::Refused(RunFailure::ModelRequired);
    };
    // The running model is not its own backup, unless another connection serves it.
    let backups = backups
      .filter(|backup| {
        backup.connection.provider != model.connection.provider
          || backup.model_id != model.model_id
          || backup.connection.id != model.connection.id
      })
      .collect();
    Start::Ready {
      model: Box::new(model),
      backups,
      held,
    }
  }

  /// Whether a person needs a model in a space: no main model of theirs can
  /// run and the deployment has no default model.
  pub(crate) async fn needs_model(&self, client: &impl GenericClient, user_id: Uuid, space_id: Uuid) -> Result<bool> {
    let main = self.main_model(client, user_id, space_id).await?;
    if main.as_ref().is_some_and(MainModel::runnable) {
      return Ok(false);
    }
    Ok(GetDeploymentModel::builder().build().query_opt(client).await?.is_none())
  }

  /// Whether a bot with `bot`'s settings runs its own model on a connection of the person's.
  pub(crate) async fn runs_own_model(&self, client: &impl GenericClient, user_id: Uuid, bot: &BotDefinition) -> Result<bool> {
    let Some(model) = &bot.model else {
      return Ok(false);
    };
    let serving = model
      .credential_id
      .as_deref()
      .and_then(|id| id.named().ok())
      .map_or(Serving::Any, Serving::Preferred);
    Ok(self.serving(client, user_id, &model.provider, &model.id, serving).await?.is_some())
  }

  /// The model that runs for the caller in a space while no bot runs its own: their main model while it can run, else the deployment's default.
  ///
  /// # Errors
  /// Returns not found for a space the caller does not belong to, or a database or cipher error.
  pub async fn model_setup(&self, caller: &Identity, space_id: &str) -> Result<ModelSetup> {
    let space_id: Uuid = space_id.named()?;
    let client = self.pool.get().await?;
    let user_id = self.member(&client, caller, space_id).await?;
    let main = self.main_model(&client, user_id, space_id).await?.filter(MainModel::runnable);
    let deployment = GetDeploymentModel::builder().build().query_opt(&client).await?;
    let model = match &main {
      Some(main) => {
        let (provider, model) = main.model();
        Some((provider.to_owned(), model.to_owned()))
      }
      None => deployment.as_ref().map(|row| (row.provider.clone(), row.model_id.clone())),
    };
    let default_credential_id = match &main {
      Some(MainModel::Own { connection, .. }) => connection.as_ref().and_then(|connection| connection.id),
      _ => None,
    };
    Ok(ModelSetup {
      needs_model: main.is_none() && deployment.is_none(),
      default_provider: model.as_ref().map(|(provider, _)| provider.clone()),
      default_model: model.map(|(_, model)| model),
      default_credential_id: default_credential_id.map(|id| id.to_string()),
    })
  }

  /// The organization connection a user chose as their main model in the organization `space_id` belongs to, opened.
  async fn organization_model(&self, client: &impl GenericClient, user_id: Uuid, space_id: Uuid) -> Result<Option<Resolved>> {
    let Some(row) = GetSpaceOrganizationModel::builder()
      .space_id(space_id)
      .user_id(user_id)
      .build()
      .query_opt(client)
      .await?
    else {
      return Ok(None);
    };
    let key = self.open_shared(row.organization_id, row.id, row.secret).await?;
    Ok(Some(Resolved {
      connection: Connection {
        id: None,
        provider: row.provider,
        base_url: row.base_url,
        credential: Credential::ApiKey(key),
        settings: ModelConnectionSettings::default(),
      },
      model_id: row.model_id,
      thinking: None,
    }))
  }

  /// `key`, sealed for the organization connection `id` of `organization_id` under the organization's keyring.
  async fn seal_shared(&self, organization_id: Uuid, id: Uuid, key: SecretString) -> Result<Vec<u8>> {
    let row = SharedRow::new(organization_id, id);
    Ok(self.cipher.seal(&row.secret(), &JsonEncoded::new(SharedSecret { key })).await?)
  }

  /// The key `sealed` holds for the organization connection `id` of `organization_id`.
  async fn open_shared(&self, organization_id: Uuid, id: Uuid, sealed: Vec<u8>) -> Result<SecretString> {
    let opened: JsonEncoded<SharedSecret> = self.cipher.open(&SharedRow::new(organization_id, id).secret(), sealed).await?;
    Ok(opened.0.key)
  }

  /// The caller's user id and whether they manage `organization_id`: an owner or admin. Not found when they do not belong to it.
  async fn organization_member(&self, client: &impl GenericClient, caller: &Identity, organization_id: Uuid) -> Result<(Uuid, bool)> {
    let row = GetOrganizationMember::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .organization_id(organization_id)
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok((row.user_id, matches!(row.role.as_str(), "owner" | "admin")))
  }

  /// An organization's shared connections and the one the caller runs as their main model in its spaces.
  ///
  /// # Errors
  /// Returns not found when the caller does not belong to the organization, or a database error.
  pub async fn organization_models(&self, caller: &Identity, organization_id: &str) -> Result<OrganizationModels> {
    let organization_id: Uuid = organization_id.named()?;
    let client = self.pool.get().await?;
    let (user_id, can_manage) = self.organization_member(&client, caller, organization_id).await?;
    let connections = ListOrganizationModelConnections::builder()
      .organization_id(organization_id)
      .build()
      .query_many(&client)
      .await?
      .into_iter()
      .map(|row| OrganizationConnection {
        id: row.id.to_string(),
        label: row.label,
      })
      .collect();
    let selected_id = GetOrganizationModelChoice::builder()
      .organization_id(organization_id)
      .user_id(user_id)
      .build()
      .query_opt(&client)
      .await?
      .map(|row| row.connection_id.to_string());
    Ok(OrganizationModels {
      connections,
      selected_id,
      can_manage,
    })
  }

  /// Share a connection with an organization's members; only its owners and admins may. The engine has checked the provider.
  ///
  /// # Errors
  /// Returns not found when the caller does not belong to the organization, forbidden when they do not manage it, a cipher error, or
  /// a database error.
  pub(crate) async fn add_organization_model(&self, caller: &Identity, organization_id: &str, request: AddOrganizationModel) -> Result<()> {
    let organization_id: Uuid = organization_id.named()?;
    let client = self.pool.get().await?;
    if !self.organization_member(&client, caller, organization_id).await?.1 {
      return Err(Error::Forbidden);
    }
    let id = Uuid::now_v7();
    let sealed = self.seal_shared(organization_id, id, SecretString::from(request.api_key)).await?;
    InsertOrganizationModelConnection::builder()
      .organization_id(organization_id)
      .id(id)
      .provider(&request.provider)
      .model_id(&request.model_id)
      .label(&request.label)
      .base_url(request.base_url.as_deref())
      .secret(&sealed)
      .build()
      .query_one(&client)
      .await?;
    Ok(())
  }

  /// Stop sharing an organization connection; only its owners and admins may. Removing one that is gone changes nothing.
  ///
  /// # Errors
  /// Returns not found when the caller does not belong to the organization, forbidden when they do not manage it, or a database
  /// error.
  pub async fn remove_organization_model(&self, caller: &Identity, organization_id: &str, id: &str) -> Result<()> {
    let organization_id: Uuid = organization_id.named()?;
    let id: Uuid = id.named()?;
    let client = self.pool.get().await?;
    if !self.organization_member(&client, caller, organization_id).await?.1 {
      return Err(Error::Forbidden);
    }
    DeleteOrganizationModelConnection::builder()
      .organization_id(organization_id)
      .id(id)
      .build()
      .query_many(&client)
      .await?;
    Ok(())
  }

  /// Make the caller run an organization connection as their main model in its spaces, or their own main model again with `None`.
  ///
  /// # Errors
  /// Returns not found when the caller does not belong to the organization, an invalid relationship for a connection the
  /// organization does not share, or a database error.
  pub async fn select_organization_model(&self, caller: &Identity, organization_id: &str, id: Option<&str>) -> Result<()> {
    let organization_id: Uuid = organization_id.named()?;
    let client = self.pool.get().await?;
    let (user_id, _) = self.organization_member(&client, caller, organization_id).await?;
    let Some(id) = id else {
      DeleteOrganizationModelChoice::builder()
        .organization_id(organization_id)
        .user_id(user_id)
        .build()
        .query_many(&client)
        .await?;
      return Ok(());
    };
    let connection_id: Uuid = id.related()?;
    let shared = ListOrganizationModelConnections::builder()
      .organization_id(organization_id)
      .build()
      .query_many(&client)
      .await?;
    if !shared.iter().any(|row| row.id == connection_id) {
      return Err(Error::InvalidRelationship);
    }
    UpsertOrganizationModelChoice::builder()
      .organization_id(organization_id)
      .user_id(user_id)
      .connection_id(connection_id)
      .build()
      .query_one(&client)
      .await?;
    Ok(())
  }

  /// The caller's media model choices, by kind: the connection and the model.
  pub(crate) async fn media_choices(&self, caller: &Identity) -> Result<Vec<(String, MediaSelection)>> {
    let client = self.pool.get().await?;
    let user_id = self.user_id(&client, caller).await?;
    Ok(
      ListMediaModelChoices::builder()
        .user_id(user_id)
        .build()
        .query_many(&client)
        .await?
        .into_iter()
        .map(|row| {
          (
            row.kind,
            MediaSelection {
              credential_id: row.credential_id.to_string(),
              model_id: row.model_id,
            },
          )
        })
        .collect(),
    )
  }

  /// Choose the model the caller makes `kind` of media with; the engine has checked that the connection makes it.
  pub(crate) async fn save_media(&self, caller: &Identity, kind: MediaKind, selection: &MediaSelection) -> Result<()> {
    let credential_id: Uuid = selection.credential_id.related()?;
    let client = self.pool.get().await?;
    let user_id = self.user_id(&client, caller).await?;
    UpsertMediaModelChoice::builder()
      .user_id(user_id)
      .kind(kind.as_ref())
      .credential_id(credential_id)
      .model_id(&selection.model_id)
      .build()
      .query_one(&client)
      .await?;
    Ok(())
  }

  /// Seal again, under its user keyring's active data key version, every connection secret sealed under another. Answers how many
  /// secrets were sealed again.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a secret does not open or seal.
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
        let Some(sealed) = self.cipher.reseal::<SealedSecret>(&stored.secret(), row.secret.clone()).await? else {
          continue;
        };
        // A secret saved since it was read was sealed by its writer under the active version already.
        let replaced = ResealModelCredential::builder()
          .secret(&sealed)
          .user_id(row.user_id)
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

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::{Database, Person, say, share, sign_in, sign_in_with_model, uuid};
  use bot_runtime::{Host, ModelPin, PersonId, Session, Settings, Work};
  use bot_runtime_testsupport::Recorded;
  use pairidaeza_cipher::sealed_key_id;
  use protocol::{DeploymentModelUpdate, SignInProvider};
  use test_context::test_context;

  fn shared_model(api_key: &str) -> AddOrganizationModel {
    AddOrganizationModel {
      label: "Team model".into(),
      provider: "openai".into(),
      model_id: "gpt-team".into(),
      base_url: None,
      api_key: api_key.into(),
    }
  }

  /// The model a run of a bot without a model of its own starts on for `user_id` in `space_id`; `None` when nothing can start.
  async fn starts_on(database: &Database, user_id: &str, space_id: &str) -> Option<Resolved> {
    let client = database.pool.get().await.expect("connection");
    let start = database
      .engine
      .credentials
      .start(&client, uuid(user_id), uuid(space_id), &BotDefinition::default(), None)
      .await
      .expect("start");
    match start {
      Start::Ready { model, .. } => Some(*model),
      Start::Refused(_) => None,
    }
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_paused_turn_resumes_on_the_backup_it_moved_to_only_while_that_connection_is_there(database: &mut Database) {
    let ada = sign_in_with_model(database, "ada").await;
    let provider = Recorded::uncalled().provider;
    let client = database.pool.get().await.expect("connection");
    let mut starts = Vec::new();
    for connection in ["019b0a00-0000-7000-8000-000000000301", "019b0a00-0000-7000-8000-0000000003ff"] {
      let held = HeldModel::Resumed {
        pin: ModelPin {
          provider: provider.clone(),
          model: "backup-model".into(),
          thinking: Some(ThinkingLevel::Low),
        },
        connection: Some(ConnectionId::from(uuid(connection))),
      };
      let start = database
        .engine
        .credentials
        .start(
          &client,
          uuid(&ada.user_id),
          uuid(&ada.space_id),
          &BotDefinition::default(),
          Some(&held),
        )
        .await
        .expect("start");
      starts.push(start);
    }

    let [kept, lost] = <[Start; 2]>::try_from(starts).expect("two starts");
    let Start::Ready { model, held, .. } = kept else {
      panic!("the backup's connection is there: {kept:?}");
    };
    assert_eq!(
      (model.model_id.as_str(), model.thinking, held),
      ("backup-model", Some(ThinkingLevel::Low), false)
    );
    assert_eq!(model.connection.id, Some(uuid("019b0a00-0000-7000-8000-000000000301")));
    assert!(matches!(lost, Start::Refused(RunFailure::PausedModelLost)));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn an_organization_model_a_member_chose_runs_first_in_the_organizations_spaces_only(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    share(database, &ada, &bob).await;
    let engine = &database.engine;

    let refused = engine
      .add_organization_model(&bob.identity, &ada.organization_id, shared_model("sk-member-key"))
      .await;
    engine
      .add_organization_model(&ada.identity, &ada.organization_id, shared_model("sk-team-key"))
      .await
      .expect("add");
    let listed = engine
      .credentials
      .organization_models(&bob.identity, &ada.organization_id)
      .await
      .expect("list");
    let id = listed.connections[0].id.clone();
    engine
      .credentials
      .select_organization_model(&bob.identity, &ada.organization_id, Some(&id))
      .await
      .expect("select");
    let shared = starts_on(database, &bob.user_id, &ada.space_id).await;
    let own = starts_on(database, &bob.user_id, &bob.space_id).await;

    assert!(matches!(refused, Err(Error::Forbidden)));
    assert!(!listed.can_manage);
    let first = shared.expect("the organization model starts");
    assert_eq!(
      (first.connection.provider.as_str(), first.model_id.as_str()),
      ("openai", "gpt-team")
    );
    assert!(matches!(&first.connection.credential, Credential::ApiKey(key) if key.expose_secret() == "sk-team-key"));
    assert!(own.is_none(), "bob's own space runs no organization model");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn the_deployment_model_an_admin_sets_runs_for_people_without_a_main_model(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    let engine = &database.engine;
    let admins = Admins::new([" ADA@example.com "]);
    let set = |api_key: Option<&str>| DeploymentModelUpdate {
      provider: Some("openai".into()),
      model_id: Some("chat-latest".into()),
      api_key: api_key.map(str::to_owned),
    };

    let refused = engine.update_deployment_model(&bob.identity, &admins, set(Some("sk-bob"))).await;
    let keyless = engine.update_deployment_model(&ada.identity, &admins, set(None)).await;
    let saved = engine
      .update_deployment_model(&ada.identity, &admins, set(Some("sk-deployment")))
      .await
      .expect("save");
    let kept = engine
      .update_deployment_model(&ada.identity, &admins, set(None))
      .await
      .expect("keep the key");
    let resolved = starts_on(database, &bob.user_id, &bob.space_id).await;

    assert!(matches!(refused, Err(Error::Forbidden)));
    assert!(matches!(keyless, Err(Error::MissingKey)));
    assert_eq!((saved.provider.as_deref(), saved.key_saved), (Some("openai"), true));
    assert_eq!(kept, saved);
    let first = resolved.expect("the deployment model starts");
    assert_eq!(
      (first.connection.provider.as_str(), first.model_id.as_str()),
      ("openai", "chat-latest")
    );
    assert!(matches!(&first.connection.credential, Credential::ApiKey(key) if key.expose_secret() == "sk-deployment"));

    let cleared = engine
      .update_deployment_model(
        &ada.identity,
        &admins,
        DeploymentModelUpdate {
          provider: None,
          model_id: None,
          api_key: None,
        },
      )
      .await
      .expect("clear");
    assert_eq!((cleared.provider, cleared.key_saved), (None, false));
    let after = starts_on(database, &bob.user_id, &bob.space_id).await;
    assert!(after.is_none());
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_media_model_is_one_a_connection_makes(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let engine = &database.engine;
    let saved = serde_json::from_value(serde_json::json!({ "provider": "openai", "apiKey": "sk-openai" })).expect("request");
    engine
      .save_connection(&ada.identity, "019b0a00-0000-7000-8000-000000000901", saved)
      .await
      .expect("save");
    let offered = engine.media_models(&ada.identity).await.expect("media");
    let choice = |model_id: &str| MediaSelection {
      credential_id: "019b0a00-0000-7000-8000-000000000901".into(),
      model_id: model_id.into(),
    };

    let unknown = engine
      .save_media(&ada.identity, MediaKind::Image, choice("not-an-image-model"))
      .await;
    let chosen = engine
      .save_media(&ada.identity, MediaKind::Image, choice("gpt-image-2"))
      .await
      .expect("choose");

    assert!(offered.image.options.iter().any(|option| option.model_id == "gpt-image-2"));
    assert!(offered.video.options.is_empty());
    assert!(matches!(unknown, Err(Error::InvalidRelationship)));
    assert_eq!(chosen.image.selected, Some(choice("gpt-image-2")));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn an_openrouter_connection_offers_the_image_and_video_models_openrouter_lists(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let engine = &database.engine;
    let saved = serde_json::from_value(serde_json::json!({ "provider": "openrouter", "apiKey": "sk-or-unused" })).expect("request");
    engine
      .save_connection(&ada.identity, "019b0a00-0000-7000-8000-000000000902", saved)
      .await
      .expect("save");

    let offered = engine.media_models(&ada.identity).await.expect("media");

    // OpenRouter's catalog is public, so the key is not used; its models carry their names.
    for view in [&offered.image, &offered.video] {
      assert!(!view.options.is_empty());
      assert!(
        view
          .options
          .iter()
          .all(|option| option.provider == "openrouter" && !option.label.is_empty())
      );
    }
    assert!(offered.image.options.iter().any(|option| option.label != option.model_id));
  }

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
    let access = database.engine.credentials.access(&person.identity, id).await?;
    Ok(access.api_key.expose_secret().to_owned())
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
  async fn saving_without_a_key_keeps_the_key_and_seals_the_new_settings(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, OPENAI_1, "sk-kept").await;
    let settings = ModelConnectionSettings {
      model_id: Some("gpt-kept".into()),
      ..ModelConnectionSettings::default()
    };
    let changed = SaveModelCredential {
      label: "Work".into(),
      api_key: None,
      settings: settings.clone(),
      ..request("unused")
    };
    database
      .engine
      .credentials
      .save(&ada.identity, OPENAI_1, changed)
      .await
      .expect("save without a key");

    let connections = database.engine.credentials.connections(&ada.identity).await.expect("connections");
    assert_eq!(opened(database, &ada, OPENAI_1).await.expect("open"), "sk-kept");
    assert_eq!(
      connections
        .iter()
        .map(|connection| (connection.label.as_str(), &connection.settings))
        .collect::<Vec<_>>(),
      [(
        "Work",
        &ModelConnectionSettings {
          auth_kind: Some(ModelAuthKind::ApiKey),
          ..settings
        }
      )]
    );
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn saving_a_new_connection_without_a_key_is_refused(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let keyless = SaveModelCredential {
      api_key: None,
      ..request("unused")
    };

    let saved = database.engine.credentials.save(&ada.identity, OPENAI_1, keyless).await;

    assert!(matches!(saved, Err(Error::MissingKey)));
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
        "UPDATE model_credentials SET secret = (SELECT secret FROM model_credentials WHERE user_id = $1) WHERE user_id = $2",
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
  async fn resealing_after_a_rotation_moves_secrets_to_the_active_version(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, OPENAI_1, "sk-old").await;
    database.engine.keys.rotate().await.expect("rotate");
    save(database, &ada, OPENAI_2, "sk-new").await;

    database.engine.credentials.reseal().await.expect("reseal");

    let client = database.pool.get().await.expect("connection");
    let versions: Vec<u32> = client
      .query("SELECT secret FROM model_credentials ORDER BY id", &[])
      .await
      .expect("sealed secrets")
      .iter()
      .map(|row| sealed_key_id(&row.get::<_, Vec<u8>>(0)).expect("sealed"))
      .collect();
    assert_eq!(
      versions[0], versions[1],
      "the old secret is sealed under the version new secrets use"
    );
  }

  /// The connection the sign-in tests sign in.
  const SUBSCRIPTION: &str = "019b0a00-0000-7000-8000-000000000403";

  /// Signs `person`'s connection [`SUBSCRIPTION`] in to `provider` with the sign-in `credential`.
  async fn sign_in_to(database: &Database, person: &Person, provider: SignInProvider, credential: &str) {
    let start = StartModelSignIn {
      provider,
      credential_id: SUBSCRIPTION.into(),
      label: "Subscription".into(),
      mode: None,
    };
    database
      .engine
      .credentials
      .save_sign_in(&person.identity, &start, SecretString::from(credential))
      .await
      .expect("save sign-in");
  }

  /// The person and connection the host's sign-in store names.
  fn held(person: &Person) -> (PersonId, ConnectionId) {
    (PersonId::from(uuid(&person.user_id)), ConnectionId::from(uuid(SUBSCRIPTION)))
  }

  /// The sign-in of `person`'s connection, as a run reads it.
  async fn read_sign_in(database: &Database, person: &Person) -> Option<String> {
    let (person, connection) = held(person);
    let session = database.engine.host.session().await.expect("session");
    let credential = session.sign_in(&person, &connection).await.expect("sign-in");
    credential.map(|credential| credential.expose_secret().to_owned())
  }

  /// Makes [`SUBSCRIPTION`] `person`'s main model on `provider`, says hello to their default bot and runs the run that starts:
  /// answers whether a run ran, and the stored status and failure kind of the run.
  async fn run_on_subscription(database: &Database, person: &Person, provider: SignInProvider) -> (bool, String, Option<String>) {
    let main = ModelRolePatch {
      primary: Some(Some(ModelChoicePatch {
        provider: provider.as_ref().into(),
        model_id: "gpt-subscribed".into(),
        credential_id: Some(SUBSCRIPTION.into()),
        thinking_level: None,
      })),
      ..ModelRolePatch::default()
    };
    database
      .engine
      .credentials
      .save_role(&person.identity, ModelRole::Main, &main, None)
      .await
      .expect("save main model");
    let client = database.pool.get().await.expect("connection");
    let default_bot: Uuid = client
      .query_one("SELECT id FROM bots WHERE is_default", &[])
      .await
      .expect("default bot")
      .get(0);

    say(database, person, &default_bot.to_string(), "Hello").await;
    let ran = database.engine.runtime.run_due().await.expect("run");

    let run = client.query_one("SELECT status, error_kind FROM runs", &[]).await.expect("run");
    (ran, run.get(0), run.get(1))
  }

  /// How `person`'s connection lists: whether it has a key, its kind of credential and whether it must be signed in again.
  async fn listed_credential(database: &Database, person: &Person) -> (bool, Option<ModelAuthKind>, Option<bool>) {
    let connections = database
      .engine
      .credentials
      .connections(&person.identity)
      .await
      .expect("connections");
    let listed = connections.first().expect("the connection");
    (listed.has_key, listed.settings.auth_kind, listed.settings.reconnect_required)
  }

  /// How a connection whose sign-in must be made again lists.
  const RECONNECT_REQUIRED: (bool, Option<ModelAuthKind>, Option<bool>) = (false, Some(ModelAuthKind::Oauth), Some(true));

  #[test_context(Database)]
  #[tokio::test]
  async fn a_sign_in_replaces_a_key_keeps_the_settings_and_lists_without_a_key(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let settings = ModelConnectionSettings {
      model_id: Some("gpt-kept".into()),
      ..ModelConnectionSettings::default()
    };
    let keyed = SaveModelCredential {
      settings,
      ..request("sk-replaced")
    };
    database
      .engine
      .credentials
      .save(&ada.identity, SUBSCRIPTION, keyed)
      .await
      .expect("save key");
    sign_in_to(database, &ada, SignInProvider::Chatgpt, "signed-in").await;

    let connections = database.engine.credentials.connections(&ada.identity).await.expect("connections");
    let listed = connections.first().expect("the connection");
    assert_eq!(
      (
        listed.provider.as_str(),
        listed.label.as_str(),
        listed.has_key,
        listed.settings.auth_kind,
        listed.settings.model_id.as_deref()
      ),
      ("chatgpt", "Subscription", false, Some(ModelAuthKind::Oauth), Some("gpt-kept"))
    );
    assert_eq!(read_sign_in(database, &ada).await.as_deref(), Some("signed-in"));
    assert!(matches!(
      database.engine.credentials.access(&ada.identity, SUBSCRIPTION).await,
      Err(Error::NoKey)
    ));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_sign_in_refreshed_in_a_unit_of_work_reads_back_refreshed(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    sign_in_to(database, &ada, SignInProvider::Chatgpt, "first").await;
    let (person, connection) = held(&ada);
    let mut session = database.engine.host.session().await.expect("session");
    let work = session.begin().await.expect("work");

    let read = work.sign_in(&person, &connection).await.expect("read");
    work
      .keep_sign_in(&person, &connection, &SecretString::from("refreshed"))
      .await
      .expect("keep");
    work.commit().await.expect("commit");

    assert_eq!(read.map(|read| read.expose_secret().to_owned()).as_deref(), Some("first"));
    assert_eq!(read_sign_in(database, &ada).await.as_deref(), Some("refreshed"));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_lost_sign_in_must_be_made_again_and_fails_its_runs_as_needing_a_sign_in(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    sign_in_to(database, &ada, SignInProvider::Chatgpt, "spent").await;
    let (person, connection) = held(&ada);
    let session = database.engine.host.session().await.expect("session");
    session.lose_sign_in(&person, &connection).await.expect("lose");
    drop(session);

    let run = run_on_subscription(database, &ada, SignInProvider::Chatgpt).await;

    assert_eq!(listed_credential(database, &ada).await, RECONNECT_REQUIRED);
    assert_eq!(read_sign_in(database, &ada).await, None);
    assert_eq!(run, (true, "failed".to_owned(), Some("sign_in".to_owned())));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_sign_in_lost_during_a_run_fails_that_run_as_needing_a_sign_in(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    // ChatGPT's record of a sign-in whose access token (a JWT naming no claim) expired and which holds no refresh token: Rig cannot
    // renew it without the person, and finds that out without reaching the provider.
    let unsigned_jwt = "eyJhbGciOiJub25lIn0.e30.";
    let expired = serde_json::json!({ "access_token": unsigned_jwt, "expires_at": 1 });
    sign_in_to(database, &ada, SignInProvider::Chatgpt, &expired.to_string()).await;

    let run = run_on_subscription(database, &ada, SignInProvider::Chatgpt).await;

    assert_eq!(listed_credential(database, &ada).await, RECONNECT_REQUIRED);
    assert_eq!(read_sign_in(database, &ada).await, None);
    assert_eq!(run, (true, "failed".to_owned(), Some("sign_in".to_owned())));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_claude_sign_in_saves_an_anthropic_connection_and_is_lost_when_it_expired_without_a_refresh_token(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    // A Claude record whose access token expired and which holds no refresh token: it cannot be renewed without the person, and
    // the runtime finds that out without reaching the provider.
    let expired = serde_json::json!({ "access": "sk-ant-oat01-expired", "expires_at": 1 });
    sign_in_to(database, &ada, SignInProvider::Claude, &expired.to_string()).await;
    let connections = database.engine.credentials.connections(&ada.identity).await.expect("connections");
    let saved = connections
      .first()
      .map(|listed| (listed.provider.clone(), listed.settings.auth_kind));

    let run = run_on_subscription(database, &ada, SignInProvider::Claude).await;

    assert_eq!(saved, Some(("anthropic".to_owned(), Some(ModelAuthKind::Oauth))));
    assert_eq!(listed_credential(database, &ada).await, RECONNECT_REQUIRED);
    assert_eq!(read_sign_in(database, &ada).await, None);
    assert_eq!(run, (true, "failed".to_owned(), Some("sign_in".to_owned())));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn resealing_after_a_rotation_keeps_a_sign_in(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    sign_in_to(database, &ada, SignInProvider::Chatgpt, "kept").await;
    database.engine.keys.rotate().await.expect("rotate");
    save(database, &ada, OPENAI_2, "sk-new").await;

    database.engine.credentials.reseal().await.expect("reseal");

    let client = database.pool.get().await.expect("connection");
    let versions: Vec<u32> = client
      .query("SELECT secret FROM model_credentials ORDER BY id", &[])
      .await
      .expect("sealed secrets")
      .iter()
      .map(|row| sealed_key_id(&row.get::<_, Vec<u8>>(0)).expect("sealed"))
      .collect();
    assert_eq!(versions[0], versions[1], "the sign-in is sealed under the version new secrets use");
    assert_eq!(read_sign_in(database, &ada).await.as_deref(), Some("kept"));
  }
}
