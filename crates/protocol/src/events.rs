//! HTTP representations of a chat's live events and a space's runs: what a client following them receives as runs work.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::ThreadMessage;

/// Where a run is in its life.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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

/// Whose problem a failed run is: every kind but `output` is the person's provider account, key, plan or model choice; `output` is a
/// model that returned nothing usable.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum RunErrorRecovery {
  /// Open the model connections: connect a model or fix a key.
  Connection,
  /// Choose another model.
  Model,
}

/// Why a run failed, as the chat shows it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunError {
  /// What went wrong, for the person; never a provider's or the server's own diagnostics.
  pub summary: String,
  /// Whose problem it is, when known.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub kind: Option<RunErrorKind>,
  /// The action that fixes it, when one does.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub recovery: Option<RunErrorRecovery>,
  /// Whether the chat offers to run the reply again.
  pub retryable: bool,
}

/// A bot's run in a chat, as its events report it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunUpdate {
  /// The run's identifier.
  pub id: String,
  /// The bot running it.
  pub bot_id: String,
  /// Where it is now.
  pub status: RunState,
  /// Whether the chat shows the bot working on it.
  pub working: bool,
  /// Whether it waits on its person: an answer or a computer handed back.
  pub waiting_on_user: bool,
  /// Why it failed, for a failed run.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error: Option<RunError>,
}

/// What happened in a chat.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ChatEventKind {
  /// A message was written or changed; clients replace the message with the same identifier.
  Message {
    /// The message as it is now.
    message: Box<ThreadMessage>,
  },
  /// A run changed status.
  Run {
    /// The run as it is now.
    run: RunUpdate,
  },
  /// A run's reply grew; clients show the text as the reply's live bubble until the reply's message arrives.
  #[serde(rename_all = "camelCase")]
  Progress {
    /// The run writing the reply.
    run_id: String,
    /// The bot writing it.
    bot_id: String,
    /// The text added.
    delta: String,
  },
  /// The bot is thinking before it replies.
  #[serde(rename_all = "camelCase")]
  Thinking {
    /// The run.
    run_id: String,
    /// The bot.
    bot_id: String,
  },
  /// The chat was cleared: clients read its messages again.
  Cleared,
}

/// One event of a chat, under the chat's cursor: events arrive in cursor order, and a client that reconnects passes the last cursor
/// it saw as `after`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
// No `deny_unknown_fields`: serde does not support it beside `flatten`, and it rejects the event's own `type` tag.
#[serde(rename_all = "camelCase")]
pub struct ChatEvent {
  /// The event's cursor in its chat.
  pub cursor: i64,
  /// What happened.
  #[serde(flatten)]
  pub kind: ChatEventKind,
}

/// Where to follow a chat's events from.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, IntoParams)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct EventsQuery {
  /// Send the events after this cursor: the page's `cursor`, or the last event's cursor a client saw.
  pub after: i64,
}

/// What started a run.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum RunTrigger {
  /// A person's message.
  User,
  /// A routine's schedule, or a person running it now.
  Routine,
  /// Messages that waited for the run before it to end.
  Resume,
  /// A person's reaction to a message.
  Reaction,
  /// The bot's creation, which introduces it.
  Created,
}

/// Which runs of a space to list: those that work or wait, or each chat's latest settled run.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum RunsFilter {
  /// Runs that are queued, starting, running or waiting on a person, newest change first.
  Active,
  /// Each chat's latest completed, failed or cancelled run, newest first, for the 20 chats that settled last.
  Recent,
}

/// Which runs of a space to list.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, IntoParams)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct RunsQuery {
  /// The runs that work or wait, or the latest settled ones.
  pub filter: RunsFilter,
  /// Only runs in this status; a status the filter does not list answers no runs.
  #[serde(default)]
  pub status: Option<RunState>,
}

/// A run as a space's Activity lists it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunActivity {
  /// The run's identifier.
  pub run_id: String,
  /// The bot running it.
  pub bot_id: String,
  /// The bot's name.
  pub bot_name: String,
  /// The group chat it runs in; absent in the bot's own chat.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub group_id: Option<String>,
  /// The group chat's name; absent in the bot's own chat.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub group_name: Option<String>,
  /// The chat it runs in.
  pub thread_id: String,
  /// Where it is now.
  pub status: RunState,
  /// What started it.
  pub trigger: RunTrigger,
  /// What it was asked, on one line, at most 120 characters; empty for a bot's introduction.
  pub prompt_snippet: String,
  /// When it last changed, RFC 3339: when it settled, for a settled run.
  pub updated_at: String,
}

/// What changed in a space, as its change stream signals it: the client reads what it shows of that kind again.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SpaceChange {
  /// A run of the space changed status.
  Runs,
}

#[cfg(test)]
mod tests {
  use super::{ChatEvent, ChatEventKind};

  #[test]
  fn a_chat_event_decodes_from_what_it_encodes_to() {
    let event = ChatEvent {
      cursor: 7,
      kind: ChatEventKind::Thinking {
        run_id: "019b0a00-0000-7000-8000-000000000900".to_owned(),
        bot_id: "019b0a00-0000-7000-8000-000000000104".to_owned(),
      },
    };
    let encoded = serde_json::to_string(&event).expect("encode the event");
    assert_eq!(serde_json::from_str::<ChatEvent>(&encoded).expect("decode the event"), event);
  }
}
