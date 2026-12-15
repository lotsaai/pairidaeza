use protocol::ThinkingLevel;
use secrecy::SecretString;

use super::HostTypes;
use crate::{Bot, BotId, ConnectionId, PersonId, RunFailure, SpaceId, ThreadId};

/// How a run reaches a connection's provider.
#[derive(Clone, Debug)]
pub enum Credential {
  /// The person's key for the provider.
  ApiKey(SecretString),
  /// The person's sign-in to the provider, which the runtime reads and refreshes through the host ([`Settings::sign_in`]) under
  /// the connection's identifier.
  SignIn(ConnectionId),
  /// A sign-in the provider no longer honours: the person must sign in again before a run calls it.
  ReconnectRequired,
}

/// The model a run calls and the credential it calls it with.
#[derive(Clone, Debug)]
pub struct ModelConnection {
  /// The provider, as the connection names it, such as `openai` or `ollama`.
  pub provider: String,
  /// The address of the provider's API, when the connection names one (an OpenAI-compatible endpoint, an Ollama daemon).
  pub base_url: Option<String>,
  /// The provider's model identifier.
  pub model: String,
  /// How the caller reaches the provider.
  pub credential: Credential,
  /// The person's connection it is called on; `None` for a connection that is not the person's own (the deployment's default
  /// model, an organization's shared one).
  pub connection: Option<ConnectionId>,
  /// Whether the connection saved this model as its own.
  pub own_model: bool,
  /// How hard the model thinks, when the bot or its person chose.
  pub thinking: Option<ThinkingLevel>,
  /// The most tokens the reply may hold, when the connection limits it.
  pub max_tokens: Option<u64>,
}

/// A model a run is held to: its provider, the model, and how hard it thinks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelPin {
  /// The provider, as a connection names it.
  pub provider: String,
  /// The provider's model identifier.
  pub model: String,
  /// How hard it thinks; `None` leaves it to the model's connection.
  pub thinking: Option<ThinkingLevel>,
}

/// The model a claimed run is held to instead of following its bot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldModel {
  /// The run was queued on this model: a routine's model, or the run a pinned run tries again.
  Pinned(ModelPin),
  /// The run resumes a turn that paused on a question, on the model it ran on and the person's connection it ran on, `None` when it
  /// was not one of theirs.
  Resumed {
    /// The model the turn ran on.
    pin: ModelPin,
    /// The person's connection it ran on.
    connection: Option<ConnectionId>,
  },
}

/// What a run starts on, as the host's settings decide.
#[derive(Clone, Debug)]
pub enum ModelStart {
  /// The run calls `model`; when a model fails before its reply says anything, `backups` take over in order.
  Ready {
    /// The model it starts on.
    model: ModelConnection,
    /// The models that take over, in order; none for a model the run must not leave.
    backups: Vec<ModelConnection>,
    /// The run is pinned or its space locked to `model`: the runtime refuses a model it does not know there.
    held: bool,
  },
  /// Nothing the run may call can start: it fails with this before its turn.
  Refused(RunFailure),
}

/// A person's credential for a provider, without a model: what lists the models the provider serves them.
#[derive(Clone, Debug)]
pub struct ProviderAccess {
  /// The provider, as the connection names it, such as `openai` or `ollama`.
  pub provider: String,
  /// The address of the provider's API, when the connection names one (an OpenAI-compatible endpoint, an Ollama daemon).
  pub base_url: Option<String>,
  /// The person's key for the provider.
  pub api_key: SecretString,
}

/// A bot of a group thread, with its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
  /// The bot.
  pub bot: BotId,
  /// The bot's name, from its definition.
  pub name: String,
}

/// What the runtime reads of the host's configuration: bots, groups and the models people set up.
pub trait Settings: HostTypes {
  /// The bot as the caller reaches it. `None` when it does not exist or is not in a space the caller is a member of.
  fn bot(&self, caller: &Self::Caller, bot: &BotId) -> impl Future<Output = Result<Option<Bot>, Self::Error>> + Send;

  /// The bots of a group thread with their names, in the group's order. Empty for a bot's own thread.
  fn members(&self, thread: &ThreadId) -> impl Future<Output = Result<Vec<Member>, Self::Error>> + Send;

  /// What a person's run of `bot` in a space starts on: the one model the person's settings select for it, with its credential and
  /// how hard it thinks, and the models that take over when it fails; or the failure that keeps it from starting. `held` is the
  /// model the run is held to instead of the bot's own.
  fn models(
    &self,
    person: &PersonId,
    space: &SpaceId,
    bot: &Bot,
    held: Option<&HeldModel>,
  ) -> impl Future<Output = Result<ModelStart, Self::Error>> + Send;

  /// Whether a person needs a model before a bot without one of its own can run for them in a space: no main model of theirs can run
  /// and the deployment has no default model.
  fn needs_model(&self, person: &PersonId, space: &SpaceId) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Whether `bot` runs its own model on one of the person's connections, as a run selects it.
  fn runs_own_model(&self, person: &PersonId, space: &SpaceId, bot: &Bot) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// The sign-in of a person's connection, as the runtime keeps it, held against every other unit of work until this one ends, so
  /// one refresh of it runs at a time. `None` when the connection no longer exists or must be signed in again.
  fn sign_in(&self, person: &PersonId, connection: &ConnectionId)
  -> impl Future<Output = Result<Option<SecretString>, Self::Error>> + Send;

  /// Replaces the sign-in of a person's connection with `credential`, refreshed, sealed again in place. Changes nothing when the
  /// connection no longer exists.
  fn keep_sign_in(
    &self,
    person: &PersonId,
    connection: &ConnectionId,
    credential: &SecretString,
  ) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// Forgets the sign-in of a person's connection, which the provider no longer honours: the person must sign in again, and runs on
  /// it fail until they do. Changes nothing when the connection no longer exists.
  fn lose_sign_in(&self, person: &PersonId, connection: &ConnectionId) -> impl Future<Output = Result<(), Self::Error>> + Send;
}
