use std::mem;

use bot_runtime::{ToolCall, ToolExchange};
use protocol::{AskBlock, MessageBlock, TextBlock};
use rig_core::message::ToolCall as RigToolCall;

use crate::turn::Reply;
use serde::Deserialize;
use serde_json::Value;

use crate::ask::{ASK_USER, Question};

#[derive(Debug, Default)]
pub(crate) struct Draft {
  text: String,
  asks: Vec<MessageBlock>,
  tools: Vec<ToolExchange>,
  thinking: bool,
}

impl Draft {
  pub(crate) fn grow(&mut self, text: &str) {
    self.text.push_str(text);
  }

  pub(crate) fn think(&mut self) -> bool {
    !mem::replace(&mut self.thinking, true)
  }

  pub(crate) fn said_nothing(&self) -> bool {
    self.text.is_empty()
  }

  pub(crate) fn asks(&self) -> bool {
    !self.asks.is_empty()
  }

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
  fn from(draft: Draft) -> Self {
    let said = !draft.text.trim().is_empty();
    let text = said.then_some(MessageBlock::Text(TextBlock { text: draft.text }));
    Self {
      blocks: text.into_iter().chain(draft.asks).collect(),
      tools: draft.tools,
    }
  }
}
