use std::pin::Pin;

use bot_runtime::{Bot, ConnectionId, Message, ModelConnection, ModelUsage, RunFailure, ToolExchange};
use futures_util::Stream;
use protocol::{MessageBlock, RunTrigger, ThinkingLevel};

pub(crate) type RunStream = Pin<Box<dyn Stream<Item = RunEvent> + Send>>;

#[derive(Clone, Debug)]
pub(crate) struct RunRequest {
  pub(crate) bot: Bot,
  pub(crate) trigger: RunTrigger,
  pub(crate) group: bool,
  pub(crate) input: RunInput,
  pub(crate) models: Vec<ModelConnection>,
  pub(crate) may_stay_silent: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RunInput {
  Thread(Vec<Heard>),
  Prompt(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Heard {
  pub(crate) message: Message,
  pub(crate) author: Option<String>,
  pub(crate) quoted: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RunEvent {
  Calling {
    provider: String,
    model: String,
    thinking: Option<ThinkingLevel>,
    connection: Option<ConnectionId>,
    backup: bool,
  },
  Thinking,
  Text(String),
  Used(ModelUsage),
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
