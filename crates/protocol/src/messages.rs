//! HTTP representations of a chat's transcript: messages, their typed blocks, and sending one.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use validator::{Validate, ValidationError};

use crate::RunUpdate;

/// The emoji a reaction is made of: a person's message whose only block is one of them, replying to the message it reacts to.
pub const MESSAGE_REACTIONS: [&str; 6] = ["👍", "👎", "❤️", "😂", "🎉", "😮"];

/// What a message says, case aside, when it is a person's Stop sent as text.
pub const STOP_WORDS: [&str; 2] = ["stop", "stop now"];

/// What the chat says once a Stop sent as text stopped its bots.
pub const STOPPED_NOTE: &str = "Stopped. Anything already done stays done.";

/// A user message holds at most this many blocks.
pub const MESSAGE_BLOCKS_MAX: u64 = 20;

/// A text block holds at most this many characters.
pub const MESSAGE_TEXT_MAX: usize = 100_000;

/// A page holds this many messages unless the request says otherwise.
pub const MESSAGES_PAGE_DEFAULT: u32 = 50;

/// A page holds at most this many messages.
pub const MESSAGES_PAGE_MAX: u32 = 100;

/// Who wrote a message.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum MessageRole {
  /// A person.
  User,
  /// A bot.
  Bot,
  /// The application.
  System,
}

/// A paragraph of text.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextBlock {
  /// The text.
  pub text: String,
}

/// A line the transcript shows apart from the conversation, such as a notice.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MetaBlock {
  /// The line.
  pub text: String,
}

/// Whether the person has answered a bot's question.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum AskStatus {
  /// Waiting for an answer.
  Pending,
  /// Answered.
  Answered,
}

/// What an answered action came to.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum AskOutcome {
  /// The action was carried out.
  Created,
  /// The action was cancelled.
  Cancelled,
}

/// One answer a question offers.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AskAction {
  /// The action's identifier.
  pub id: String,
  /// What the button says.
  pub label: String,
  /// What the action came to, once answered.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub outcome: Option<AskOutcome>,
}

/// A change to a bot's instructions that a question asks the person to approve.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstructionUpdate {
  /// The bot whose instructions change.
  pub bot_id: String,
  /// The instructions now.
  pub before: String,
  /// The instructions proposed.
  pub after: String,
  /// Why the bot proposes the change.
  pub reason: String,
  /// The saved version that restores the instructions, once the change is applied.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub undo_version_id: Option<String>,
}

/// A question a bot puts to the person, and the answer once given.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AskBlock {
  /// The question.
  pub text: String,
  /// Whether it has been answered.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub status: Option<AskStatus>,
  /// The answer given.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub answer: Option<String>,
  /// The message that records the answer.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub answer_message_id: Option<String>,
  /// The answers on offer.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub actions: Vec<AskAction>,
  /// What the person is asked to approve, in full.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub detail: Option<String>,
  /// A proposed change to a bot's instructions; boxed so a question stays small beside the other blocks.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub instruction_update: Option<Box<InstructionUpdate>>,
}

/// How many calls of one step succeeded, failed, or were stopped before finishing.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepOutcomes {
  /// Calls that succeeded.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub succeeded: Option<u32>,
  /// Calls that failed.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub failed: Option<u32>,
  /// Calls stopped before they finished.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub stopped: Option<u32>,
}

/// One kind of tool call a bot made, and how many times.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
  /// What the tool did, as the transcript words it.
  pub label: String,
  /// How many calls, at least one.
  pub count: u32,
  /// What the bot wrote just before this step, kept out of its reply.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub note: Option<String>,
  /// How the calls ended.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub outcomes: Option<StepOutcomes>,
}

/// The work a bot did before it replied, collapsed into steps.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepsBlock {
  /// The steps, in order.
  pub steps: Vec<Step>,
  /// How long the work took, in milliseconds.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub duration_ms: Option<u64>,
}

/// A status line a bot writes while it works.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgressBlock {
  /// The status.
  pub text: String,
  /// The text is the provider's tool status, not something the bot wrote.
  #[serde(default, skip_serializing_if = "is_false")]
  pub activity: bool,
  /// The person sees this text as the reply while it is written.
  #[serde(default, skip_serializing_if = "is_false")]
  pub shown: bool,
  /// The tools the bot is about to call.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub pending_tool_names: Vec<String>,
}

/// One piece of a message.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MessageBlock {
  /// A paragraph of text.
  Text(TextBlock),
  /// A question a bot puts to the person.
  Ask(AskBlock),
  /// The work a bot did before it replied.
  Steps(StepsBlock),
  /// A status line a bot writes while it works.
  Progress(ProgressBlock),
  /// A line shown apart from the conversation.
  Meta(MetaBlock),
}

impl MessageBlock {
  /// The block's kind as stored in plain text, for filters: `text`, `ask`, `steps`, `progress` or `meta`.
  #[must_use]
  pub fn kind(&self) -> &'static str {
    match self {
      Self::Text(_) => "text",
      Self::Ask(_) => "ask",
      Self::Steps(_) => "steps",
      Self::Progress(_) => "progress",
      Self::Meta(_) => "meta",
    }
  }

  /// The words a block says to the person, when it says any: a text block's text, or a question's.
  #[must_use]
  pub fn spoken(&self) -> Option<&str> {
    match self {
      Self::Text(block) => Some(&block.text),
      Self::Ask(block) => Some(&block.text),
      Self::Steps(_) | Self::Progress(_) | Self::Meta(_) => None,
    }
  }
}

/// The person who wrote a message, while they still have an account.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageAuthor {
  /// The person's identifier.
  pub id: String,
  /// The person's name.
  pub name: String,
}

/// The message a reply answers, as the reply shows it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyPreview {
  /// Who wrote the message answered.
  pub role: MessageRole,
  /// The bot that wrote it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub bot_id: Option<String>,
  /// The person that wrote it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<MessageAuthor>,
  /// Whether the caller wrote it.
  #[serde(default, skip_serializing_if = "is_false")]
  pub mine: bool,
  /// What it says, shortened.
  pub text: String,
}

/// One message of a chat's transcript.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThreadMessage {
  /// Message identifier, a UUIDv7: identifiers sort in the order the messages were written.
  pub id: String,
  /// The chat it belongs to.
  pub thread_id: String,
  /// Who wrote it.
  pub role: MessageRole,
  /// What it says.
  pub blocks: Vec<MessageBlock>,
  /// The bot that wrote it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub bot_id: Option<String>,
  /// The person that wrote it, while they still have an account.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<MessageAuthor>,
  /// Whether the caller wrote it: a message of the user's role that the caller authored.
  #[serde(default, skip_serializing_if = "is_false")]
  pub mine: bool,
  /// The message it answers.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reply_to_message_id: Option<String>,
  /// What the message answered says; absent when it was deleted.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reply_preview: Option<ReplyPreview>,
  /// When it was written, as an RFC 3339 timestamp.
  pub created_at: String,
}

/// A page of a chat's transcript, newest message first, read together with the chat's event cursor and its runs: a client follows the
/// chat's events after `cursor` and misses nothing that happened since the page was read.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagePage {
  /// The messages, newest first.
  pub messages: Vec<ThreadMessage>,
  /// The identifier to pass as `before` for the next older page; absent on the last page.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub next_cursor: Option<String>,
  /// The chat's newest event cursor when the page was read: follow the chat's events after it.
  pub cursor: i64,
  /// The chat's runs that are working or waiting on a person.
  pub runs: Vec<RunUpdate>,
  /// The chat's newest run, when it failed: the chat shows its failure until a later run starts.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub failed_run: Option<RunUpdate>,
}

/// Which page of a transcript to read.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, IntoParams, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct MessagesQuery {
  /// Return messages older than this one; the newest messages when absent.
  pub before: Option<String>,
  /// How many messages, 1 to 100; 50 when absent.
  #[validate(range(min = 1, max = MESSAGES_PAGE_MAX))]
  pub limit: Option<u32>,
}

/// A message to send. Its identifier is chosen by the sender, so sending the same message again changes nothing.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendMessage {
  /// The new message's identifier: a UUIDv7 made now, within five minutes of the server's clock.
  pub id: String,
  /// What it says: one to twenty text blocks.
  #[validate(length(min = 1, max = MESSAGE_BLOCKS_MAX), custom(function = text_blocks))]
  pub blocks: Vec<MessageBlock>,
  /// The message it answers, in the same chat.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reply_to_message_id: Option<String>,
}

impl SendMessage {
  /// Trims the text of each block before validation.
  pub fn normalize(&mut self) {
    for block in &mut self.blocks {
      if let MessageBlock::Text(text) = block {
        text.text = text.text.trim().to_owned();
      }
    }
  }

  /// The emoji this message reacts with: one block of one of [`MESSAGE_REACTIONS`], replying to another message.
  #[must_use]
  pub fn reaction(&self) -> Option<&str> {
    self.reply_to_message_id.as_ref()?;
    match self.blocks.as_slice() {
      [MessageBlock::Text(text)] => MESSAGE_REACTIONS.into_iter().find(|emoji| *emoji == text.text),
      _ => None,
    }
  }

  /// Whether the message is a person's Stop sent as text: one of [`STOP_WORDS`] and nothing else.
  #[must_use]
  pub fn is_stop(&self) -> bool {
    match self.blocks.as_slice() {
      [MessageBlock::Text(text)] => STOP_WORDS.iter().any(|word| text.text.trim().eq_ignore_ascii_case(word)),
      _ => false,
    }
  }

  /// The message's text, its blocks' words joined by blank lines.
  #[must_use]
  pub fn text(&self) -> String {
    self.blocks.iter().filter_map(MessageBlock::spoken).collect::<Vec<_>>().join("\n\n")
  }
}

/// An answer to a bot's question: one of the actions it offers.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnswerAsk {
  /// The chosen action's identifier.
  #[validate(length(min = 1))]
  pub action_id: String,
}

/// A person sends text only: every block is a non-empty text block of at most [`MESSAGE_TEXT_MAX`] characters.
fn text_blocks(blocks: &[MessageBlock]) -> Result<(), ValidationError> {
  let sendable = |block: &MessageBlock| match block {
    MessageBlock::Text(text) => !text.text.is_empty() && text.text.chars().count() <= MESSAGE_TEXT_MAX,
    MessageBlock::Ask(_) | MessageBlock::Steps(_) | MessageBlock::Progress(_) | MessageBlock::Meta(_) => false,
  };
  if blocks.iter().all(sendable) {
    Ok(())
  } else {
    Err(ValidationError::new("text_blocks"))
  }
}

fn is_false(value: &bool) -> bool {
  !*value
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn send(blocks: Vec<MessageBlock>) -> SendMessage {
    SendMessage {
      id: "018f0000-0000-7000-8000-000000000000".into(),
      blocks,
      reply_to_message_id: None,
    }
  }

  fn text(text: &str) -> MessageBlock {
    MessageBlock::Text(TextBlock { text: text.into() })
  }

  #[test]
  fn blocks_are_tagged_by_kind_and_keep_only_what_they_set() {
    let ask = MessageBlock::Ask(AskBlock {
      text: "Shall I?".into(),
      status: Some(AskStatus::Answered),
      answer: Some("Yes".into()),
      answer_message_id: Some("m".into()),
      actions: vec![AskAction {
        id: "go".into(),
        label: "Go".into(),
        outcome: Some(AskOutcome::Created),
      }],
      detail: None,
      instruction_update: None,
    });
    let wire = json!({
      "kind": "ask", "text": "Shall I?", "status": "answered", "answer": "Yes", "answerMessageId": "m",
      "actions": [{ "id": "go", "label": "Go", "outcome": "created" }]
    });
    assert_eq!(serde_json::to_value(&ask).unwrap(), wire);
    assert_eq!(serde_json::from_value::<MessageBlock>(wire).unwrap(), ask);

    let steps = json!({ "kind": "steps", "steps": [{ "label": "Read files", "count": 2, "outcomes": { "succeeded": 2 } }] });
    assert!(matches!(
      serde_json::from_value::<MessageBlock>(steps).unwrap(),
      MessageBlock::Steps(_)
    ));
    let progress = json!({ "kind": "progress", "text": "Working" });
    assert_eq!(
      serde_json::to_value(serde_json::from_value::<MessageBlock>(progress.clone()).unwrap()).unwrap(),
      progress
    );
    serde_json::from_value::<MessageBlock>(json!({ "kind": "text", "text": "a", "extra": 1 })).unwrap_err();
    serde_json::from_value::<MessageBlock>(json!({ "kind": "chart", "text": "a" })).unwrap_err();
  }

  #[test]
  fn a_person_sends_one_to_twenty_non_empty_text_blocks() {
    let mut padded = send(vec![text("  hello  ")]);
    padded.normalize();
    assert_eq!(padded.blocks, [text("hello")]);
    padded.validate().unwrap();

    assert!(send(vec![]).validate().is_err());
    let mut blank = send(vec![text("   ")]);
    blank.normalize();
    assert!(blank.validate().is_err());
    assert!(send(vec![text("a"); 21]).validate().is_err());
    assert!(send(vec![text(&"x".repeat(MESSAGE_TEXT_MAX + 1))]).validate().is_err());
    assert!(
      send(vec![MessageBlock::Meta(MetaBlock { text: "notice".into() })])
        .validate()
        .is_err()
    );
  }

  #[test]
  fn a_page_holds_one_to_a_hundred_messages() {
    let query = |limit| MessagesQuery { before: None, limit };
    query(None).validate().unwrap();
    query(Some(100)).validate().unwrap();
    assert!(query(Some(0)).validate().is_err());
    assert!(query(Some(101)).validate().is_err());
  }

  #[test]
  fn blocks_say_their_kind_and_their_words() {
    assert_eq!(text("a").kind(), "text");
    assert_eq!(text("a").spoken(), Some("a"));
    let meta = MessageBlock::Meta(MetaBlock { text: "n".into() });
    assert_eq!((meta.kind(), meta.spoken()), ("meta", None));
  }
}
