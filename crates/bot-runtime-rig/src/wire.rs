//! The runtime's data as the application's API shows it: a message as one person reads it, a run as a chat shows it, and the short
//! previews of what a message says.

use std::{
  collections::HashMap,
  error::Error as StdError,
  fmt::{self, Display, Formatter},
  result::Result as StdResult,
};

use bot_runtime::{ActivityRun, BotId, Error, PersonId, Result, RunFailure, RunId, RunSummary, TranscriptEntry};
use protocol::{MessageAuthor, MessageBlock, MessageRole, ReplyPreview, RunActivity, RunState, RunTrigger, RunUpdate, ThreadMessage};

use crate::{rules, turn::Heard};

/// How many characters a reply's preview of the message it answers keeps.
const REPLY_PREVIEW_CHARS: usize = 200;

/// How many characters Activity keeps of what a run was asked.
const PROMPT_SNIPPET_CHARS: usize = 120;

/// A host's answer, with its failure as the runtime's.
pub(crate) trait Hosted<T> {
  /// The answer, or the host's failure as [`Error::Host`].
  fn hosted(self) -> Result<T>;
}

impl<T, E: StdError + Send + Sync + 'static> Hosted<T> for StdResult<T, E> {
  fn hosted(self) -> Result<T> {
    self.map_err(|error| Error::Host(Box::new(error)))
  }
}

/// A stored message as one person reads it: whether it and the message it answers are theirs follows the reader.
pub(crate) struct ReadBy<'a> {
  /// The message.
  pub(crate) entry: TranscriptEntry,
  /// The person who reads it.
  pub(crate) person: &'a PersonId,
}

impl ReadBy<'_> {
  /// Whether a message is the reader's: a user's message that the reader wrote.
  fn is_mine(&self, role: MessageRole, author: Option<&PersonId>) -> bool {
    role == MessageRole::User && author == Some(self.person)
  }
}

impl TryFrom<ReadBy<'_>> for ThreadMessage {
  type Error = Error;

  fn try_from(read: ReadBy<'_>) -> Result<Self> {
    let mine = read.is_mine(read.entry.message.role, read.entry.message.author.as_ref());
    let quoted_mine = read
      .entry
      .quoted
      .as_ref()
      .is_some_and(|quoted| read.is_mine(quoted.role, quoted.author.as_ref()));
    let TranscriptEntry {
      message,
      author_name,
      quoted,
    } = read.entry;
    let author = |id: Option<PersonId>, name: Option<String>| id.zip(name).map(|(id, name)| MessageAuthor { id: id.to_string(), name });
    Ok(Self {
      id: message.id.to_string(),
      thread_id: message.thread_id.to_string(),
      role: message.role,
      mine,
      author: author(message.author, author_name),
      blocks: message.blocks,
      bot_id: message.bot_id.map(|bot| bot.to_string()),
      reply_to_message_id: message.reply_to.map(|id| id.to_string()),
      reply_preview: quoted.map(|quoted| ReplyPreview {
        role: quoted.role,
        bot_id: quoted.bot.map(|bot| bot.to_string()),
        mine: quoted_mine,
        author: author(quoted.author, quoted.author_name),
        text: Snippet(&quoted.blocks).to_string(),
      }),
      created_at: message.created_at.to_string(),
    })
  }
}

/// The first words a message says, on one line, cut to the length of a reply's preview.
struct Snippet<'a>(&'a [MessageBlock]);

impl Display for Snippet<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    let words = self.0.iter().find_map(MessageBlock::spoken).unwrap_or_default();
    Line(words, REPLY_PREVIEW_CHARS).fmt(f)
  }
}

/// Words on one line, cut to `.1` characters with an ellipsis.
struct Line<'a>(&'a str, usize);

impl Display for Line<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    let Self(words, max) = *self;
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
      return f.write_str(&line);
    }
    let cut: String = line.chars().take(max.saturating_sub(1)).collect();
    write!(f, "{cut}…")
  }
}

/// A run as a space's Activity lists it.
pub(crate) struct Listed(pub(crate) ActivityRun);

impl From<Listed> for RunActivity {
  fn from(Listed(run): Listed) -> Self {
    let group = run.group_name.is_some();
    Self {
      run_id: run.id.to_string(),
      bot_id: run.bot.to_string(),
      bot_name: run.bot_name,
      group_id: group.then(|| run.thread.to_string()),
      group_name: run.group_name,
      thread_id: run.thread.to_string(),
      status: run.status,
      trigger: run.trigger,
      prompt_snippet: Line(&run.prompt, PROMPT_SNIPPET_CHARS).to_string(),
      updated_at: run.changed_at.to_string(),
    }
  }
}

/// A message as a bot's turn reads it.
#[derive(Clone, Debug)]
pub(crate) struct Said(pub(crate) TranscriptEntry);

impl Said {
  /// The message as a run hears it: a person's under their name, another bot's under its name in `names`, by bot identifier.
  pub(crate) fn heard(self, names: &HashMap<BotId, String>) -> Heard {
    let TranscriptEntry {
      message,
      author_name,
      quoted,
    } = self.0;
    let author = match message.role {
      MessageRole::User => author_name.filter(|_| message.author.is_some()),
      MessageRole::Bot => message.bot_id.as_ref().and_then(|id| names.get(id)).cloned(),
      MessageRole::System => None,
    };
    Heard {
      message,
      author,
      quoted: quoted.map(|quoted| Snippet(&quoted.blocks).to_string()),
    }
  }
}

/// A run as a chat shows it: working, waiting on its person, or failed with what fixes it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
  /// The run.
  pub(crate) id: RunId,
  /// Its bot.
  pub(crate) bot: BotId,
  /// Its status.
  pub(crate) status: RunState,
  /// What started it.
  pub(crate) trigger: RunTrigger,
  /// Why it failed last, while it has failed.
  pub(crate) failure: Option<RunFailure>,
}

impl From<RunSummary> for Shown {
  fn from(run: RunSummary) -> Self {
    Self {
      id: run.id,
      bot: run.bot,
      status: run.status,
      trigger: run.trigger,
      failure: run.failure,
    }
  }
}

impl From<Shown> for RunUpdate {
  fn from(run: Shown) -> Self {
    Self {
      id: run.id.to_string(),
      bot_id: run.bot.to_string(),
      status: run.status,
      working: rules::is_working(run.status),
      waiting_on_user: rules::is_waiting_on_user(run.status),
      error: (run.status == RunState::Failed).then(|| run.failure.unwrap_or(RunFailure::Internal).error(rules::is_retryable(run.trigger))),
    }
  }
}
