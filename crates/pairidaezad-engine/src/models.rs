//! Model choices as the engine checks them against the runtime's catalog and the person's connections before saving them, and the views that say which models each role may run and
//! whether the main model reads images.

use std::{
  collections::HashMap,
  hash::{DefaultHasher, Hash, Hasher},
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};

use bot_runtime::{Host, ModelPin, Runtime};
use deadpool_postgres::GenericClient;
use protocol::{
  AccountModels, BotDefinition, CreateBot, ListedModel, ModelApiProtocol, ModelChoice, ModelChoicePatch, ModelRole, ModelRolePatch,
  ModelSelection, RoleModel, SaveBot, SpaceModelRoles, StoredBot, ThinkingLevel,
};
use secrecy::ExposeSecret;
use uuid::Uuid;

use crate::{
  Engine, Error, Identity, Result,
  credentials::{Connection, MainModel, OPENAI_COMPATIBLE, Serving},
  host::PostgresHost,
  ids::Named,
};

/// How long a connection's listing of its provider's models is kept, and a failed or untrusted one.
const LISTING_TTL: Duration = Duration::from_secs(6 * 60 * 60);
const FAILED_LISTING_TTL: Duration = Duration::from_secs(10 * 60);

/// Each connection's listing of its provider's models, by the connection and what reaches the provider (its address and key, hashed), so role lists and checks ask the provider at most once per
/// [`LISTING_TTL`]; `None` is a listing that failed or was not trusted.
#[derive(Clone, Debug, Default)]
pub(crate) struct ModelListings(Arc<Mutex<HashMap<(Uuid, u64), Listing>>>);

/// When a connection's listing was read, and what it listed (`None`: failed or not trusted).
type Listing = (Instant, Option<Vec<ListedModel>>);

/// Whether `id` names a chat model, not one of the tools and media endpoints a models list mixes in.
fn is_chat_model_id(id: &str) -> bool {
  const PARTS: [&str; 19] = [
    "embed",
    "whisper",
    "transcrib",
    "audio",
    "realtime",
    "dall-e",
    "gpt-image",
    "imagen",
    "moderation",
    "rerank",
    "stable-diffusion",
    "image",
    "text-to-speech",
    "speech-to-text",
    "video",
    "davinci",
    "babbage",
    "turbo-instruct",
    "computer-use",
  ];
  const WORDS: [&str; 5] = ["tts", "flux", "sora", "veo", "ocr"];
  let lower = id.to_ascii_lowercase();
  (1..=1024).contains(&id.len())
    && id.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    && !PARTS.iter().any(|part| lower.contains(part))
    && !lower.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| WORDS.contains(&word))
}

/// Whether a provider's listing can be believed: it lists something, and
/// at least a quarter of the catalog's models of the provider.
fn trusted(catalog: &[ListedModel], listed: &[ListedModel]) -> bool {
  !listed.is_empty()
    && catalog
      .iter()
      .filter(|known| listed.iter().any(|model| model.id == known.id))
      .count()
      >= catalog.len().div_ceil(4)
}

/// The thinking levels an OpenAI-compatible model that reasons takes. An Anthropic Messages endpoint takes neither `xhigh` nor
/// `max`.
const REASONING_LEVELS: [ThinkingLevel; 7] = [
  ThinkingLevel::Off,
  ThinkingLevel::Minimal,
  ThinkingLevel::Low,
  ThinkingLevel::Medium,
  ThinkingLevel::High,
  ThinkingLevel::Xhigh,
  ThinkingLevel::Max,
];

impl<R: Runtime<Host = PostgresHost>> Engine<R> {
  /// Whether `connection` runs `model_id`: an OpenAI-compatible connection the models it turns
  /// on; any other the catalog's models of its provider, and the models it saved or turned on itself.
  fn runs_model(&self, connection: &Connection, model_id: &str) -> bool {
    if connection.provider == OPENAI_COMPATIBLE {
      return connection.settings.runs(model_id);
    }
    self.runtime.model_facts(&connection.provider, model_id).is_some()
      || connection.settings.model_id.as_deref() == Some(model_id)
      || connection.settings.enabled_model_ids.iter().flatten().any(|id| id == model_id)
  }

  /// The chat models the provider of `connection` lists for its key, kept in [`ModelListings`]; `None` for an OpenAI-compatible connection, one without a key, a provider that does not answer, or
  /// a listing that is not trusted.
  async fn live_models(&self, caller: &Identity, connection: &Connection) -> Option<Vec<ListedModel>> {
    let id = connection.id.filter(|_| connection.provider != OPENAI_COMPATIBLE)?;
    let access = self.credentials.access(caller, &id.to_string()).await.ok()?;
    let mut hasher = DefaultHasher::new();
    access.base_url.hash(&mut hasher);
    access.api_key.expose_secret().hash(&mut hasher);
    let key = (id, hasher.finish());
    let kept = self.listings.0.lock().ok()?.get(&key).cloned();
    if let Some((at, listed)) = kept
      && at.elapsed() < if listed.is_some() { LISTING_TTL } else { FAILED_LISTING_TTL }
    {
      return listed;
    }
    let catalog = self.runtime.catalog_models(&connection.provider);
    let listed = self
      .runtime
      .models(&access)
      .await
      .ok()
      .map(|models| models.into_iter().filter(|model| is_chat_model_id(&model.id)).collect::<Vec<_>>())
      .filter(|models| trusted(&catalog, models));
    self.listings.0.lock().ok()?.insert(key, (Instant::now(), listed.clone()));
    listed
  }

  /// Whether the provider of `connection` lists `model_id` for its key:
  /// a model the catalog does not know that the account serves.
  async fn lists_model(&self, caller: &Identity, connection: &Connection, model_id: &str) -> bool {
    self
      .live_models(caller, connection)
      .await
      .is_some_and(|models| models.iter().any(|model| model.id == model_id))
  }

  /// Whether `model_id` of `provider` reads images: as the catalog knows it, else as the
  /// connection that runs it marks it.
  fn sees_images(&self, provider: &str, model_id: &str, connection: Option<&Connection>) -> bool {
    match self.runtime.model_facts(provider, model_id) {
      Some(facts) => facts.images,
      None => connection.is_some_and(|connection| connection.settings.for_model(model_id).images == Some(true)),
    }
  }

  /// The thinking levels `model_id` of `provider` takes: the catalog's, or none to check
  /// when it does not say; for an OpenAI-compatible model, its connection's when it turns the model on and marks it as reasoning,
  /// else only `off`.
  fn thinking_levels(&self, provider: &str, model_id: &str, connection: Option<&Connection>) -> Option<Vec<ThinkingLevel>> {
    if provider != OPENAI_COMPATIBLE {
      return self.runtime.model_facts(provider, model_id)?.thinking_levels;
    }
    let reasons = connection
      .filter(|connection| connection.settings.runs(model_id))
      .is_some_and(|connection| connection.settings.for_model(model_id).reasoning == Some(true));
    Some(if reasons {
      let anthropic = connection.is_some_and(|connection| connection.settings.api_protocol == Some(ModelApiProtocol::AnthropicMessages));
      REASONING_LEVELS
        .into_iter()
        .filter(|level| !anthropic || !matches!(level, ThinkingLevel::Xhigh | ThinkingLevel::Max))
        .collect()
    } else {
      vec![ThinkingLevel::Off]
    })
  }

  /// Refuses `level` when the model takes other levels.
  fn check_thinking(&self, provider: &str, model_id: &str, connection: Option<&Connection>, level: ThinkingLevel) -> Result<()> {
    match self.thinking_levels(provider, model_id, connection) {
      Some(allowed) if !allowed.contains(&level) => Err(Error::ThinkingLevel { allowed }),
      _ => Ok(()),
    }
  }

  /// Refuses a role choice that cannot run as chosen: its provider must
  /// have a connection of the person's that serves it, unless it is the deployment's default model outside computer use; a named
  /// connection must run it; computer use needs a model that reads images; its thinking level must be one the model takes; and a
  /// model the catalog does not know must be one its connection saved or turned on.
  async fn check_role_choice(
    &self,
    caller: &Identity,
    client: &impl GenericClient,
    user_id: Uuid,
    role: ModelRole,
    choice: &ModelChoicePatch,
    deployment: Option<&ModelChoice>,
  ) -> Result<()> {
    let named: Option<Uuid> = choice.credential_id.as_deref().map(Named::related).transpose()?;
    let serving = named.map_or(Serving::Any, Serving::Exactly);
    let connection = self
      .credentials
      .serving(client, user_id, &choice.provider, &choice.model_id, serving)
      .await?;
    let managed = deployment.is_some_and(|deployment| deployment.provider == choice.provider && deployment.model_id == choice.model_id);
    let Some(connection) = connection else {
      if role == ModelRole::Computer || named.is_some() || !managed {
        return Err(Error::ProviderNotConnected);
      }
      if let Some(Some(level)) = choice.thinking_level {
        self.check_thinking(&choice.provider, &choice.model_id, None, level)?;
      }
      return Ok(());
    };
    if !self.runs_model(&connection, &choice.model_id) && !self.lists_model(caller, &connection, &choice.model_id).await {
      return Err(if named.is_some() || choice.provider != OPENAI_COMPATIBLE {
        Error::ModelNotOnConnection
      } else {
        Error::UnknownModel
      });
    }
    if role == ModelRole::Computer && !self.sees_images(&choice.provider, &choice.model_id, Some(&connection)) {
      return Err(Error::ModelWithoutImages);
    }
    if let Some(Some(level)) = choice.thinking_level {
      self.check_thinking(&choice.provider, &choice.model_id, Some(&connection), level)?;
    }
    Ok(())
  }

  /// Refuses a change to one role's models that names a choice that cannot run as chosen.
  async fn check_role_patch(&self, caller: &Identity, role: ModelRole, patch: &ModelRolePatch) -> Result<()> {
    let choices: Vec<&ModelChoicePatch> = patch.primary.iter().flatten().chain(patch.backups.iter().flatten()).collect();
    if choices.is_empty() {
      return Ok(());
    }
    let session = self.host.session().await?;
    let client = session.client();
    let user_id = self.credentials.user_id(client, caller).await?;
    let deployment = self.credentials.deployment_choice().await?;
    for choice in choices {
      self
        .check_role_choice(caller, client, user_id, role, choice, deployment.as_ref())
        .await?;
    }
    Ok(())
  }

  /// Changes the models the caller runs for `role` across their account, once each choice can run as chosen; a new main model
  /// replaces the organization model of `space_id`, the space they are in, while it follows their account's models.
  ///
  /// # Errors
  /// Returns a model choice error, not found when the caller has no user record or does not belong to `space_id`, or a database or
  /// cipher error.
  pub async fn save_model_role(&self, caller: &Identity, role: ModelRole, patch: &ModelRolePatch, space_id: Option<&str>) -> Result<()> {
    self.check_role_patch(caller, role, patch).await?;
    self.credentials.save_role(caller, role, patch, space_id).await
  }

  /// Changes the models the caller runs for `role` in one space, once each choice can run as chosen.
  ///
  /// # Errors
  /// Returns a model choice error, not found for a space the caller does not belong to, a customization-off error when the patch
  /// requires the space's own models and they are off, or a database or cipher error.
  pub async fn save_space_model_role(&self, caller: &Identity, space_id: &str, role: ModelRole, patch: &ModelRolePatch) -> Result<()> {
    self.check_role_patch(caller, role, patch).await?;
    self.credentials.save_space_role(caller, space_id, role, patch).await
  }

  /// Whether the main model `choice` reads images on the connection runs use; the deployment's default runs on no connection of the
  /// person's.
  async fn main_sees_images(&self, client: &impl GenericClient, user_id: Uuid, choice: &ModelChoice, own: bool) -> Result<bool> {
    let connection = if own {
      let serving = Serving::exactly(choice.credential_id.as_deref())?;
      self
        .credentials
        .serving(client, user_id, &choice.provider, &choice.model_id, serving)
        .await?
    } else {
      None
    };
    Ok(self.sees_images(&choice.provider, &choice.model_id, connection.as_ref()))
  }

  /// The caller's connections without secrets, the models they run for each purpose across their account, the deployment's default
  /// model, and whether the main model reads images.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database or cipher error.
  pub async fn account_models(&self, caller: &Identity) -> Result<AccountModels> {
    let session = self.host.session().await?;
    let client = session.client();
    let user_id = self.credentials.user_id(client, caller).await?;
    let roles = self.credentials.roles(caller).await?;
    let deployment_primary = self.credentials.deployment_choice().await?;
    let sees_images = match (&roles.main.primary, &deployment_primary) {
      (Some(primary), _) => Some(self.main_sees_images(client, user_id, primary, true).await?),
      (None, Some(deployment)) => Some(self.main_sees_images(client, user_id, deployment, false).await?),
      (None, None) => None,
    };
    Ok(AccountModels {
      connections: self.credentials.connections(caller).await?,
      roles,
      deployment_primary,
      sees_images,
    })
  }

  /// Whether a space uses the caller's own choices for it, those choices, and whether its own main model reads images.
  ///
  /// # Errors
  /// Returns not found for a space the caller does not belong to, or a database or cipher error.
  pub async fn space_models(&self, caller: &Identity, space_id: &str) -> Result<SpaceModelRoles> {
    let (overridden, roles) = self.credentials.space_roles(caller, space_id).await?;
    let sees_images = match &roles.main.primary {
      Some(primary) => {
        let session = self.host.session().await?;
        let client = session.client();
        let user_id = self.credentials.user_id(client, caller).await?;
        Some(self.main_sees_images(client, user_id, primary, true).await?)
      }
      None => None,
    };
    Ok(SpaceModelRoles {
      overridden,
      roles,
      sees_images,
    })
  }

  /// The models the caller may choose for `role`: of each provider they connected, the models it lists for
  /// one of their keys now, else the catalog's, and the ones a connection saved or
  /// turned on (an OpenAI-compatible connection's only those), each with the connections that run it when only some of the provider's
  /// do; computer use only models that read images.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database or cipher error.
  pub async fn role_models(&self, caller: &Identity, role: ModelRole) -> Result<Vec<RoleModel>> {
    let session = self.host.session().await?;
    let client = session.client();
    let user_id = self.credentials.user_id(client, caller).await?;
    let mut providers: Vec<String> = Vec::new();
    for view in self.credentials.connections(caller).await? {
      if !providers.contains(&view.provider) {
        providers.push(view.provider);
      }
    }
    let mut models = Vec::new();
    for provider in providers {
      let connections = self.credentials.provider_connections(client, user_id, &provider).await?;
      // The provider's own list for the first of the caller's keys it answers and is trusted for, kept for six hours; else the
      // catalog's.
      let mut live: Option<(Uuid, Vec<ListedModel>)> = None;
      for connection in &connections {
        if let (Some(id), Some(models)) = (connection.id, self.live_models(caller, connection).await) {
          live = Some((id, models));
          break;
        }
      }
      let lister = live.as_ref().map(|(id, _)| *id);
      let live_ids: Vec<String> = live
        .iter()
        .flat_map(|(_, models)| models.iter().map(|model| model.id.clone()))
        .collect();
      let listed = match live {
        Some((_, models)) => models,
        None if provider == OPENAI_COMPATIBLE => Vec::new(),
        None => self.runtime.catalog_models(&provider),
      };
      let mut extra: Vec<String> = Vec::new();
      for connection in &connections {
        let settings = &connection.settings;
        for id in settings.model_id.iter().chain(settings.enabled_model_ids.iter().flatten()) {
          if !listed.iter().any(|model| &model.id == id) && !extra.contains(id) {
            extra.push(id.clone());
          }
        }
      }
      let entries = listed
        .into_iter()
        .map(|model| (model.id, model.name, model.facts))
        .chain(extra.into_iter().map(|id| (id.clone(), id, None)));
      for (id, label, facts) in entries {
        // The connection whose key listed a model runs it, though the catalog does not know it.
        let serving: Vec<&Connection> = connections
          .iter()
          .filter(|connection| self.runs_model(connection, &id) || (live_ids.contains(&id) && connection.id == lister))
          .collect();
        let Some(first) = serving.first() else {
          continue;
        };
        if role == ModelRole::Computer && !self.sees_images(&provider, &id, Some(first)) {
          continue;
        }
        let credential_ids = (serving.len() < connections.len()).then(|| {
          serving
            .iter()
            .filter_map(|connection| connection.id.map(|id| id.to_string()))
            .collect()
        });
        models.push(RoleModel {
          provider: provider.clone(),
          id,
          label,
          facts,
          credential_ids,
        });
      }
    }
    Ok(models)
  }

  /// Refuses a bot's model change that cannot run as chosen: a new model
  /// needs a connection of the person's that serves it and runs it; a thinking level must be one the bot's model takes, or the
  /// person's main model in the space when the bot runs none of its own.
  async fn check_bot_model(&self, caller: &Identity, space_id: Uuid, current: Option<&ModelSelection>, next: &BotDefinition) -> Result<()> {
    let changing = next.model.as_ref() != current;
    let checks_model = changing && next.model.is_some();
    if !checks_model && next.thinking_level.is_none() {
      return Ok(());
    }
    let session = self.host.session().await?;
    let client = session.client();
    let user_id = self.credentials.user_id(client, caller).await?;
    let (provider, model_id, connection) = match &next.model {
      Some(model) => {
        let named: Option<Uuid> = model.credential_id.as_deref().map(Named::related).transpose()?;
        let serving = match named {
          Some(id) if changing => Serving::Exactly(id),
          Some(id) => Serving::Preferred(id),
          None => Serving::Any,
        };
        let connection = self
          .credentials
          .serving(client, user_id, &model.provider, &model.id, serving)
          .await?;
        if checks_model {
          let Some(connection) = &connection else {
            return Err(Error::ProviderNotConnected);
          };
          if !self.runs_model(connection, &model.id) && !self.lists_model(caller, connection, &model.id).await {
            return Err(Error::UnknownModel);
          }
        }
        (model.provider.clone(), model.id.clone(), connection)
      }
      None => match self.credentials.main_model(client, user_id, space_id).await? {
        Some(MainModel::Organization(shared)) => (shared.connection.provider.clone(), shared.model_id, Some(shared.connection)),
        Some(MainModel::Own { choice, connection }) => (choice.provider, choice.model_id, connection),
        None => return Ok(()),
      },
    };
    match next.thinking_level {
      Some(level) => self.check_thinking(&provider, &model_id, connection.as_ref(), level),
      None => Ok(()),
    }
  }

  /// Create a bot whose model can run as chosen, in a space the caller belongs to, with its own conversation; its parent must be in
  /// the same space. When a model is set up for the caller, the bot introduces itself in its conversation.
  ///
  /// # Errors
  /// Returns a model choice error, an invalid relationship, database, or serialization error.
  pub async fn create_bot(&self, caller: &Identity, request: CreateBot) -> Result<StoredBot> {
    let space_id: Uuid = request.space_id.related()?;
    self.check_bot_model(caller, space_id, None, &request.definition).await?;
    self.insert_bot(caller, request).await
  }

  /// Save a bot at the requested revision once its model can run as chosen.
  ///
  /// # Errors
  /// Returns not found for a bot the caller does not reach, a model choice error, or the errors of saving it.
  pub async fn save_bot(&self, caller: &Identity, id: &str, request: SaveBot) -> Result<StoredBot> {
    let current = self.bots.get(caller, id).await?.ok_or(Error::NotFound)?;
    let space_id: Uuid = current.space_id.named()?;
    self
      .check_bot_model(caller, space_id, current.definition.model.as_ref(), &request.definition)
      .await?;
    self.bots.save(caller, id, request).await
  }

  /// Refuses a routine's model the caller cannot run: its provider needs a connection of theirs that
  /// serves and runs it.
  pub(crate) async fn check_routine_model(&self, caller: &Identity, model: &ModelPin) -> Result<()> {
    let session = self.host.session().await?;
    let client = session.client();
    let user_id = self.credentials.user_id(client, caller).await?;
    let connection = self
      .credentials
      .serving(client, user_id, &model.provider, &model.model, Serving::Any)
      .await?
      .ok_or(Error::ProviderNotConnected)?;
    if self.runs_model(&connection, &model.model) || self.lists_model(caller, &connection, &model.model).await {
      Ok(())
    } else {
      Err(Error::UnknownModel)
    }
  }
}

#[cfg(test)]
mod tests {
  use protocol::ListedModel;

  use super::{is_chat_model_id, trusted};

  fn listed(ids: &[&str]) -> Vec<ListedModel> {
    ids
      .iter()
      .map(|id| ListedModel {
        id: (*id).to_owned(),
        name: (*id).to_owned(),
        facts: None,
      })
      .collect()
  }

  #[test]
  fn a_listing_keeps_chat_models_and_is_believed_once_it_names_a_quarter_of_the_catalog() {
    assert!(is_chat_model_id("deepseek-v4.1-flash:1214"));
    assert!(!is_chat_model_id("nomic-embed-text"));
    assert!(!is_chat_model_id("gpt-4o-mini-tts"));
    assert!(is_chat_model_id("mistral-small3.2"));
    let catalog = listed(&["a", "b", "c", "d", "e"]);
    assert!(trusted(&catalog, &listed(&["a", "b", "new"])));
    assert!(!trusted(&catalog, &listed(&["a", "new"])));
    assert!(!trusted(&catalog, &[]));
  }
}
