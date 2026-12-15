//! The engine: the tenancy, bots, transcripts, runs, credentials and key management services, the bot runtime it hosts, and the
//! operations whose effects cross them.
//!
//! Each service owns its own rows and rules, and none calls another. The bot runtime owns every rule of bot conversations and runs,
//! over the engine's data. Whatever a change of the engine's settings must cause in the runtime happens here, in one unit of work on
//! the host: a default space starts with the default bot and its conversation, a new bot starts a conversation, and a deleted bot
//! takes its conversation and its place in groups with it.

use bot_runtime::{Bot, BotId, Host, PendingSignIn, ProviderAccess, Runtime, Session, SignIn, SpaceId, Work};
use deadpool_postgres::{Pool, Transaction};
use futures_util::FutureExt;
use pairidaeza_cipher::ContentCipher;
use pairidaeza_search::SearchIndex;
use pairidaezad_storage::Listener;
use protocol::{
  AddOrganizationModel, BotDefinition, Create, CreateBot, DeploymentModelOption, DeploymentModelProvider, DeploymentModelSettings,
  DeploymentModelUpdate, JoinedOrganization, ListedModel, MediaKind, MediaModels, MediaOption, MediaSelection, MediaView, ModelCatalog,
  ModelConnectionView, Organization, ProbeModels, ProviderAuth, SaveModelCredential, StartModelSignIn, StoredBot, User,
};
use reqwest::Client;
use secrecy::SecretString;
use serde_json::json;
use uuid::Uuid;

use crate::{
  Accounts, Admins, Approvals, Bots, Credentials, Error, Identity, KeyManagement, Memory, Organizations, Result, Runs, Spaces, Tenancy,
  Transcripts, Usage, Vault, Voice,
  credentials::OPENAI_COMPATIBLE,
  host::{Postgres, PostgresHost, PostgresStore},
  ids::Named,
  models::ModelListings,
  organizations::{AuditEntry, record},
  tenancy::DefaultSpace,
};

/// The name of the space someone gets when they join an organization.
const OWN_SPACE_NAME: &str = "Personal";

/// The application's services over one database, cipher and search index, and the bot runtime `R` they host.
#[derive(Clone, Debug)]
pub struct Engine<R> {
  /// Users, organizations and spaces.
  pub tenancy: Tenancy,
  /// The bots of each space.
  pub bots: Bots,
  /// Each person's own state of their chats, and the search of a space's messages.
  pub transcripts: Transcripts,
  /// Each user's model API keys, sealed under the user's keyring.
  pub credentials: Credentials,
  /// The keyrings that seal each space's content and each user's credentials.
  pub keys: KeyManagement,
  /// The sealed task prompts of each space.
  pub runs: Runs,
  /// Each person's own name, preferences, trusted sites, API keys, MCP clients and export tokens.
  pub accounts: Accounts,
  /// Each person's approval mode and rules, in their account and the spaces that have their own, and their spending limit.
  pub approvals: Approvals,
  /// Each person's vault items, in their account's vault and the spaces that have their own, sealed under their keyring or the space's.
  pub vault: Vault,
  /// Each space's shared memory documents and each person's memory provider connection.
  pub memory: Memory,
  /// Each person's voice connections and the choices of each copy of their voice.
  pub voice: Voice,
  /// Each organization's members, invitations, allowed domains, activity log and shared logins.
  pub organizations: Organizations,
  /// Each space's members, invite links and policy.
  pub spaces: Spaces,
  /// Each person's own usage of models, from the calls their runs recorded.
  pub usage: Usage,
  pub(crate) runtime: R,
  pub(crate) host: PostgresHost,
  /// Each connection's listing of its provider's models, kept a while.
  pub(crate) listings: ModelListings,
}

impl<R: Runtime<Host = PostgresHost>> Engine<R> {
  /// The services over the database behind `pool`, sealing content with `cipher`, indexing messages with `index` and hearing of new
  /// events through `listener`, and the bot runtime `runtime` builds over them, without accessing any of them.
  pub fn new(pool: Pool, cipher: ContentCipher, index: SearchIndex, listener: Listener, runtime: impl FnOnce(PostgresHost) -> R) -> Self {
    let host = PostgresHost::new(Postgres::new(pool.clone(), cipher.clone(), index.clone()), listener);
    Self {
      tenancy: Tenancy::new(pool.clone()),
      bots: Bots::new(pool.clone()),
      transcripts: Transcripts::new(pool.clone(), cipher.clone(), index),
      credentials: Credentials::new(pool.clone(), cipher.clone()),
      keys: KeyManagement::new(pool.clone(), cipher.clone()),
      accounts: Accounts::new(pool.clone()),
      approvals: Approvals::new(pool.clone()),
      vault: Vault::new(pool.clone(), cipher.clone()),
      memory: Memory::new(pool.clone(), cipher.clone()),
      voice: Voice::new(pool.clone(), cipher.clone(), Client::new()),
      organizations: Organizations::new(pool.clone(), cipher.clone()),
      spaces: Spaces::new(pool.clone()),
      usage: Usage::new(pool.clone()),
      runs: Runs::new(pool, cipher),
      runtime: runtime(host.clone()),
      host,
      listings: ModelListings::default(),
    }
  }

  /// Record a verified identity and give it, on first sight, a personal organization whose default space holds the default bot.
  /// Answers the user's id.
  ///
  /// Idempotent: later calls refresh the stored userinfo profile and create nothing else.
  ///
  /// # Errors
  /// Returns a database or serialization error.
  pub async fn sign_in(&self, identity: &Identity, profile: &User) -> Result<Uuid> {
    let mut session = self.host.session().await?;
    let mut work = session.begin().await?;
    let user_id = self.tenancy.upsert_user(work.client(), identity, profile).await?;
    if let Some(space) = self
      .tenancy
      .found_personal_organization(work.client(), user_id, &profile.name)
      .await?
    {
      self.seed_default_space(&mut work, &space, user_id).await?;
    }
    work.commit().await?;
    Ok(user_id)
  }

  /// Create an organization the caller owns, with its default space and that space's default bot.
  ///
  /// # Errors
  /// Returns a missing user, database or serialization error.
  pub async fn create_organization(&self, identity: &Identity, request: Create) -> Result<Organization> {
    let mut session = self.host.session().await?;
    let user_id = self.tenancy.user_id(session.client(), identity).await?;
    let mut work = session.begin().await?;
    let space = self.tenancy.found_team_organization(work.client(), user_id, &request.name).await?;
    self.seed_default_space(&mut work, &space, user_id).await?;
    record(
      work.client(),
      AuditEntry {
        organization_id: space.organization_id,
        actor_id: user_id,
        action: "organization.created",
        target_type: "organization",
        target_id: space.organization_id.to_string(),
        target_label: Some(&request.name),
        metadata: json!({}),
      },
    )
    .await?;
    work.commit().await?;
    self.tenancy.organization(session.client(), user_id, space.organization_id).await
  }

  /// Joins the organization an invitation's `token` is for, as a member with a space of their own to land in: claiming the invitation, the membership and the space commit together.
  ///
  /// # Errors
  /// Returns an invitation, address, domain or already-member error, or a database error.
  pub async fn accept_invitation(&self, caller: &Identity, token: &str) -> Result<JoinedOrganization> {
    let mut session = self.host.session().await?;
    let work = session.begin().await?;
    let joined = self.organizations.join(work.client(), caller, token).await?;
    let space_id = self
      .tenancy
      .insert_space(work.client(), joined.organization_id, joined.user_id, OWN_SPACE_NAME, false)
      .await?;
    record(
      work.client(),
      AuditEntry {
        organization_id: joined.organization_id,
        actor_id: joined.user_id,
        action: "organization.member.joined",
        target_type: "invitation",
        target_id: joined.invitation_id.to_string(),
        target_label: None,
        metadata: json!({}),
      },
    )
    .await?;
    work.commit().await?;
    Ok(JoinedOrganization {
      organization_id: joined.organization_id.to_string(),
      space_id: space_id.to_string(),
    })
  }

  /// Store the caller's model connection `id`, refusing a provider the bot runtime does not serve.
  ///
  /// # Errors
  /// Returns an unsupported-provider error, a missing-key error for a new connection without a key, or the errors of saving.
  pub async fn save_connection(&self, caller: &Identity, id: &str, request: SaveModelCredential) -> Result<()> {
    if !self.runtime.serves(&request.provider) {
      return Err(Error::UnsupportedProvider {
        provider: request.provider,
      });
    }
    self.credentials.save(caller, id, request).await
  }

  /// The models the provider of the caller's connection `id` lists with its key, each with what the runtime's catalog knows of it.
  ///
  /// # Errors
  /// Returns not found for a connection that is not the caller's, an unsupported-provider error, a listing error when the provider
  /// does not list them, or the errors of opening the connection.
  pub async fn connection_models(&self, caller: &Identity, id: &str) -> Result<Vec<ListedModel>> {
    let access = self.credentials.access(caller, id).await?;
    Ok(self.runtime.models(&access).await?)
  }

  /// The providers the bot runtime calls models of or people sign in to, in the order the Models page offers them, and the hosted
  /// OpenAI-compatible endpoints the server knows.
  ///
  /// # Panics
  /// Never: the catalog is checked by its test.
  pub fn model_catalog(&self) -> ModelCatalog {
    #[expect(clippy::expect_used, reason = "the compiled-in catalog is checked by its test")]
    let mut catalog: ModelCatalog = serde_json::from_str(include_str!("catalog.json")).expect("the model catalog parses");
    catalog
      .providers
      .retain(|provider| provider.sign_in.is_some() || self.runtime.serves(&provider.id));
    catalog
  }

  /// The models the provider `probe` names lists, an OpenAI-compatible endpoint when it names none, with the key given, else the key
  /// of the caller's connection named, else none.
  ///
  /// # Errors
  /// Returns not found for a named connection that is not the caller's, a no-key error for a signed-in one, an unsupported provider
  /// for one the runtime does not serve, or a listing error when the provider does not list them.
  pub async fn probe_models(&self, caller: &Identity, probe: ProbeModels) -> Result<Vec<ListedModel>> {
    let api_key = match (probe.api_key.filter(|key| !key.trim().is_empty()), &probe.credential_id) {
      (Some(key), _) => SecretString::from(key),
      (None, Some(id)) => self.credentials.access(caller, id).await?.api_key,
      (None, None) => SecretString::from(String::new()),
    };
    let access = ProviderAccess {
      provider: probe.provider.unwrap_or_else(|| OPENAI_COMPATIBLE.to_owned()),
      base_url: probe.base_url,
      api_key,
    };
    Ok(self.runtime.models(&access).await?)
  }

  /// The models the caller's key connections make each kind of media with, as the runtime offers them by provider, and the one
  /// chosen of each while its connection still makes it.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, a cipher error when a secret does not open, a database error, or a
  /// listing error when a provider that publishes its media models does not answer.
  pub async fn media_models(&self, caller: &Identity) -> Result<MediaModels> {
    let connections = self.credentials.connections(caller).await?;
    let chosen = self.credentials.media_choices(caller).await?;
    Ok(MediaModels {
      image: self.media_view(&connections, &chosen, MediaKind::Image).await?,
      video: self.media_view(&connections, &chosen, MediaKind::Video).await?,
    })
  }

  /// The models the key connections of `connections` make `kind` of media with, and the one of `chosen` while one of them makes it.
  async fn media_view(
    &self,
    connections: &[ModelConnectionView],
    chosen: &[(String, MediaSelection)],
    kind: MediaKind,
  ) -> Result<MediaView> {
    let mut options = Vec::new();
    for connection in connections.iter().filter(|connection| connection.has_key) {
      for model in self.runtime.media_models(&connection.provider, kind).await? {
        options.push(MediaOption {
          provider: connection.provider.clone(),
          label: model.name,
          model_id: model.id,
          credential_id: connection.id.clone(),
          connection_label: connection.label.clone(),
        });
      }
    }
    let selected = chosen
      .iter()
      .find(|(stored, selection)| {
        stored == kind.as_ref()
          && options
            .iter()
            .any(|option| option.credential_id == selection.credential_id && option.model_id == selection.model_id)
      })
      .map(|(_, selection)| selection.clone());
    Ok(MediaView { options, selected })
  }

  /// Choose the model the caller makes `kind` of media with, one of the options [`Self::media_models`] offers; answers the media
  /// models after.
  ///
  /// # Errors
  /// Returns an invalid relationship for a model none of the caller's connections makes, or the errors of reading and saving.
  pub async fn save_media(&self, caller: &Identity, kind: MediaKind, selection: MediaSelection) -> Result<MediaModels> {
    let current = self.media_models(caller).await?;
    let offered = match kind {
      MediaKind::Image => &current.image,
      MediaKind::Video => &current.video,
    };
    if !offered
      .options
      .iter()
      .any(|option| option.credential_id == selection.credential_id && option.model_id == selection.model_id)
    {
      return Err(Error::InvalidRelationship);
    }
    self.credentials.save_media(caller, kind, &selection).await?;
    self.media_models(caller).await
  }

  /// Share a connection with an organization's members, refusing a provider the bot runtime does not serve.
  ///
  /// # Errors
  /// Returns an unsupported-provider error, or the errors of [`Credentials::add_organization_model`].
  pub async fn add_organization_model(&self, caller: &Identity, organization_id: &str, request: AddOrganizationModel) -> Result<()> {
    if !self.runtime.serves(&request.provider) {
      return Err(Error::UnsupportedProvider {
        provider: request.provider,
      });
    }
    self.credentials.add_organization_model(caller, organization_id, request).await
  }

  /// The providers an admin connects the deployment's default model to with a key, each with the model the catalog recommends
  ///: those the runtime serves with a key alone.
  fn deployment_providers(&self) -> Vec<DeploymentModelProvider> {
    self
      .model_catalog()
      .providers
      .into_iter()
      .filter(|provider| {
        provider.auth != Some(ProviderAuth::Oauth)
          && provider.sign_in.is_none()
          && provider.routing_fields.is_none()
          && provider.id != OPENAI_COMPATIBLE
          && !provider.model.is_empty()
      })
      .map(|provider| DeploymentModelProvider {
        // shortcut: one model per provider, the catalog's recommended one; list more once the catalog carries them.
        models: vec![DeploymentModelOption {
          id: provider.model,
          label: provider.label,
        }],
        id: provider.id,
        name: provider.name,
      })
      .collect()
  }

  /// The deployment's default model as an admin sees it, with the providers they can choose; a default whose provider is no longer
  /// offered shows as none, its key still saved so it can be removed.
  ///
  /// # Errors
  /// Returns forbidden for a caller who is not an admin, or a database error.
  pub async fn deployment_model(&self, caller: &Identity, admins: &Admins) -> Result<DeploymentModelSettings> {
    let saved = self.credentials.admin_deployment_choice(caller, admins).await?;
    let providers = self.deployment_providers();
    let active = saved
      .as_ref()
      .filter(|choice| providers.iter().any(|provider| provider.id == choice.provider));
    Ok(DeploymentModelSettings {
      provider: active.map(|choice| choice.provider.clone()),
      model_id: active.map(|choice| choice.model_id.clone()),
      key_saved: saved.is_some(),
      providers,
    })
  }

  /// Sets the model members without their own run on, with the key that pays for it, or removes it with a null provider. Runs read it when they start. Answers the settings after.
  ///
  /// # Errors
  /// Returns forbidden for a caller who is not an admin, an unsupported-provider error for a provider not offered, an invalid
  /// relationship for a model it does not run, a missing-key error, or the errors of saving.
  pub async fn update_deployment_model(
    &self,
    caller: &Identity,
    admins: &Admins,
    update: DeploymentModelUpdate,
  ) -> Result<DeploymentModelSettings> {
    match update.provider {
      None => self.credentials.clear_deployment_model(caller, admins).await?,
      Some(provider) => {
        let offered = self.deployment_providers();
        let Some(entry) = offered.iter().find(|entry| entry.id == provider) else {
          return Err(Error::UnsupportedProvider { provider });
        };
        let model_id = update.model_id.ok_or(Error::InvalidRelationship)?;
        if !entry.models.iter().any(|model| model.id == model_id) {
          return Err(Error::InvalidRelationship);
        }
        self
          .credentials
          .save_deployment_model(caller, admins, &provider, &model_id, update.api_key.map(SecretString::from))
          .await?;
      }
    }
    self.deployment_model(caller, admins).await
  }

  /// Starts signing a person in as `start` asks: answers the device code and where to enter it, with the rest of the sign-in, which
  /// [`Credentials::save_sign_in`] stores once it ends; or the provider's page, with what [`Self::finish_sign_in`] needs.
  ///
  /// # Errors
  /// Returns a sign-in error when the provider gives no code.
  pub async fn start_sign_in(&self, start: &StartModelSignIn) -> Result<SignIn> {
    Ok(self.runtime.sign_in(start.provider, start.mode()).await?)
  }

  /// Finishes the caller's browser sign-in `pending` with the value they `pasted`, and stores it as the connection `start` names.
  ///
  /// # Errors
  /// Returns a no-code or another-state error for a value the person must paste again, a sign-in error when the provider refused,
  /// or the errors of saving.
  pub async fn finish_sign_in(&self, caller: &Identity, start: &StartModelSignIn, pending: &PendingSignIn, pasted: &str) -> Result<()> {
    let credential = self.runtime.finish_sign_in(pending, pasted).await?;
    self.credentials.save_sign_in(caller, start, credential).await
  }

  /// Inserts a bot in a space the caller belongs to, with its own conversation; its parent must be in the same space. When a model is
  /// set up for the caller, the bot introduces itself in its conversation.
  ///
  /// # Errors
  /// Returns an invalid relationship, database, or serialization error.
  pub(crate) async fn insert_bot(&self, caller: &Identity, request: CreateBot) -> Result<StoredBot> {
    let mut session = self.host.session().await?;
    let mut work = session.begin().await?;
    let stored = self.bots.insert(work.client(), caller, request).await?;
    let bot = Bot {
      id: stored.id.named()?,
      parent_bot_id: stored.parent_bot_id.as_deref().map(Named::named).transpose()?,
      definition: stored.definition.clone(),
    };
    let space: SpaceId = stored.space_id.named()?;
    // Boxed: the compiler cannot yet prove a future over a unit of work is `Send` for every lifetime (rust-lang/rust#100013).
    self.runtime.start_bot(&mut work, Some(caller), &bot, &space).boxed().await?;
    work.commit().await?;
    Ok(stored)
  }

  /// Delete a bot, with its own conversation and its place in group chats; bots it created stay, without a parent, and a group its
  /// leaving would leave under two bots is deleted.
  ///
  /// # Errors
  /// Returns a default-bot, missing bot, or database error.
  pub async fn delete_bot(&self, caller: &Identity, id: &str) -> Result<()> {
    let bot: BotId = id.parse().map_err(Error::UnknownId)?;
    let mut session = self.host.session().await?;
    let mut work = session.begin().await?;
    self.runtime.end_bot(&mut work, &bot).boxed().await?;
    self.bots.delete(work.client(), caller, *bot.as_ref()).await?;
    work.commit().await?;
    Ok(())
  }

  /// Starts a default space off with the default bot and its conversation; the bot introduces itself to nobody.
  async fn seed_default_space(&self, work: &mut PostgresStore<Transaction<'_>>, space: &DefaultSpace, user_id: Uuid) -> Result<()> {
    let id = self
      .bots
      .insert_default(work.client(), space.organization_id, space.space_id, user_id)
      .await?;
    let bot = Bot {
      id: BotId::from(id),
      parent_bot_id: None,
      definition: BotDefinition::default(),
    };
    let space = SpaceId::from(space.space_id);
    Ok(self.runtime.start_bot(work, None, &bot, &space).boxed().await?)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::Database;
  use protocol::{OrganizationRole, SpaceRole};
  use test_context::test_context;

  fn owner(subject: &str) -> Identity {
    Identity {
      issuer: "issuer".into(),
      subject: subject.into(),
    }
  }

  fn profile(name: &str) -> User {
    serde_json::from_value(serde_json::json!({
      "id": "issuer|subject", "name": name, "email": format!("{name}@example.com"), "emailVerified": true
    }))
    .expect("profile")
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn concurrent_first_sign_ins_create_one_personal_organization(database: &mut Database) {
    let ada = owner("ada");
    let ada_profile = profile("Ada");
    let engine = &database.engine;
    let (a, b) = tokio::join!(engine.sign_in(&ada, &ada_profile), engine.sign_in(&ada, &ada_profile));
    let user_id = a.expect("first sign-in");
    assert_eq!(b.expect("second sign-in"), user_id);

    let mut later = profile("Ada L");
    later.picture = Some("https://example.com/ada.png".into());
    later.locale = Some("en".into());
    let again = engine.sign_in(&ada, &later).await.expect("later sign-in");
    assert_eq!(again, user_id);
    let client = database.pool.get().await.expect("connection");
    let stored = client
      .query_one("SELECT name, picture, locale FROM users WHERE id = $1", &[&user_id])
      .await
      .expect("stored profile");
    assert_eq!(stored.get::<_, String>(0), "Ada L");
    assert_eq!(stored.get::<_, Option<String>>(1).as_deref(), Some("https://example.com/ada.png"));
    assert_eq!(stored.get::<_, Option<String>>(2).as_deref(), Some("en"));

    let organizations = engine.tenancy.organizations(user_id).await.expect("organizations");
    assert_eq!(organizations.len(), 1);
    let organization = &organizations[0];
    assert_eq!(organization.name, "Ada");
    assert!(organization.is_personal);
    assert_eq!(organization.role, OrganizationRole::Owner);
    assert_eq!(organization.spaces.len(), 1);
    let space = &organization.spaces[0];
    assert_eq!(space.name, "Personal");
    assert!(space.is_default);
    assert_eq!(space.role, SpaceRole::Owner);
    let counts = client
      .query_one("SELECT (SELECT count(*) FROM bots), (SELECT count(*) FROM threads)", &[])
      .await
      .expect("counts");
    assert_eq!(
      (counts.get::<_, i64>(0), counts.get::<_, i64>(1)),
      (1, 1),
      "one default bot with its own conversation, however many sign-ins raced"
    );
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn the_catalog_offers_the_served_providers_and_the_subscriptions_people_sign_in_to(database: &mut Database) {
    let catalog = database.engine.model_catalog();
    let ids: Vec<&str> = catalog.providers.iter().map(|provider| provider.id.as_str()).collect();
    for id in ["chatgpt", "anthropic", "openai", "openai-compatible"] {
      assert!(ids.contains(&id), "{id} is not offered: {ids:?}");
    }
    assert!(
      catalog
        .providers
        .iter()
        .all(|provider| provider.sign_in.is_some() || database.engine.runtime.serves(&provider.id))
    );
    assert!(!catalog.presets.is_empty());
  }
}
