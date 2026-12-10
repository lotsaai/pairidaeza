//! A chat's transcript as `/api/v1/chats/{id}/messages` answers: pages of messages, each a list of typed blocks.

use nsh_core::{
  element::{JsHost, JsIn, JsOwned, PropError, TsTypes},
  prelude::*,
};
use serde::{Deserialize, Serialize};

use crate::union::{declare, first};

/// Who wrote a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageRole {
  /// A person.
  User,
  /// A bot.
  Bot,
  /// The application.
  System,
}

/// The `kind` of a paragraph of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextKind {
  /// A paragraph of text.
  Text,
}

/// The `kind` of a line shown apart from the conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MetaKind {
  /// A line shown apart from the conversation.
  Meta,
}

/// The `kind` of a question a bot puts to the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AskKind {
  /// A question a bot puts to the person.
  Ask,
}

/// The `kind` of the work a bot did before it replied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepsKind {
  /// The work a bot did before it replied.
  Steps,
}

/// The `kind` of a status line a bot writes while it works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProgressKind {
  /// A status line a bot writes while it works.
  Progress,
}

/// A paragraph of text.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextBlock {
  /// Tells the block kinds apart.
  pub kind: TextKind,
  /// The text.
  pub text: String,
}

/// A line the transcript shows apart from the conversation, such as a notice.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MetaBlock {
  /// Tells the block kinds apart.
  pub kind: MetaKind,
  /// The line.
  pub text: String,
}

/// Whether the person has answered a bot's question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AskStatus {
  /// Waiting for an answer.
  Pending,
  /// Answered.
  Answered,
}

/// What an answered action came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AskOutcome {
  /// The action was carried out.
  Created,
  /// The action was cancelled.
  Cancelled,
}

/// One answer a question offers.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AskAction {
  /// The action's identity.
  pub id: String,
  /// What the button says.
  pub label: String,
  /// What the action came to, once answered.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub outcome: Option<AskOutcome>,
}

/// A change to a bot's instructions that a question asks the person to approve.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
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
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub undo_version_id: Option<String>,
}

/// A question a bot puts to the person, and the answer once given.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AskBlock {
  /// Tells the block kinds apart.
  pub kind: AskKind,
  /// The question.
  pub text: String,
  /// Whether it has been answered.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub status: Option<AskStatus>,
  /// The id of the answer given.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub answer: Option<String>,
  /// The message that records the answer.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub answer_message_id: Option<String>,
  /// The answers on offer.
  #[serde(default)]
  pub actions: Vec<AskAction>,
  /// What the person is asked to approve, in full.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub detail: Option<String>,
  /// A proposed change to a bot's instructions.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub instruction_update: Option<InstructionUpdate>,
}

/// How many calls of one step succeeded, failed, or were stopped before finishing.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepOutcomes {
  /// Calls that succeeded.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub succeeded: Option<u32>,
  /// Calls that failed.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub failed: Option<u32>,
  /// Calls stopped before they finished.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub stopped: Option<u32>,
}

/// One kind of tool call a bot made, and how many times.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
  /// What the tool did, as the transcript words it.
  pub label: String,
  /// How many calls, at least one.
  pub count: u32,
  /// What the bot wrote just before this step, kept out of its reply.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub note: Option<String>,
  /// How the calls ended.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub outcomes: Option<StepOutcomes>,
}

/// The work a bot did before it replied, collapsed into steps.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepsBlock {
  /// Tells the block kinds apart.
  pub kind: StepsKind,
  /// The steps, in order.
  pub steps: Vec<Step>,
  /// How long the work took, in milliseconds.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub duration_ms: Option<u64>,
}

/// A status line a bot writes while it works.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgressBlock {
  /// Tells the block kinds apart.
  pub kind: ProgressKind,
  /// The status.
  pub text: String,
  /// The text is the provider's tool status, not something the bot wrote.
  #[serde(default)]
  pub activity: bool,
  /// The person sees this text as the reply while it is written.
  #[serde(default)]
  pub shown: bool,
  /// The tools the bot is about to call.
  #[serde(default)]
  pub pending_tool_names: Vec<String>,
}

/// One piece of a message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MessageBlock {
  /// A paragraph of text.
  Text(TextBlock),
  /// A question a bot puts to the person; boxed so a question stays small beside the other blocks.
  Ask(Box<AskBlock>),
  /// The work a bot did before it replied.
  Steps(StepsBlock),
  /// A status line a bot writes while it works.
  Progress(ProgressBlock),
  /// A line shown apart from the conversation.
  Meta(MetaBlock),
}

impl JsValue for MessageBlock {
  fn ts_type(types: &mut TsTypes) -> String {
    let variants = [
      TextBlock::ts_type(types),
      AskBlock::ts_type(types),
      StepsBlock::ts_type(types),
      ProgressBlock::ts_type(types),
      MetaBlock::ts_type(types),
    ];
    declare(types, "MessageBlock", "One piece of a message.", &variants)
  }

  fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
    first(
      value,
      "MessageBlock",
      &[
        |v| TextBlock::from_js(v).map(Self::Text),
        |v| AskBlock::from_js(v).map(|block| Self::Ask(Box::new(block))),
        |v| StepsBlock::from_js(v).map(Self::Steps),
        |v| ProgressBlock::from_js(v).map(Self::Progress),
        |v| MetaBlock::from_js(v).map(Self::Meta),
      ],
    )
  }

  fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
    match self {
      Self::Text(block) => block.to_js(host),
      Self::Ask(block) => block.to_js(host),
      Self::Steps(block) => block.to_js(host),
      Self::Progress(block) => block.to_js(host),
      Self::Meta(block) => block.to_js(host),
    }
  }
}

/// The person who wrote a message, while they still have an account.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageAuthor {
  /// The person's identity.
  pub id: String,
  /// The person's name.
  pub name: String,
}

/// The message a reply answers, as the reply shows it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyPreview {
  /// Who wrote the message answered.
  pub role: MessageRole,
  /// The bot that wrote it.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub bot_id: Option<String>,
  /// The person that wrote it.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<MessageAuthor>,
  /// Whether the caller wrote it.
  #[serde(default)]
  pub mine: bool,
  /// What it says, shortened.
  pub text: String,
}

/// One message of a chat's transcript.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThreadMessage {
  /// The message's identity, a UUIDv7: identities sort in the order the messages were written.
  pub id: String,
  /// The chat it belongs to.
  pub thread_id: String,
  /// Who wrote it.
  pub role: MessageRole,
  /// What it says.
  pub blocks: Vec<MessageBlock>,
  /// The bot that wrote it.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub bot_id: Option<String>,
  /// The person that wrote it, while they still have an account.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<MessageAuthor>,
  /// Whether the caller wrote it: a message of the user's role that the caller authored.
  #[serde(default)]
  pub mine: bool,
  /// The message it answers.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reply_to_message_id: Option<String>,
  /// What the message answered says; absent when it was deleted.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reply_preview: Option<ReplyPreview>,
  /// When it was written, as an RFC 3339 timestamp.
  pub created_at: String,
}

/// Where a run is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunState {
  /// Waiting for a worker.
  Queued,
  /// Claimed by a worker that has not started it.
  Leased,
  /// The bot is working on it.
  Running,
  /// Waiting for the person to answer a question.
  WaitingInput,
  /// Waiting for the person to hand back a computer they took over.
  WaitingTakeover,
  /// Finished.
  Completed,
  /// Stopped by an error.
  Failed,
  /// Stopped by a person.
  Cancelled,
}

/// Whose problem a failed run is: every kind but `output` is the person's provider account, key, plan or model choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunErrorKind {
  /// The provider account is out of credit.
  Credit,
  /// The provider is rate limiting requests.
  Rate,
  /// The provider rejected the key.
  Auth,
  /// The provider cannot run this model.
  Model,
  /// The conversation or request is too large for the model.
  Context,
  /// The model returned nothing usable.
  Output,
}

/// The one action that fixes a failed run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunErrorRecovery {
  /// Open the model connections: connect a model or fix a key.
  Connection,
  /// Choose another model.
  Model,
}

/// Why a run failed, as the chat shows it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunError {
  /// What went wrong, for the person.
  pub summary: String,
  /// Whose problem it is, when known.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub kind: Option<RunErrorKind>,
  /// The action that fixes it, when one does.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub recovery: Option<RunErrorRecovery>,
  /// Whether the chat offers to run the reply again.
  pub retryable: bool,
}

/// A bot's run in a chat.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunUpdate {
  /// The run's identity.
  pub id: String,
  /// The bot running it.
  pub bot_id: String,
  /// Where it is now.
  pub status: RunState,
  /// Whether the chat shows the bot working on it.
  pub working: bool,
  /// Whether it waits on its person.
  pub waiting_on_user: bool,
  /// Why it failed, for a failed run.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error: Option<RunError>,
}

/// A page of a chat's transcript, newest message first, read together with the chat's event cursor and its runs.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagePage {
  /// The messages, newest first.
  pub messages: Vec<ThreadMessage>,
  /// The message to pass as `before` for the next older page; absent on the last page.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub next_cursor: Option<String>,
  /// The chat's newest event cursor when the page was read: its events after this one are new.
  pub cursor: u64,
  /// The chat's runs that are working or waiting on a person.
  pub runs: Vec<RunUpdate>,
  /// The chat's newest run, when it failed.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub failed_run: Option<RunUpdate>,
}

/// The `type` of an event that a message was written or changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageEventType {
  /// A message was written or changed.
  Message,
}

/// The `type` of an event that a run changed status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunEventType {
  /// A run changed status.
  Run,
}

/// The `type` of an event that a run's reply grew.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProgressEventType {
  /// A run's reply grew.
  Progress,
}

/// The `type` of an event that a bot thinks before it replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThinkingEventType {
  /// The bot is thinking.
  Thinking,
}

/// The `type` of an event that a chat was cleared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClearedEventType {
  /// The chat was cleared.
  Cleared,
}

/// A message was written or changed: it replaces the message with the same identity.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatMessageEvent {
  /// The event's cursor in its chat.
  pub cursor: u64,
  /// Tells the event kinds apart.
  #[serde(rename = "type")]
  pub kind: MessageEventType,
  /// The message as it is now.
  pub message: ThreadMessage,
}

/// A run changed status.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatRunEvent {
  /// The event's cursor in its chat.
  pub cursor: u64,
  /// Tells the event kinds apart.
  #[serde(rename = "type")]
  pub kind: RunEventType,
  /// The run as it is now.
  pub run: RunUpdate,
}

/// A run's reply grew: the chat shows the text as the reply until the reply's message arrives.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatProgressEvent {
  /// The event's cursor in its chat.
  pub cursor: u64,
  /// Tells the event kinds apart.
  #[serde(rename = "type")]
  pub kind: ProgressEventType,
  /// The run writing the reply.
  pub run_id: String,
  /// The bot writing it.
  pub bot_id: String,
  /// The text added.
  pub delta: String,
}

/// The bot is thinking before it replies.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatThinkingEvent {
  /// The event's cursor in its chat.
  pub cursor: u64,
  /// Tells the event kinds apart.
  #[serde(rename = "type")]
  pub kind: ThinkingEventType,
  /// The run.
  pub run_id: String,
  /// The bot.
  pub bot_id: String,
}

/// The chat was cleared: its messages are read again.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatClearedEvent {
  /// The event's cursor in its chat.
  pub cursor: u64,
  /// Tells the event kinds apart.
  #[serde(rename = "type")]
  pub kind: ClearedEventType,
}

/// One event of a chat (`GET /api/v1/chats/{id}/events`), in cursor order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChatEvent {
  /// A message was written or changed.
  Message(Box<ChatMessageEvent>),
  /// A run changed status.
  Run(ChatRunEvent),
  /// A run's reply grew.
  Progress(ChatProgressEvent),
  /// The bot is thinking.
  Thinking(ChatThinkingEvent),
  /// The chat was cleared.
  Cleared(ChatClearedEvent),
}

impl JsValue for ChatEvent {
  fn ts_type(types: &mut TsTypes) -> String {
    let variants = [
      ChatMessageEvent::ts_type(types),
      ChatRunEvent::ts_type(types),
      ChatProgressEvent::ts_type(types),
      ChatThinkingEvent::ts_type(types),
      ChatClearedEvent::ts_type(types),
    ];
    declare(types, "ChatEvent", "One event of a chat, in cursor order.", &variants)
  }

  fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
    first(
      value,
      "ChatEvent",
      &[
        |v| ChatMessageEvent::from_js(v).map(|event| Self::Message(Box::new(event))),
        |v| ChatRunEvent::from_js(v).map(Self::Run),
        |v| ChatProgressEvent::from_js(v).map(Self::Progress),
        |v| ChatThinkingEvent::from_js(v).map(Self::Thinking),
        |v| ChatClearedEvent::from_js(v).map(Self::Cleared),
      ],
    )
  }

  fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
    match self {
      Self::Message(event) => event.to_js(host),
      Self::Run(event) => event.to_js(host),
      Self::Progress(event) => event.to_js(host),
      Self::Thinking(event) => event.to_js(host),
      Self::Cleared(event) => event.to_js(host),
    }
  }
}

/// Decodes what the message endpoints answer with.
#[module]
pub struct TranscriptDecoder;

#[module]
impl TranscriptDecoder {
  /// Decodes `text` as a page of a transcript (`GET /api/v1/chats/{id}/messages`).
  pub fn page(text: String) -> Result<MessagePage, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Decodes `text` as one message (`POST /api/v1/chats/{id}/messages`).
  pub fn message(text: String) -> Result<ThreadMessage, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Decodes `text` as one event of a chat (the `data` of an event of `GET /api/v1/chats/{id}/events`).
  pub fn event(text: String) -> Result<ChatEvent, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use serde_json::{Value, json};

  use super::*;

  fn message_json(id: &str, blocks: Value) -> Value {
    json!({
      "id": id, "threadId": "chief", "role": "bot", "blocks": blocks, "botId": "chief",
      "createdAt": "2026-12-01T09:30:00Z"
    })
  }

  #[test]
  fn a_page_decodes_every_block_kind_and_keeps_its_cursor() {
    let blocks = json!([
      { "kind": "text", "text": "Done." },
      { "kind": "ask", "text": "Apply?", "status": "pending", "actions": [{ "id": "allow", "label": "Allow" }],
        "instructionUpdate": { "botId": "chief", "before": "a", "after": "b", "reason": "r" } },
      { "kind": "steps", "steps": [{ "label": "Searched", "count": 2, "outcomes": { "succeeded": 2 } }], "durationMs": 1200 },
      { "kind": "progress", "text": "Working", "activity": true },
      { "kind": "meta", "text": "Joined" }
    ]);
    let page = json!({
      "messages": [message_json("m2", blocks), message_json("m1", json!([]))], "nextCursor": "m1", "cursor": 7,
      "runs": [{ "id": "r1", "botId": "chief", "status": "running", "working": true, "waitingOnUser": false }]
    });
    let page = TranscriptDecoder::page(page.to_string()).unwrap();
    assert_eq!(page.next_cursor.as_deref(), Some("m1"));
    assert_eq!(page.messages.len(), 2);
    let kinds: Vec<&str> = page.messages[0]
      .blocks
      .iter()
      .map(|block| match block {
        MessageBlock::Text(_) => "text",
        MessageBlock::Ask(_) => "ask",
        MessageBlock::Steps(_) => "steps",
        MessageBlock::Progress(_) => "progress",
        MessageBlock::Meta(_) => "meta",
      })
      .collect();
    assert_eq!(kinds, ["text", "ask", "steps", "progress", "meta"]);
  }

  #[test]
  fn a_sent_message_decodes_with_its_reply_preview() {
    let mut sent = message_json("m3", json!([{ "kind": "text", "text": "👍" }]));
    sent["role"] = json!("user");
    sent["author"] = json!({ "id": "u1", "name": "Alex" });
    sent["mine"] = json!(true);
    sent["replyToMessageId"] = json!("m2");
    sent["replyPreview"] = json!({ "role": "bot", "botId": "chief", "text": "Done." });
    let message = TranscriptDecoder::message(sent.to_string()).unwrap();
    assert_eq!(message.reply_to_message_id.as_deref(), Some("m2"));
    assert!(message.mine);
    assert_eq!(message.reply_preview.map(|preview| preview.text), Some("Done.".to_owned()));
  }

  #[test]
  fn an_unknown_block_kind_or_field_is_refused() {
    let unknown = message_json("m1", json!([{ "kind": "image", "url": "x" }]));
    TranscriptDecoder::message(unknown.to_string()).unwrap_err();
    let mut extra = message_json("m1", json!([]));
    extra["extra"] = json!(1);
    TranscriptDecoder::message(extra.to_string()).unwrap_err();
  }

  #[test]
  fn each_chat_event_decodes_as_its_kind() {
    let message = json!({ "cursor": 8, "type": "message", "message": message_json("m4", json!([{ "kind": "text", "text": "Hi" }])) });
    let progress = json!({ "cursor": 9, "type": "progress", "runId": "r1", "botId": "chief", "delta": "He" });
    let run = json!({ "cursor": 10, "type": "run", "run": { "id": "r1", "botId": "chief", "status": "completed", "working": false, "waitingOnUser": false } });
    let cleared = json!({ "cursor": 11, "type": "cleared" });
    let kinds: Vec<&str> = [message, progress, run, cleared]
      .iter()
      .map(|event| match TranscriptDecoder::event(event.to_string()).unwrap() {
        ChatEvent::Message(_) => "message",
        ChatEvent::Run(_) => "run",
        ChatEvent::Progress(_) => "progress",
        ChatEvent::Thinking(_) => "thinking",
        ChatEvent::Cleared(_) => "cleared",
      })
      .collect();
    assert_eq!(kinds, ["message", "progress", "run", "cleared"]);
  }
}
