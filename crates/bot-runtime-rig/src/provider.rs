//! The provider a model connection names, how Rig reaches it, and the models it lists.

use std::{
  str::FromStr,
  sync::{Arc, Mutex, PoisonError},
  time::{Duration, Instant},
};

use bot_runtime::{Credential, Host, ModelConnection, PersonId, ProviderAccess};
use protocol::{ListedModel, MediaKind, ModelFacts, SignInProvider, ThinkingLevel};
use rig_agent::AgentBuilder;
use rig_core::{
  catalog::{Catalog, ModelSpec},
  driver::DynModel,
  http_client::{Bytes, Request},
  model::{ModelInfo, ModelList},
  operation::Completion,
  providers::{
    gemini, minimax,
    ollama::OllamaConfig,
    openai::{
      self,
      wire::{OpenAIConfig, Route},
    },
    registry::{ConnectOptions, ProviderConfig, ProviderId},
    venice, xai,
  },
};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::Value;

use crate::{
  Error, Result,
  reasoning::Thinking,
  run::Connect,
  sign_in::{self, Lapse, SignedIn},
};

/// The provider of an endpoint the person runs at their own address.
pub(crate) const OPENAI_COMPATIBLE: &str = "openai-compatible";

/// The vendor Ollama daemons are filed under in Rig's catalog.
const OLLAMA: &str = "ollama";

/// Where OpenRouter publishes the models it makes images and videos with, without a key.
const OPENROUTER_MEDIA: &str = "https://openrouter.ai/api/v1";

/// How long a read of OpenRouter's media models is kept; a failed read is not kept.
const MEDIA_FRESH: Duration = Duration::from_secs(60 * 60);

/// The length a video is asked for, so a video model is offered only when it makes one that long.
const VIDEO_SECONDS: u32 = 4;

/// OpenRouter's media models as last read, with when.
static MEDIA_READS: Mutex<MediaReads> = Mutex::new(MediaReads { image: None, video: None });

/// A kept read of OpenRouter's image and video models.
struct MediaReads {
  image: Option<(Instant, Vec<ListedModel>)>,
  video: Option<(Instant, Vec<ListedModel>)>,
}

impl MediaReads {
  fn of(&mut self, kind: MediaKind) -> &mut Option<(Instant, Vec<ListedModel>)> {
    match kind {
      MediaKind::Image => &mut self.image,
      MediaKind::Video => &mut self.video,
    }
  }
}

/// One model of OpenRouter's media catalog, as far as choosing it needs.
#[derive(Deserialize)]
struct MediaEntry {
  id: String,
  name: String,
  #[serde(default)]
  architecture: Option<Modalities>,
  #[serde(default)]
  supported_durations: Option<Vec<u32>>,
}

/// What an image model takes and makes.
#[derive(Deserialize)]
struct Modalities {
  input_modalities: Vec<String>,
  output_modalities: Vec<String>,
}

impl MediaEntry {
  /// Whether the model makes `kind` from a prompt alone, as generation asks for it.
  fn makes_from_prompt(&self, kind: MediaKind) -> bool {
    let has = |list: &[String], wanted: &str| list.iter().any(|entry| entry == wanted);
    match kind {
      MediaKind::Image => self
        .architecture
        .as_ref()
        .is_some_and(|modalities| has(&modalities.input_modalities, "text") && has(&modalities.output_modalities, "image")),
      MediaKind::Video => self
        .supported_durations
        .as_ref()
        .is_some_and(|durations| durations.contains(&VIDEO_SECONDS)),
    }
  }
}

/// OpenRouter's catalog of `kind` models: an object holding them in `data`.
#[derive(Deserialize)]
struct MediaCatalog {
  data: Vec<Value>,
}

/// Providers a connection names otherwise than Rig's registry does: the connection's identifier, then Rig's vendor name.
const ALIASES: [(&str, &str); 3] = [("google", "gcp.gemini"), ("moonshotai", "moonshot"), ("xiaomi", "xiaomimimo")];

/// A provider the Models page offers, as Rig reaches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Provider {
  /// A vendor of Rig's registry, by its vendor name there.
  Vendor(&'static str),
  /// An Ollama daemon, at the connection's address or the local one.
  Ollama,
  /// An endpoint the person runs, speaking OpenAI's chat protocol.
  Compatible,
}

impl FromStr for Provider {
  type Err = Error;

  /// The provider a connection names, when Rig reaches it with a key.
  fn from_str(provider: &str) -> Result<Self> {
    match provider {
      OLLAMA => return Ok(Self::Ollama),
      OPENAI_COMPATIBLE => return Ok(Self::Compatible),
      _ => {}
    }
    let vendor = ALIASES
      .iter()
      .find(|(named, _)| *named == provider)
      .map_or(provider, |&(_, vendor)| vendor);
    ProviderId::catalog(vendor)
      .filter(ProviderId::is_registered)
      .map(|id| Self::Vendor(id.vendor()))
      .ok_or_else(|| Error::UnsupportedProvider {
        provider: provider.to_owned(),
      })
  }
}

impl Provider {
  /// The model `connection` names, reached with `key`.
  pub(crate) fn connect(self, connection: &ModelConnection, key: &SecretString) -> Result<DynModel<Completion>> {
    let key = key.expose_secret().to_owned();
    match self {
      Self::Ollama => Ok(
        Self::ollama(connection.base_url.as_deref())
          .with_api_key(key)
          .client()
          .native_completion(&connection.model)
          .erase(),
      ),
      Self::Compatible => {
        let base_url = connection.base_url.clone().ok_or(Error::MissingBaseUrl)?;
        Ok(
          OpenAIConfig::new(key)
            .with_base_url(base_url)
            .with_route(Route::Chat)
            .client()
            .completion(&connection.model)
            .erase(),
        )
      }
      Self::Vendor(vendor) => {
        let mut options = ConnectOptions::new().api_key(key);
        if let Some(base_url) = &connection.base_url {
          options = options.base_url(base_url.clone());
        }
        Catalog::builtin()
          .connect_with(format!("{vendor}/{}", connection.model).as_str(), options)
          .map_err(|error| Error::Connect(Box::new(error)))
      }
    }
  }

  /// The models `access`'s provider lists with its key, each with what Rig's catalog knows of it. An OpenAI-compatible endpoint
  /// serves models of any vendor, so the catalog adds nothing to its list.
  pub(crate) async fn models(self, access: &ProviderAccess) -> Result<Vec<ListedModel>> {
    let key = access.api_key.expose_secret().to_owned();
    let (listed, filed) = match self {
      Self::Ollama => (
        Self::ollama(access.base_url.as_deref())
          .with_api_key(key)
          .client()
          .list_models()
          .await
          .map_err(|error| Error::Listing(Box::new(error))),
        ProviderId::catalog(OLLAMA),
      ),
      Self::Compatible => {
        let base_url = access.base_url.clone().ok_or(Error::MissingBaseUrl)?;
        (
          OpenAIConfig::new(key)
            .with_base_url(base_url)
            .client()
            .list_models()
            .await
            .map_err(|error| Error::Listing(Box::new(error))),
          None,
        )
      }
      Self::Vendor(vendor) => {
        let unsupported = || Error::UnsupportedProvider {
          provider: access.provider.clone(),
        };
        let id = ProviderId::catalog(vendor).ok_or_else(unsupported)?;
        let mut config = id.config(key).ok_or_else(unsupported)?;
        if let Some(base_url) = &access.base_url {
          config = config.with_base_url(base_url.clone());
        }
        (Self::list(config).await, Some(id))
      }
    };
    Ok(listed?.into_iter().map(|model| Self::listed(model, filed)).collect())
  }

  /// The models the provider `config` configures lists, by its protocol family's client.
  async fn list(config: ProviderConfig) -> Result<ModelList> {
    match config {
      ProviderConfig::OpenAi(config) => config.client().list_models().await,
      ProviderConfig::Anthropic(config) => config.client().list_models().await,
      ProviderConfig::Gemini(config) => config.client().list_models().await,
    }
    .map_err(|error| Error::Listing(Box::new(error)))
  }

  /// The Ollama daemon at `base_url`, or the local one.
  fn ollama(base_url: Option<&str>) -> OllamaConfig {
    match base_url {
      Some(base_url) => OllamaConfig::new().with_base_url(base_url),
      None => OllamaConfig::new(),
    }
  }

  /// The vendor Rig's catalog files the provider's models under; none for an endpoint the person runs, which serves models of any.
  fn filed(self) -> Option<ProviderId> {
    match self {
      Self::Vendor(vendor) => ProviderId::catalog(vendor),
      Self::Ollama => ProviderId::catalog(OLLAMA),
      Self::Compatible => None,
    }
  }

  /// `model` as listed, with what Rig's catalog knows of it under `filed`, the vendor the catalog files the provider's models under.
  fn listed(model: ModelInfo, filed: Option<ProviderId>) -> ListedModel {
    let spec = filed
      .and_then(|vendor| Catalog::builtin().get(vendor, &model.id))
      .map(|resolved| resolved.spec);
    let name = model
      .name
      .or_else(|| spec.map(|spec| spec.display_name.clone()))
      .unwrap_or_else(|| model.id.clone());
    ListedModel {
      id: model.id,
      name,
      facts: spec.map(Self::facts),
    }
  }

  /// What Rig's catalog entry `spec` says of a model.
  fn facts(spec: &ModelSpec) -> ModelFacts {
    let reasoning = &spec.reasoning;
    let off = (reasoning.can_disable() == Some(true)).then_some(ThinkingLevel::Off);
    ModelFacts {
      context_window: spec.context_window,
      images: spec.input.image,
      reasoning: reasoning.supported(),
      thinking_levels: reasoning.levels().map(|levels| {
        off
          .into_iter()
          .chain(
            levels
              .iter()
              .filter_map(|effort| Thinking::of(*effort))
              .map(|Thinking(level)| level),
          )
          .collect()
      }),
    }
  }
}

/// Every provider Rig reaches.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Providers;

impl Providers {
  /// Whether Rig reaches models of `provider`.
  pub(crate) fn serves(provider: &str) -> bool {
    provider.parse::<Provider>().is_ok()
  }

  /// Every provider [`Self::serves`] accepts, by the identifier a connection names it with, sorted: each vendor Rig's registry
  /// configures, an Ollama daemon and an OpenAI-compatible endpoint. Rig names no provider for people, so these are identifiers.
  pub(crate) fn served() -> Vec<String> {
    let mut served: Vec<String> = ProviderId::all()
      .map(|id| {
        let vendor = id.vendor();
        ALIASES
          .iter()
          .find(|(_, aliased)| *aliased == vendor)
          .map_or(vendor, |&(named, _)| named)
      })
      .chain([OLLAMA, OPENAI_COMPATIBLE])
      .map(str::to_owned)
      .collect();
    served.sort_unstable();
    served.dedup();
    served
  }

  /// The models `access`'s provider lists with its key.
  pub(crate) async fn models(access: &ProviderAccess) -> Result<Vec<ListedModel>> {
    access.provider.parse::<Provider>()?.models(access).await
  }

  /// Every model Rig's catalog files under `provider`'s vendor that it does not mark deprecated, with what it knows of each; none for
  /// a provider Rig does not reach or whose models it does not file.
  pub(crate) fn catalog(provider: &str) -> Vec<ListedModel> {
    let Some(vendor) = provider.parse::<Provider>().ok().and_then(Provider::filed) else {
      return Vec::new();
    };
    Catalog::builtin()
      .iter()
      .filter(|spec| spec.provider.vendor() == vendor.vendor() && !spec.deprecated)
      .map(|spec| ListedModel {
        id: spec.id.clone(),
        name: spec.display_name.clone(),
        facts: Some(Provider::facts(spec)),
      })
      .collect()
  }

  /// What Rig's catalog knows of `model` of `provider`; `None` when it does not list it.
  pub(crate) fn facts(provider: &str, model: &str) -> Option<ModelFacts> {
    let vendor = provider.parse::<Provider>().ok()?.filed()?;
    Catalog::builtin().get(vendor, model).map(|resolved| Provider::facts(resolved.spec))
  }

  /// The models `provider` makes `kind` of media with: OpenRouter's read from its public catalog, kept for an hour; the rest as Rig's
  /// provider modules name them: Rig 0.47.2 generates images through OpenAI, Gemini, xAI, MiniMax and Venice, and no provider's videos.
  pub(crate) async fn media_models(provider: &str, kind: MediaKind) -> Result<Vec<ListedModel>> {
    let models: &[&str] = match (kind, provider) {
      (_, "openrouter") => return Self::openrouter_media(kind).await,
      (MediaKind::Image, "openai") => &[openai::GPT_IMAGE_2, openai::GPT_IMAGE_1_5, openai::DALL_E_3, openai::DALL_E_2],
      (MediaKind::Image, "google") => &[
        gemini::image_generation::GEMINI_NANO_BANANA_2_1,
        gemini::image_generation::GEMINI_3_PRO_IMAGE,
        gemini::image_generation::GEMINI_3_1_FLASH_IMAGE,
        gemini::image_generation::GEMINI_3_1_FLASH_LITE_IMAGE,
        gemini::image_generation::GEMINI_2_5_FLASH_IMAGE,
      ],
      (MediaKind::Image, "xai") => &[
        xai::image_generation::GROK_IMAGINE_IMAGE_PRO,
        xai::image_generation::GROK_IMAGINE_IMAGE,
      ],
      (MediaKind::Image, "minimax") => &[minimax::image_generation::IMAGE_01, minimax::image_generation::IMAGE_01_LIVE],
      (MediaKind::Image, "venice") => &[
        venice::image_generation::FLUX_2_PRO,
        venice::image_generation::QWEN_IMAGE,
        venice::image_generation::HUNYUAN_IMAGE_V3,
        venice::image_generation::Z_IMAGE_TURBO,
        venice::image_generation::VENICE_SD35,
      ],
      _ => &[],
    };
    Ok(
      models
        .iter()
        .map(|&model| ListedModel {
          id: model.to_owned(),
          name: model.to_owned(),
          facts: None,
        })
        .collect(),
    )
  }

  /// OpenRouter's `kind` models that make it from a prompt alone, from the last read within the hour or a new one.
  async fn openrouter_media(kind: MediaKind) -> Result<Vec<ListedModel>> {
    if let Some((at, models)) = MEDIA_READS.lock().unwrap_or_else(PoisonError::into_inner).of(kind)
      && at.elapsed() < MEDIA_FRESH
    {
      return Ok(models.clone());
    }
    let path = match kind {
      MediaKind::Image => "images",
      MediaKind::Video => "videos",
    };
    let request = Request::get(format!("{OPENROUTER_MEDIA}/{path}/models"))
      .body(Bytes::new())
      .map_err(|error| Error::MediaCatalog(Box::new(error)))?;
    let body = sign_in::post(&sign_in::http()?, request)
      .await
      .map_err(|error| Error::MediaCatalog(Box::new(error)))?;
    let catalog: MediaCatalog = serde_json::from_slice(&body).map_err(|error| Error::MediaCatalog(Box::new(error)))?;
    // An entry that does not read is one OpenRouter added a shape for; the rest still offer.
    let models: Vec<ListedModel> = catalog
      .data
      .into_iter()
      .filter_map(|entry| serde_json::from_value::<MediaEntry>(entry).ok())
      .filter(|entry| entry.makes_from_prompt(kind) && !entry.name.trim().is_empty())
      .map(|entry| ListedModel {
        id: entry.id,
        name: entry.name,
        facts: None,
      })
      .collect();
    *MEDIA_READS.lock().unwrap_or_else(PoisonError::into_inner).of(kind) = Some((Instant::now(), models.clone()));
    Ok(models)
  }
}

/// The connector of a person's runs a worker makes: a key connection reached with its key, a signed-in one served through Rig's
/// `SignedInModel` with the sign-in the host keeps for the person.
pub(crate) struct Connections<H> {
  /// The host that keeps the person's sign-ins.
  pub(crate) host: Arc<H>,
  /// The person the run works for.
  pub(crate) person: PersonId,
  /// Why the last signed-in model's call had no credential, shared with the signed-in models it connects.
  pub(crate) lapse: Lapse,
}

impl<H: Host> Connect for Connections<H> {
  fn connect(&mut self, connection: &ModelConnection) -> Result<AgentBuilder> {
    match &connection.credential {
      Credential::ApiKey(key) => Ok(AgentBuilder::new(
        connection.provider.parse::<Provider>()?.connect(connection, key)?,
      )),
      Credential::SignIn(id) => {
        let provider = SignInProvider::ALL
          .into_iter()
          .find(|provider| provider.as_ref() == connection.provider)
          .ok_or_else(|| Error::UnsupportedProvider {
            provider: connection.provider.clone(),
          })?;
        let signed_in = SignedIn {
          host: Arc::clone(&self.host),
          person: self.person,
          connection: *id,
          provider,
          lapse: self.lapse.clone(),
        };
        signed_in.agent(&connection.model)
      }
      Credential::ReconnectRequired => Err(Error::SignInRequired),
    }
  }

  fn lapse(&mut self) -> Option<Error> {
    self.lapse.take()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::recorded::Recorded;
  use bot_runtime::RunFailure;

  fn connection(provider: &str) -> ModelConnection {
    ModelConnection {
      provider: provider.into(),
      base_url: None,
      model: "deepseek-v4-flash:1017".into(),
      credential: Credential::ApiKey(SecretString::from("key")),
      connection: None,
      own_model: false,
      thinking: None,
      max_tokens: None,
    }
  }

  #[test]
  fn a_provider_rig_does_not_serve_needs_a_model() {
    let failure = "acme".parse::<Provider>().err().map(|error| RunFailure::from(&error));
    assert_eq!(failure, Some(RunFailure::ModelRequired));
  }

  #[test]
  fn an_openai_compatible_connection_without_its_address_needs_a_model() {
    let failure = Provider::Compatible
      .connect(&connection(OPENAI_COMPATIBLE), &SecretString::from("key"))
      .err()
      .map(|error| RunFailure::from(&error));
    assert_eq!(failure, Some(RunFailure::ModelRequired));
  }

  #[test]
  fn the_listed_providers_are_the_served_ones_by_the_names_connections_use() {
    let served = Providers::served();
    assert!(served.iter().all(|provider| Providers::serves(provider)), "{served:?}");
    for provider in [
      "anthropic",
      "google",
      "moonshotai",
      "ollama",
      "openai",
      "openai-compatible",
      "xiaomi",
    ] {
      assert!(served.iter().any(|served| served == provider), "{provider} is not listed");
    }
    for vendor in ["gcp.gemini", "moonshot", "xiaomimimo"] {
      assert!(!served.iter().any(|served| served == vendor), "{vendor} is listed under Rig's name");
    }
  }

  #[test]
  fn a_listed_model_the_catalog_knows_carries_its_facts_and_an_unknown_one_none() {
    let anthropic = ProviderId::catalog("anthropic").expect("anthropic");
    let known = Catalog::builtin()
      .iter()
      .find(|spec| spec.provider == anthropic && spec.context_window.is_some() && spec.reasoning.levels().is_some())
      .expect("a catalogued Anthropic model");

    let listed = Provider::listed(ModelInfo::from_id(known.id.clone()), Some(anthropic));
    let unknown = Provider::listed(ModelInfo::from_id("no-such-model"), Some(anthropic));

    let facts = listed.facts.expect("facts");
    assert_eq!(
      (listed.name.as_str(), facts.context_window, facts.images),
      (known.display_name.as_str(), known.context_window, known.input.image)
    );
    assert_eq!(
      facts.thinking_levels.map(|levels| levels.contains(&ThinkingLevel::Off)),
      known.reasoning.can_disable()
    );
    assert_eq!((unknown.name.as_str(), unknown.facts), ("no-such-model", None));
  }

  #[tokio::test]
  async fn the_configured_providers_models_are_listed_with_its_key() {
    let recorded = Recorded::start("list-models").await;
    let connection = recorded.connection();
    let Credential::ApiKey(api_key) = connection.credential else {
      panic!("the recorded connection holds a key");
    };
    let access = ProviderAccess {
      provider: connection.provider,
      base_url: connection.base_url,
      api_key,
    };

    let listed = Providers::models(&access).await.expect("listed");

    recorded.finish().await;
    assert!(
      listed.iter().any(|model| model.id == connection.model),
      "{} is not among {listed:?}",
      connection.model
    );
  }
}
