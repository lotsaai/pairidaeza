//! One run of a bot on its models: what it reads, the models it may call, what happens while it runs, and how it ends.

use std::pin::Pin;

use bot_runtime::{Bot, ConnectionId, Message, ModelConnection, ModelUsage, RunFailure, ToolExchange};
use futures_util::Stream;
use protocol::{MessageBlock, RunTrigger, ThinkingLevel};

/// What happens in a run, as it happens. `RunEvent::Ended` is its last item.
pub(crate) type RunStream = Pin<Box<dyn Stream<Item = RunEvent> + Send>>;

/// One run of a bot: the bot, what started it, what it reads and the models it may call.
#[derive(Clone, Debug)]
pub(crate) struct RunRequest {
  /// The bot that runs.
  pub(crate) bot: Bot,
  /// What started the run.
  pub(crate) trigger: RunTrigger,
  /// Whether people and other bots share the thread.
  pub(crate) group: bool,
  /// What the bot reads.
  pub(crate) input: RunInput,
  /// The models to call, in the order to try them: the one the run starts on, then the ones that take over when it fails.
  pub(crate) models: Vec<ModelConnection>,
  /// Whether a reply that says nothing is not a failure.
  pub(crate) may_stay_silent: bool,
}

/// What a bot reads in a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RunInput {
  /// The thread's messages, oldest first.
  Thread(Vec<Heard>),
  /// An introduction's or a routine's own prompt.
  Prompt(String),
}

/// One message of the thread, with who wrote it and what it answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Heard {
  /// The message.
  pub(crate) message: Message,
  /// The name of the person or bot that wrote it.
  pub(crate) author: Option<String>,
  /// The first words of the message it answers.
  pub(crate) quoted: Option<String>,
}

/// What happens in a run.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RunEvent {
  /// A model is about to be called.
  Calling {
    /// The provider of the model.
    provider: String,
    /// The provider's model identifier.
    model: String,
    /// How hard the model thinks, when chosen.
    thinking: Option<ThinkingLevel>,
    /// The person's connection it is called on, when it is one of theirs.
    connection: Option<ConnectionId>,
    /// Whether the run moved to it after the model before it failed.
    backup: bool,
  },
  /// The model is thinking; sent once for each model called.
  Thinking,
  /// The reply grew by this text.
  Text(String),
  /// A call of the model finished, using this much.
  Used(ModelUsage),
  /// The run ended; the stream's last item.
  Ended(RunEnd),
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunEnd {
  /// The bot replied.
  Completed(Reply),
  /// The reply asks its person a question.
  Asked(Reply),
  /// The run failed.
  Failed {
    /// Why it failed.
    failure: RunFailure,
    /// What arrived before the failure; may be empty.
    reply: Reply,
  },
}

/// A bot's reply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
  /// The text, then the questions.
  pub blocks: Vec<MessageBlock>,
  /// The tool calls behind the questions.
  pub tools: Vec<ToolExchange>,
}
