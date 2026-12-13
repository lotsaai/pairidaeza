use protocol::{ModelSelection, ThinkingLevel};
use secrecy::SecretString;

use super::HostTypes;
use crate::{Bot, BotId, ConnectionId, PersonId, SpaceId, ThreadId};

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
  /// How hard the model thinks, when the bot or its person chose.
  pub thinking: Option<ThinkingLevel>,
  /// The most tokens the reply may hold, when the connection limits it.
  pub max_tokens: Option<u64>,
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

  /// The models a person's run of a bot calls in a space, first to last, each with its credential: the bot's own model `bot_model`
  /// when one of the person's connections runs it, else the primary model of the person's chat role in the space, then that role's
  /// backups. Each carries how hard it thinks as the person chose or the connection sets for the model. Empty when no model is set
  /// up for the person.
  fn models(
    &self,
    person: &PersonId,
    space: &SpaceId,
    bot_model: Option<&ModelSelection>,
  ) -> impl Future<Output = Result<Vec<ModelConnection>, Self::Error>> + Send;

  /// Whether [`Self::models`] names any model for the same arguments.
  fn has_model(
    &self,
    person: &PersonId,
    space: &SpaceId,
    bot_model: Option<&ModelSelection>,
  ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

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
