//! The `ask_user` tool: the bot asks its person a question, and the run stops until they answer. A call that breaks the tool's
//! limits is answered with the limit it breaks, so the model can call it again.

use std::fmt::{self, Display, Formatter};

use protocol::{AskAction, AskBlock, AskStatus};
use rig_agent::agent::{AgentHook, HookContext, OutcomeAction, OutcomeEvent};
use rig_core::tool::{Tool, ToolContext, ToolExecutionError, ToolResult};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::Result;

/// The tool's name, as the model calls it and the reply's tool calls record it.
pub(crate) const ASK_USER: &str = "ask_user";

/// The longest question the tool accepts, in characters.
const QUESTION_MAX: usize = 240;

/// The longest detail the tool accepts, in characters.
const DETAIL_MAX: usize = 2000;

/// The longest option the tool accepts, in characters.
const OPTION_MAX: usize = 80;

/// The fewest options a question offers.
const OPTIONS_MIN: usize = 2;

/// The most options a question offers.
const OPTIONS_MAX: usize = 4;

/// What the tool does, for the model.
const DESCRIPTION: &str = "Ask the person a question and wait for their answer. Offer two to four short, concrete options; they can \
  also type their own answer.";

/// What the tool answers a call it accepts; the run stops there, so the model never reads it.
const SHOWN: &str = "The question is shown to the person.";

/// Why the hook stops the run.
const ASKED: &str = "the bot asked its person a question";

/// The arguments of an `ask_user` call.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Question {
  /// The question.
  question: String,
  /// What the person is asked to consider, in full.
  #[serde(default)]
  detail: Option<String>,
  /// The answers on offer.
  options: Vec<String>,
}

/// A limit of `ask_user` that a call breaks; the model reads which one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Limit {
  /// The question is blank.
  BlankQuestion,
  /// The question is too long.
  LongQuestion,
  /// The detail is too long.
  LongDetail,
  /// Too few or too many options.
  OptionCount,
  /// An option is blank.
  BlankOption,
  /// An option is too long.
  LongOption,
  /// Two options say the same.
  RepeatedOption,
}

impl Display for Limit {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    match self {
      Self::BlankQuestion => f.write_str("The question is empty."),
      Self::LongQuestion => write!(f, "The question is longer than {QUESTION_MAX} characters."),
      Self::LongDetail => write!(f, "The detail is longer than {DETAIL_MAX} characters."),
      Self::OptionCount => write!(f, "Offer from {OPTIONS_MIN} to {OPTIONS_MAX} options."),
      Self::BlankOption => f.write_str("An option is empty."),
      Self::LongOption => write!(f, "An option is longer than {OPTION_MAX} characters."),
      Self::RepeatedOption => f.write_str("Two options are the same."),
    }
  }
}

impl TryFrom<Question> for AskBlock {
  type Error = Limit;

  /// The question as a pending ask block whose actions are its options, trimmed, with identifiers `option-1` onwards.
  fn try_from(ask: Question) -> Result<Self, Limit> {
    let question = ask.question.trim();
    let options: Vec<&str> = ask.options.iter().map(|option| option.trim()).collect();
    if question.is_empty() {
      return Err(Limit::BlankQuestion);
    }
    if question.chars().count() > QUESTION_MAX {
      return Err(Limit::LongQuestion);
    }
    if ask.detail.as_ref().is_some_and(|detail| detail.chars().count() > DETAIL_MAX) {
      return Err(Limit::LongDetail);
    }
    if !(OPTIONS_MIN..=OPTIONS_MAX).contains(&options.len()) {
      return Err(Limit::OptionCount);
    }
    if options.iter().any(|option| option.is_empty()) {
      return Err(Limit::BlankOption);
    }
    if options.iter().any(|option| option.chars().count() > OPTION_MAX) {
      return Err(Limit::LongOption);
    }
    if options
      .iter()
      .enumerate()
      .any(|(index, option)| options.iter().take(index).any(|earlier| earlier == option))
    {
      return Err(Limit::RepeatedOption);
    }
    Ok(Self {
      text: question.to_owned(),
      status: Some(AskStatus::Pending),
      answer: None,
      answer_message_id: None,
      actions: options
        .iter()
        .enumerate()
        .map(|(index, option)| AskAction {
          id: format!("option-{}", index.saturating_add(1)),
          label: (*option).to_owned(),
          outcome: None,
        })
        .collect(),
      detail: ask.detail.filter(|detail| !detail.trim().is_empty()),
      instruction_update: None,
    })
  }
}

/// The `ask_user` tool: a question with two to four short options; the person may also type their own answer.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AskUser;

impl Tool for AskUser {
  const NAME: &'static str = ASK_USER;
  type Args = Question;
  type Output = String;
  type Error = ToolExecutionError;

  fn description(&self) -> String {
    DESCRIPTION.to_owned()
  }

  fn parameters(&self) -> Value {
    json!({
      "type": "object",
      "properties": {
        "question": { "type": "string", "maxLength": QUESTION_MAX },
        "detail": { "type": "string", "maxLength": DETAIL_MAX },
        "options": {
          "type": "array",
          "items": { "type": "string", "minLength": 1, "maxLength": OPTION_MAX },
          "minItems": OPTIONS_MIN,
          "maxItems": OPTIONS_MAX,
          "uniqueItems": true
        }
      },
      "required": ["question", "options"],
      "additionalProperties": false
    })
  }

  async fn call(&self, _context: &mut ToolContext, args: Question) -> Result<String, ToolExecutionError> {
    AskBlock::try_from(args)
      .map(|_| SHOWN.to_owned())
      .map_err(|limit| ToolExecutionError::invalid_args(limit.to_string()))
  }
}

/// Stops the run at an `ask_user` call the tool accepted, so the person can answer it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct StopAtQuestion;

impl AgentHook for StopAtQuestion {
  async fn on_outcome(&self, _ctx: &HookContext, event: OutcomeEvent<'_>) -> OutcomeAction {
    if event.tool_name() == Some(ASK_USER) && event.tool_result().is_some_and(ToolResult::is_success) {
      OutcomeAction::stop(ASKED)
    } else {
      OutcomeAction::proceed()
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn question(arguments: Value) -> Question {
    serde_json::from_value(arguments).expect("ask_user arguments")
  }

  fn limit(arguments: Value) -> Option<Limit> {
    AskBlock::try_from(question(arguments)).err()
  }

  #[test]
  fn a_question_becomes_a_pending_ask_whose_actions_are_its_trimmed_options() {
    let ask = AskBlock::try_from(question(json!({"question": " What for? ", "options": [" Email", "Calendar "]}))).expect("an ask");
    assert_eq!(
      (
        ask.text.as_str(),
        ask.status,
        ask
          .actions
          .iter()
          .map(|action| (action.id.as_str(), action.label.as_str()))
          .collect::<Vec<_>>()
      ),
      (
        "What for?",
        Some(AskStatus::Pending),
        vec![("option-1", "Email"), ("option-2", "Calendar")]
      )
    );
  }

  #[test]
  fn a_blank_detail_is_left_out() {
    let ask = AskBlock::try_from(question(
      json!({"question": "What for?", "detail": "  ", "options": ["Email", "Calendar"]}),
    ))
    .expect("an ask");
    assert_eq!(ask.detail, None);
  }

  #[test]
  fn a_blank_question_breaks_a_limit() {
    assert_eq!(
      limit(json!({"question": "  ", "options": ["Email", "Calendar"]})),
      Some(Limit::BlankQuestion)
    );
  }

  #[test]
  fn a_question_past_its_length_breaks_a_limit() {
    assert_eq!(
      limit(json!({"question": "x".repeat(QUESTION_MAX + 1), "options": ["Email", "Calendar"]})),
      Some(Limit::LongQuestion)
    );
  }

  #[test]
  fn a_detail_past_its_length_breaks_a_limit() {
    assert_eq!(
      limit(json!({"question": "What for?", "detail": "x".repeat(DETAIL_MAX + 1), "options": ["Email", "Calendar"]})),
      Some(Limit::LongDetail)
    );
  }

  #[test]
  fn one_option_breaks_a_limit() {
    assert_eq!(
      limit(json!({"question": "What for?", "options": ["Email"]})),
      Some(Limit::OptionCount)
    );
  }

  #[test]
  fn five_options_break_a_limit() {
    assert_eq!(
      limit(json!({"question": "What for?", "options": ["A", "B", "C", "D", "E"]})),
      Some(Limit::OptionCount)
    );
  }

  #[test]
  fn a_blank_option_breaks_a_limit() {
    assert_eq!(
      limit(json!({"question": "What for?", "options": ["Email", " "]})),
      Some(Limit::BlankOption)
    );
  }

  #[test]
  fn an_option_past_its_length_breaks_a_limit() {
    assert_eq!(
      limit(json!({"question": "What for?", "options": ["Email", "x".repeat(OPTION_MAX + 1)]})),
      Some(Limit::LongOption)
    );
  }

  #[test]
  fn options_the_same_once_trimmed_break_a_limit() {
    assert_eq!(
      limit(json!({"question": "What for?", "options": ["Email", " Email"]})),
      Some(Limit::RepeatedOption)
    );
  }

  #[tokio::test]
  async fn the_tool_tells_the_model_which_limit_a_call_breaks() {
    let answered = AskUser
      .call(
        &mut ToolContext::default(),
        question(json!({"question": "What for?", "options": ["Email"]})),
      )
      .await;
    assert_eq!(
      answered.err().as_ref().and_then(ToolExecutionError::model_feedback),
      Some("Offer from 2 to 4 options.")
    );
  }
}
