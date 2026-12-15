//! The rules of a thread's conversation, over a host's store: what a person's message starts, how a question is answered, what a
//! reaction wakes, and how a thread's runs are queued and stopped.

use std::time::Duration;

use bot_runtime::{
  BotId, BotMessage, BotRun, CANCELLABLE, Error, Host, LockedThread, MessageId, NewRun, Page, PersonId, PersonMessage, Reach, Result, Run,
  RunId, Sent, Store, ThreadEvent, ThreadId, TranscriptEntry,
};
use futures_util::TryStreamExt;
use jiff::Timestamp;
use protocol::{
  AskStatus, Chat, MESSAGE_REACTIONS, MESSAGES_PAGE_DEFAULT, MessageBlock, MessageRole, MessagesQuery, RunState, RunTrigger, STOPPED_NOTE,
  SendMessage, TextBlock, ThreadMessage,
};
use uuid::Uuid;

use crate::{
  rules,
  runtime::RigRuntime,
  wire::{Hosted, ReadBy},
};

/// How many messages after a reacted-to message may be reactions for the reaction to still wake the bot.
const REACTIONS_AFTER_MAX: u32 = 50;

/// How far a new message's identifier may be from the clock, in milliseconds.
const ID_CLOCK_WINDOW_MILLIS: u128 = 5 * 60 * 1000;

/// How long after a reaction turn another reaction to the same bot starts none.
const REACTION_COOLDOWN: Duration = Duration::from_secs(30);

/// A store of the host `H`: its session, or a unit of work on one.
pub(crate) trait StoreOf<H: Host>: Store<Error = H::Error, Caller = H::Caller> {}

impl<H: Host, S: Store<Error = H::Error, Caller = H::Caller>> StoreOf<H> for S {}

/// A message a person just sent, inside the unit of work that sent it: into which locked thread, as whom, and its identifier.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Posted<'a> {
  /// The thread the message went into, locked by the sending unit of work.
  pub(crate) thread: &'a LockedThread,
  /// Where the sender reaches the thread, and as which person.
  pub(crate) reach: &'a Reach,
  /// The identifier of the message just sent.
  pub(crate) message: MessageId,
}

/// How a question is answered: with one of the actions it offers, or in the person's own words in the message `message_id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
  /// An action the question offers.
  Action(String),
  /// The person's own words.
  Text {
    /// What they wrote.
    text: String,
    /// The message that wrote it.
    message_id: String,
  },
}

/// A transcript page, newest message first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TranscriptPage {
  /// The messages, newest first.
  pub(crate) messages: Vec<ThreadMessage>,
  /// The identifier to pass as `before` for the next older page; absent on the last page.
  pub(crate) next_cursor: Option<String>,
}

/// What a person's message to a bot of a thread started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Queued {
  /// A new run.
  Run(RunId),
  /// Nothing new: a busy run of the bot takes the message, now or once it ends.
  Held,
  /// Nothing: the message already started a run.
  Nothing,
}

impl<H: Host> RigRuntime<H> {
  /// The statuses for which `holds` answers yes.
  pub(crate) fn statuses(holds: fn(RunState) -> bool) -> Vec<RunState> {
    rules::STATUSES.into_iter().filter(|status| holds(*status)).collect()
  }

  /// The run a person's message to a bot of a locked thread gives it.
  pub(crate) fn run_for<'a>(thread: &LockedThread, bot: &BotId, person: &'a PersonId, trigger: RunTrigger) -> NewRun<'a> {
    NewRun {
      run: Run::new(RunId::from(Uuid::now_v7()), thread.id, *bot),
      person,
      trigger,
      source: None,
      prompt: None,
      may_stay_silent: false,
      retry_of: None,
      fired: None,
      pin: None,
    }
  }

  /// The bots a group message is for: the ones it mentions by `@name`, else the bot whose message it replies to, else every member,
  /// each of which may then stay silent.
  pub(crate) async fn group_targets<S: StoreOf<H>>(
    store: &S,
    thread: &ThreadId,
    text: &str,
    reply_to: Option<MessageId>,
  ) -> Result<Vec<(BotId, bool)>> {
    let members = store.members(thread).await.hosted()?;
    let lower = text.to_lowercase();
    let mentioned: Vec<(BotId, bool)> = members
      .iter()
      .filter(|member| lower.contains(&format!("@{}", member.name.to_lowercase())))
      .map(|member| (member.bot, false))
      .collect();
    if !mentioned.is_empty() {
      return Ok(mentioned);
    }
    if let Some(parent) = reply_to
      && let Some(writer) = store.writer(thread, parent).await.hosted()?
      && writer.role == MessageRole::Bot
      && let Some(bot) = writer.bot
      && members.iter().any(|member| member.bot == bot)
    {
      return Ok(vec![(bot, false)]);
    }
    Ok(members.into_iter().map(|member| (member.bot, true)).collect())
  }

  /// Whether a message to `targets` must be refused until the caller connects a model: they need one, and some targeted bot does not
  /// run its own model on a connection of theirs.
  pub(crate) async fn model_missing<S: StoreOf<H>>(
    store: &S,
    caller: &H::Caller,
    reach: &Reach,
    targets: &[(BotId, bool)],
  ) -> Result<bool> {
    if !store.needs_model(&reach.person, &reach.space).await.hosted()? {
      return Ok(false);
    }
    for (bot, _) in targets {
      let Some(bot) = store.bot(caller, bot).await.hosted()? else {
        continue;
      };
      if !store.runs_own_model(&reach.person, &reach.space, &bot).await.hosted()? {
        return Ok(true);
      }
    }
    Ok(false)
  }

  /// Appends `event`, of `run` when it belongs to one, to the log of a thread the unit of work locked.
  pub(crate) async fn log<S: StoreOf<H>>(store: &S, thread: &ThreadId, run: Option<RunId>, event: &ThreadEvent) -> Result<()> {
    store.append(thread, run, event).await.hosted()?.ok_or(Error::NotFound)?;
    Ok(())
  }

  /// Answers the question `ask` the poster's run waits on with their words, and queues that run again. Answers whether it was queued.
  async fn answer_in<S: StoreOf<H>>(store: &S, posted: &Posted<'_>, ask: MessageId, words: &str) -> Result<bool> {
    let Posted { thread, reach, message } = *posted;
    let answer = Answer::Text {
      text: words.to_owned(),
      message_id: message.to_string(),
    };
    Self::answer_question(store, reach, &thread.id, ask, answer).await?;
    Self::log(store, &thread.id, None, &ThreadEvent::Message { message: ask }).await?;
    Ok(Self::resume_answered(store, &thread.id, ask, &reach.person).await?.is_some())
  }

  /// A person's text: an answer to the question their run waits on, else a run (or steering) for each targeted bot.
  pub(crate) async fn converse<S: StoreOf<H>>(store: &S, posted: &Posted<'_>, text: &str, targets: &[(BotId, bool)]) -> Result<()> {
    let Posted { thread, reach, message } = *posted;
    let mut answered = None;
    if let Some(waiting) = store.waiting_ask(&thread.id, &reach.person).await.hosted()?
      && targets.iter().any(|(target, _)| *target == waiting.bot)
    {
      Self::answer_in(store, posted, waiting.ask, text).await?;
      answered = Some(waiting.bot);
    }
    for (bot, optional) in targets {
      if answered.as_ref() == Some(bot) {
        continue;
      }
      let run = NewRun {
        source: Some(message),
        may_stay_silent: *optional,
        ..Self::run_for(thread, bot, &reach.person, RunTrigger::User)
      };
      Self::queue_message(store, &run).await?;
    }
    Ok(())
  }

  /// A reaction to a message: it wakes the bot that wrote it only when it is the bot's newest message, the bot is idle and answered no
  /// reaction within the cooldown; a thumbs-up answers the question the message asks.
  pub(crate) async fn react<S: StoreOf<H>>(store: &S, posted: &Posted<'_>, target: MessageId, emoji: &str) -> Result<()> {
    let Posted { thread, reach, message } = *posted;
    let Some(writer) = store.writer(&thread.id, target).await.hosted()? else {
      return Ok(());
    };
    let (MessageRole::Bot, Some(bot)) = (writer.role, writer.bot) else {
      return Ok(());
    };
    if emoji == "👍"
      && let Some(waiting) = store.waiting_ask(&thread.id, &reach.person).await.hosted()?
      && waiting.bot == bot
      && waiting.ask == target
    {
      Self::answer_in(store, posted, waiting.ask, emoji).await?;
      return Ok(());
    }
    if !Self::only_reactions_after(store, &thread.id, target).await?
      || store.busy(&thread.id, &bot, &Self::statuses(rules::holds_queue)).await.hosted()?
      || store.recent_reaction(&thread.id, &bot, REACTION_COOLDOWN).await.hosted()?
    {
      return Ok(());
    }
    let run = NewRun {
      source: Some(message),
      may_stay_silent: true,
      ..Self::run_for(thread, &bot, &reach.person, RunTrigger::Reaction)
    };
    Self::queue(store, &run).await?;
    Ok(())
  }

  /// Stops a locked thread's runs and leaves a note from the first bot it stopped.
  pub(crate) async fn stop_in<S: StoreOf<H>>(store: &S, thread: &LockedThread) -> Result<()> {
    let stopped = Self::cancel_thread(store, &thread.id).await?;
    let Some(first) = stopped.first() else {
      return Ok(());
    };
    let id = MessageId::from(Uuid::now_v7());
    let blocks = [MessageBlock::Text(TextBlock {
      text: STOPPED_NOTE.to_owned(),
    })];
    let note = BotMessage {
      id,
      thread: &thread.id,
      space: &thread.space,
      bot: &first.bot,
      run: None,
      blocks: &blocks,
      tool_history: &[],
      partial: false,
    };
    if !store.write_reply(&note).await.hosted()? {
      return Err(Error::NotFound);
    }
    Self::log(store, &thread.id, None, &ThreadEvent::Message { message: id }).await
  }

  /// Starts the work a person's message gives a bot of a thread the caller has locked: steering for the bot's busy run, or a new run.
  pub(crate) async fn queue_message<S: StoreOf<H>>(store: &S, run: &NewRun<'_>) -> Result<Queued> {
    let (thread, bot) = (run.run.thread(), run.run.bot());
    if store.busy(thread, bot, &Self::statuses(rules::holds_queue)).await.hosted()? {
      if let Some(source) = run.source {
        store.hold(source, thread, bot, run.person).await.hosted()?;
      }
      return Ok(Queued::Held);
    }
    Ok(if Self::queue(store, run).await? {
      Queued::Run(run.run.id())
    } else {
      Queued::Nothing
    })
  }

  /// Opens a task and queues its run in a thread the caller has locked, and tells the thread's followers. Answers whether it was
  /// queued: not when its source message or the run it retries already started one.
  pub(crate) async fn queue<S: StoreOf<H>>(store: &S, run: &NewRun<'_>) -> Result<bool> {
    if !store.queue(run).await.hosted()? {
      return Ok(false);
    }
    let queued = ThreadEvent::Run {
      run: run.run.id(),
      bot: *run.run.bot(),
      status: run.run.status(),
      trigger: run.trigger,
      failure: None,
    };
    Self::log(store, run.run.thread(), Some(run.run.id()), &queued).await?;
    Ok(true)
  }

  /// Stops every run of a thread the caller has locked that works or waits, with the messages held for them. Answers the runs it
  /// stopped with their bots.
  pub(crate) async fn cancel_thread<S: StoreOf<H>>(store: &S, thread: &ThreadId) -> Result<Vec<BotRun>> {
    let cancelled = store.cancel_thread(thread, CANCELLABLE).await.hosted()?;
    for run in &cancelled {
      let changed = ThreadEvent::Run {
        run: run.id,
        bot: run.bot,
        status: RunState::Cancelled,
        trigger: RunTrigger::User,
        failure: None,
      };
      Self::log(store, thread, Some(run.id), &changed).await?;
    }
    store.forget_held(thread).await.hosted()?;
    Ok(cancelled)
  }

  /// Queues again the run waiting on the answer to the question `ask`, when `person` is the person it waits on. Answers the run and
  /// its bot.
  pub(crate) async fn resume_answered<S: StoreOf<H>>(
    store: &S,
    thread: &ThreadId,
    ask: MessageId,
    person: &PersonId,
  ) -> Result<Option<BotRun>> {
    let Some(run) = store.resume_answered(thread, ask, person).await.hosted()? else {
      return Ok(None);
    };
    let queued = ThreadEvent::Run {
      run: run.id,
      bot: run.bot,
      status: RunState::Queued,
      trigger: RunTrigger::User,
      failure: None,
    };
    Self::log(store, thread, Some(run.id), &queued).await?;
    Ok(Some(run))
  }

  /// Whether every message of a thread after `after` is a reaction, so a reaction to `after` still answers the newest turn.
  async fn only_reactions_after<S: StoreOf<H>>(store: &S, thread: &ThreadId, after: MessageId) -> Result<bool> {
    let messages = store
      .messages_after(thread, after, REACTIONS_AFTER_MAX.saturating_add(1))
      .await
      .hosted()?;
    if u32::try_from(messages.len()).unwrap_or(u32::MAX) > REACTIONS_AFTER_MAX {
      return Ok(false);
    }
    Ok(messages.iter().all(|message| {
      message.role == MessageRole::User
        && message.reply_to.is_some()
        && matches!(message.blocks.as_slice(), [MessageBlock::Text(text)] if MESSAGE_REACTIONS.contains(&text.text.as_str()))
    }))
  }

  /// A page of the transcript of a thread the caller reaches as `reach`, newest message first.
  pub(crate) async fn page_in<S: StoreOf<H>>(store: &S, reach: &Reach, thread: &ThreadId, query: MessagesQuery) -> Result<TranscriptPage> {
    let before = query.before.as_deref().map(MessageId::parse).transpose()?;
    let limit = query.limit.unwrap_or(MESSAGES_PAGE_DEFAULT);
    // One more than the page, to learn whether an older page exists.
    let page = Page {
      before,
      limit: limit.saturating_add(1),
    };
    let entries: Vec<TranscriptEntry> = store.transcript(thread, page).try_collect().await.hosted()?;
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let older = entries.len() > limit;
    let messages = entries
      .into_iter()
      .take(limit)
      .map(|entry| {
        ThreadMessage::try_from(ReadBy {
          entry,
          person: &reach.person,
        })
      })
      .collect::<Result<Vec<_>>>()?;
    let next_cursor = messages.last().filter(|_| older).map(|oldest: &ThreadMessage| oldest.id.clone());
    Ok(TranscriptPage { messages, next_cursor })
  }

  /// Stores a person's message in a thread they reach as `reach`. An identifier this person already stored in this thread answers
  /// that message and stores nothing.
  pub(crate) async fn post<S: StoreOf<H>>(store: &S, reach: &Reach, thread: &ThreadId, request: SendMessage) -> Result<Sent> {
    let id = MessageId::parse(&request.id)?;
    let reply_to = request.reply_to_message_id.as_deref().map(MessageId::parse).transpose()?;
    if let Some(earlier) = Self::earlier(store, reach, thread, id).await? {
      return Ok(Sent {
        message: earlier,
        created: false,
      });
    }
    // A clock before 1970 reads as 0, which no new identifier is near.
    let now = u64::try_from(Timestamp::now().as_millisecond()).unwrap_or_default();
    if u128::from(now.abs_diff(id.unix_millis())) > ID_CLOCK_WINDOW_MILLIS {
      return Err(Error::MessageIdClock);
    }
    let message = PersonMessage {
      id,
      thread,
      space: &reach.space,
      person: &reach.person,
      blocks: &request.blocks,
      reply_to,
    };
    let created = store.insert_message(&message).await.hosted()?;
    // Read it back: it is the stored message, whether this request or a concurrent one with the same identifier stored it. None means
    // the reply names no message of this thread, so nothing was stored.
    let message = Self::earlier(store, reach, thread, id).await?.ok_or(Error::InvalidRelationship)?;
    Ok(Sent { message, created })
  }

  /// The message already stored under `id`, when it is this person's in this thread; another message's identifier is taken.
  async fn earlier<S: StoreOf<H>>(store: &S, reach: &Reach, thread: &ThreadId, id: MessageId) -> Result<Option<ThreadMessage>> {
    let Some(entry) = store.message(id).await.hosted()? else {
      return Ok(None);
    };
    if entry.message.thread_id != *thread || entry.message.author != Some(reach.person) {
      return Err(Error::MessageIdTaken);
    }
    ThreadMessage::try_from(ReadBy {
      entry,
      person: &reach.person,
    })
    .map(Some)
  }

  /// Answers a bot's question in a thread the caller reaches as `reach`: with one of the actions it offers, or in the person's own
  /// words. The question records the answer and the `ask_user` call that asked it gets the answer as its result. Answering again with
  /// the same answer changes nothing; a question already answered otherwise keeps its answer.
  pub(crate) async fn answer_question<S: StoreOf<H>>(
    store: &S,
    reach: &Reach,
    thread: &ThreadId,
    id: MessageId,
    answer: Answer,
  ) -> Result<ThreadMessage> {
    let mut entry = store
      .message(id)
      .await
      .hosted()?
      .filter(|entry| entry.message.thread_id == *thread)
      .ok_or(Error::NotFound)?;
    let question = entry
      .message
      .blocks
      .iter_mut()
      .find_map(|block| match block {
        MessageBlock::Ask(ask) => Some(ask),
        _ => None,
      })
      .ok_or(Error::NotAsked)?;
    let (given, answer_message_id, result) = match answer {
      Answer::Action(action) => {
        let label = question
          .actions
          .iter()
          .find(|offered| offered.id == action)
          .ok_or(Error::NotAsked)?
          .label
          .clone();
        (action, None, label)
      }
      Answer::Text { text, message_id } => (text.clone(), Some(message_id), text),
    };
    let read = |entry| {
      ThreadMessage::try_from(ReadBy {
        entry,
        person: &reach.person,
      })
    };
    match question.answer.as_deref() {
      Some(earlier) if earlier == given => return read(entry),
      Some(_) => return Err(Error::AlreadyAnswered),
      None => {}
    }
    question.status = Some(AskStatus::Answered);
    question.answer = Some(given);
    question.answer_message_id = answer_message_id;
    if let Some(exchange) = entry
      .message
      .tool_history
      .iter_mut()
      .rev()
      .find(|exchange| exchange.result.is_none())
    {
      exchange.result = Some(result);
    }
    if !store
      .update_message(thread, id, &entry.message.blocks, &entry.message.tool_history)
      .await
      .hosted()?
    {
      return Err(Error::NotFound);
    }
    read(entry)
  }

  /// The caller's chat `id`.
  pub(crate) async fn chat<S: StoreOf<H>>(store: &S, caller: &H::Caller, id: &ThreadId) -> Result<Chat> {
    let id = id.to_string();
    store
      .chats(caller)
      .await
      .hosted()?
      .into_iter()
      .find(|chat| chat.id == id)
      .ok_or(Error::NotFound)
  }
}
