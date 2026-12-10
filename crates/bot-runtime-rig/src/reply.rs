//! A reply as one model writes it: its text, the questions it asks and the tool calls behind them.

use std::mem;

use bot_runtime::{ToolCall, ToolExchange};
use protocol::{AskBlock, MessageBlock, TextBlock};
use rig_core::message::ToolCall as RigToolCall;

use crate::turn::Reply;
use serde::Deserialize;
use serde_json::Value;

use crate::ask::{ASK_USER, Question};

/// What one model has written of the reply so far.
#[derive(Debug, Default)]
pub(crate) struct Draft {
  /// The text, as its deltas arrived.
  text: String,
  /// The questions, in call order.
  asks: Vec<MessageBlock>,
  /// The `ask_user` calls behind the questions.
  tools: Vec<ToolExchange>,
  /// Whether the model has started thinking.
  thinking: bool,
}

impl Draft {
  /// Adds a text delta to the reply.
  pub(crate) fn grow(&mut self, text: &str) {
    self.text.push_str(text);
  }

  /// Notes that the model thinks; answers whether this is the first time.
  pub(crate) fn think(&mut self) -> bool {
    !mem::replace(&mut self.thinking, true)
  }

  /// Whether the reply has said nothing yet.
  pub(crate) fn said_nothing(&self) -> bool {
    self.text.is_empty()
  }

  /// Whether the reply asks the person anything.
  pub(crate) fn asks(&self) -> bool {
    !self.asks.is_empty()
  }

  /// Takes a tool call of the model's turn: a valid `ask_user` call becomes a question. Any other call is answered inside the run.
  pub(crate) fn hear(&mut self, call: &RigToolCall) {
    if call.function.name.as_str() != ASK_USER {
      return;
    }
    let arguments = Value::Object(call.function.arguments.clone());
    let Some(ask) = Question::deserialize(&arguments)
      .ok()
      .and_then(|question| AskBlock::try_from(question).ok())
    else {
      return;
    };
    self.asks.push(MessageBlock::Ask(ask));
    self.tools.push(ToolExchange {
      call: ToolCall {
        id: call.id.to_string(),
        name: ASK_USER.to_owned(),
        arguments,
      },
      result: None,
    });
  }
}

impl From<Draft> for Reply {
  /// The reply's blocks: the text when it is not blank, then the questions.
  fn from(draft: Draft) -> Self {
    let said = !draft.text.trim().is_empty();
    let text = said.then_some(MessageBlock::Text(TextBlock { text: draft.text }));
    Self {
      blocks: text.into_iter().chain(draft.asks).collect(),
      tools: draft.tools,
    }
  }
}
