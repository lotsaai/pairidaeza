//! The bot runtime on Rig's agent, over the host it is given.

use std::{
  collections::VecDeque,
  fmt::{self, Debug, Formatter},
  sync::{Arc, Mutex},
};

use bot_runtime::{
  Access, Bot, BotId, Error, EventStore, Host, MessageId, MessageStore, NewRun, PendingSignIn, ProviderAccess, Result, Run, RunId,
  RunStore, Runtime, Sent, Session, Settings, SignIn, SpaceId, ThreadEvent, ThreadId, ThreadStore, Work,
};
use futures_util::{Stream, future::join_all, stream};
use jiff::Timestamp;
use protocol::{
  AnswerAsk, Chat, ChatEvent, CreateGroup, GROUP_BOTS_MAX, JoinGroup, ListedModel, MediaKind, MessagePage, MessagesQuery, ModelFacts,
  RunActivity, RunState, RunTrigger, RunUpdate, RunsQuery, SendMessage, SignInMode, SignInProvider, SpaceChange, ThreadMessage,
};
use secrecy::SecretString;
use tokio::sync::{Notify, broadcast::Sender};
use uuid::Uuid;

use crate::{
  Error as RigError,
  conversations::{Answer, Posted},
  follow::{Following, Watching},
  provider::Providers,
  rules, sign_in,
  wire::{Hosted, Shown},
};

/// How many workers a runtime runs.
const WORKERS: usize = 4;

/// How many thread signals wait for a slow follower before it is told it missed some.
const SIGNALS: usize = 1024;

/// The hidden prompt of a new bot's introduction: it greets its creator and asks what it is for.
const INTRO_PROMPT: &str = "You were just created.\nCall ask_user right away, with no text before it. Its question greets them in a few \
words and asks what they want you for, with two to four short, concrete task options grounded in what you know about them and \
anything your profile already says — avoid vague slogans or stock lists. They can also type their own answer.\nIf your profile \
already makes that clear, say in one line what you will do instead of asking.\nThen get started, asking one follow-up only if you \
cannot start without it.";

/// The bot runtime on Rig's agent: every rule of bot conversations and runs over the host `H`, the workers that run due runs, and
/// the model turn, for every provider Rig's registry reaches with a key, OpenAI-compatible endpoints at the address their connection
/// names, and Ollama daemons.
pub struct RigRuntime<H> {
  /// The host whose data, settings and access checks the runtime works over.
  pub(crate) host: Arc<H>,
  /// Wakes idle workers when a thread's log gained an event.
  pub(crate) wake: Arc<Notify>,
  /// The threads whose logs gained an event, for this process's followers.
  pub(crate) signals: Sender<ThreadId>,
  /// The earliest next slot of a routine this process knows of, which an idle worker wakes for when it comes before its poll.
  pub(crate) due: Arc<Mutex<Option<Timestamp>>>,
}

impl<H> RigRuntime<H> {
  /// The runtime over `host`, without accessing it.
  pub fn new(host: H) -> Self {
    let signals = Sender::new(SIGNALS);
    Self {
      host: Arc::new(host),
      wake: Arc::new(Notify::new()),
      signals,
      due: Arc::new(Mutex::new(None)),
    }
  }
}

impl<H> Clone for RigRuntime<H> {
  fn clone(&self) -> Self {
    Self {
      host: Arc::clone(&self.host),
      wake: Arc::clone(&self.wake),
      signals: self.signals.clone(),
      due: Arc::clone(&self.due),
    }
  }
}

impl<H> Debug for RigRuntime<H> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("RigRuntime").finish_non_exhaustive()
  }
}

impl<H: Host> Runtime for RigRuntime<H> {
  type Host = H;

  fn serves(&self, provider: &str) -> bool {
    Providers::serves(provider)
  }

  fn providers(&self) -> Vec<String> {
    Providers::served()
  }

  async fn media_models(&self, provider: &str, kind: MediaKind) -> Result<Vec<ListedModel>> {
    Providers::media_models(provider, kind).await.map_err(|error| Error::ModelListing {
      provider: provider.to_owned(),
      source: Box::new(error),
    })
  }

  fn catalog_models(&self, provider: &str) -> Vec<ListedModel> {
    Providers::catalog(provider)
  }

  fn model_facts(&self, provider: &str, model: &str) -> Option<ModelFacts> {
    Providers::facts(provider, model)
  }

  async fn models(&self, access: &ProviderAccess) -> Result<Vec<ListedModel>> {
    Providers::models(access).await.map_err(|error| match error {
      RigError::UnsupportedProvider { provider } => Error::UnsupportedProvider { provider },
      other => Error::ModelListing {
        provider: access.provider.clone(),
        source: Box::new(other),
      },
    })
  }

  async fn sign_in(&self, provider: SignInProvider, mode: SignInMode) -> Result<SignIn> {
    sign_in::start(provider, mode).await
  }

  async fn finish_sign_in(&self, pending: &PendingSignIn, pasted: &str) -> Result<SecretString> {
    sign_in::finish(pending, pasted).await
  }

  async fn send(&self, caller: &H::Caller, thread: &ThreadId, request: SendMessage) -> Result<Sent> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    // The reach check reads; the lock that orders the thread's writes comes before any of them.
    let reach = work.reach(caller, thread).await.hosted()?.ok_or(Error::NotFound)?;
    let thread = work.lock_thread(thread).await.hosted()?.ok_or(Error::NotFound)?;
    let stop = request.is_stop();
    let reaction = request.reaction().map(str::to_owned);
    let text = request.text();
    let reply_to = request.reply_to_message_id.as_deref().map(MessageId::parse).transpose()?;
    let targets = match &thread.bot {
      Some(bot) => vec![(*bot, false)],
      None => Self::group_targets(&work, &thread.id, &text, reply_to).await?,
    };
    if !stop && Self::model_missing(&work, caller, &reach, &targets).await? {
      return Err(Error::ModelRequired);
    }
    let sent = Self::post(&work, &reach, &thread.id, request).await?;
    if !sent.created {
      return Ok(sent);
    }
    let message = MessageId::parse(&sent.message.id)?;
    Self::log(&work, &thread.id, None, &ThreadEvent::Message { message }).await?;
    let posted = Posted {
      thread: &thread,
      reach: &reach,
      message,
    };
    if stop {
      Self::stop_in(&work, &thread).await?;
    } else if let (Some(emoji), Some(target)) = (reaction, reply_to) {
      Self::react(&work, &posted, target, &emoji).await?;
    } else {
      Self::converse(&work, &posted, &text, &targets).await?;
    }
    work.commit().await.hosted()?;
    Ok(sent)
  }

  async fn answer(&self, caller: &H::Caller, thread: &ThreadId, message: MessageId, request: AnswerAsk) -> Result<ThreadMessage> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let reach = work.reach(caller, thread).await.hosted()?.ok_or(Error::NotFound)?;
    let thread = work.lock_thread(thread).await.hosted()?.ok_or(Error::NotFound)?;
    if let Some(run) = work.message_run(&thread.id, message).await.hosted()?
      && run.person != reach.person
    {
      return Err(Error::NotYours);
    }
    let answered = Self::answer_question(&work, &reach, &thread.id, message, Answer::Action(request.action_id)).await?;
    Self::log(&work, &thread.id, None, &ThreadEvent::Message { message }).await?;
    Self::resume_answered(&work, &thread.id, message, &reach.person).await?;
    work.commit().await.hosted()?;
    Ok(answered)
  }

  async fn stop(&self, caller: &H::Caller, thread: &ThreadId) -> Result<()> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    work.reach(caller, thread).await.hosted()?.ok_or(Error::NotFound)?;
    let thread = work.lock_thread(thread).await.hosted()?.ok_or(Error::NotFound)?;
    Self::stop_in(&work, &thread).await?;
    work.commit().await.hosted()
  }

  async fn clear(&self, caller: &H::Caller, thread: &ThreadId) -> Result<()> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let reach = work.reach(caller, thread).await.hosted()?.ok_or(Error::NotFound)?;
    work.lock_thread(thread).await.hosted()?.ok_or(Error::NotFound)?;
    Self::cancel_thread(&work, thread).await?;
    work.clear(thread, &reach.person).await.hosted()?;
    Self::log(&work, thread, None, &ThreadEvent::Cleared).await?;
    work.commit().await.hosted()
  }

  async fn delete_message(&self, caller: &H::Caller, thread: &ThreadId, message: MessageId) -> Result<()> {
    let session = self.host.session().await.hosted()?;
    let reach = session.reach(caller, thread).await.hosted()?.ok_or(Error::NotFound)?;
    if session.delete_message(thread, message, &reach.person).await.hosted()? {
      return Ok(());
    }
    match session.writer(thread, message).await.hosted()? {
      Some(_) => Err(Error::Forbidden),
      None => Err(Error::NotFound),
    }
  }

  async fn retry(&self, caller: &H::Caller, thread: &ThreadId, run: RunId) -> Result<()> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let reach = work.reach(caller, thread).await.hosted()?.ok_or(Error::NotFound)?;
    let thread = work.lock_thread(thread).await.hosted()?.ok_or(Error::NotFound)?;
    let failed = work.retryable(&thread.id, run).await.hosted()?.ok_or(Error::NotFound)?;
    if failed.status != RunState::Failed || !rules::is_retryable(failed.trigger) || failed.answered || failed.person != reach.person {
      return Err(Error::NotRetryable);
    }
    let again = NewRun {
      retry_of: Some(run),
      pin: failed.pin.as_ref(),
      ..Self::run_for(&thread, &failed.bot, &reach.person, failed.trigger)
    };
    if !Self::queue(&work, &again).await? {
      return Err(Error::NotRetryable);
    }
    work.commit().await.hosted()
  }

  async fn page(&self, caller: &H::Caller, thread: &ThreadId, query: MessagesQuery) -> Result<MessagePage> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let reach = work.reach(caller, thread).await.hosted()?.ok_or(Error::NotFound)?;
    if !work.share_thread(thread).await.hosted()? {
      return Err(Error::NotFound);
    }
    let newest = query.before.is_none();
    let page = Self::page_in(&work, &reach, thread, query).await?;
    let cursor = work.cursor(thread).await.hosted()?.ok_or(Error::NotFound)?;
    let runs = work
      .runs(thread, &Self::statuses(rules::is_active))
      .await
      .hosted()?
      .into_iter()
      .map(|run| RunUpdate::from(Shown::from(run)))
      .collect();
    let failed_run = match work.newest_run(thread).await.hosted()? {
      Some(run) if newest && run.status == RunState::Failed => Some(RunUpdate::from(Shown::from(run))),
      _ => None,
    };
    work.commit().await.hosted()?;
    Ok(MessagePage {
      messages: page.messages,
      next_cursor: page.next_cursor,
      cursor,
      runs,
      failed_run,
    })
  }

  async fn events(
    &self,
    caller: &H::Caller,
    thread: &ThreadId,
    after: i64,
  ) -> Result<impl Stream<Item = Result<ChatEvent>> + Send + 'static + use<H>> {
    // Subscribe before the first read, so an event committed in between is signalled.
    let signals = self.signals.subscribe();
    let session = self.host.session().await.hosted()?;
    let reach = session.reach(caller, thread).await.hosted()?.ok_or(Error::NotFound)?;
    drop(session);
    let following = Following {
      runtime: self.clone(),
      caller: caller.clone(),
      person: reach.person,
      thread: *thread,
      cursor: after,
      ready: VecDeque::new(),
      signals,
    };
    Ok(stream::try_unfold(following, |mut following| async move {
      Ok(following.next().await?.map(|event| (event, following)))
    }))
  }

  async fn activity(&self, caller: &H::Caller, space: &SpaceId, query: &RunsQuery) -> Result<Vec<RunActivity>> {
    self.member(caller, space).await?;
    self.space_activity(space, query).await
  }

  async fn space_events(
    &self,
    caller: &H::Caller,
    space: &SpaceId,
  ) -> Result<impl Stream<Item = Result<SpaceChange>> + Send + 'static + use<H>> {
    self.member(caller, space).await?;
    let signals = self.signals.subscribe();
    let watching = Watching {
      runtime: self.clone(),
      space: *space,
      seen: self.seen(space).await?,
      signals,
    };
    Ok(stream::try_unfold(watching, |mut watching| async move {
      let change = watching.next().await?;
      Ok(Some((change, watching)))
    }))
  }

  async fn create_group(&self, caller: &H::Caller, request: CreateGroup) -> Result<Chat> {
    let id = ThreadId::from(Uuid::now_v7());
    let bots = request.bot_ids.iter().map(|bot| bot.parse()).collect::<Result<Vec<BotId>>>()?;
    let space: SpaceId = request.space_id.parse()?;
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    if !work.insert_group(caller, &id, &space, &request.name).await.hosted()? {
      return Err(Error::NotFound);
    }
    let added = work.insert_group_bots(&id, &bots).await.hosted()?;
    if added.len() != bots.len() {
      return Err(Error::InvalidRelationship);
    }
    work.commit().await.hosted()?;
    Self::chat(&session, caller, &id).await
  }

  async fn join_group(&self, caller: &H::Caller, group: &ThreadId, request: JoinGroup) -> Result<Chat> {
    let bot: BotId = request.bot_id.parse()?;
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    if !work.lock_group(caller, group).await.hosted()? {
      return Err(Error::NotFound);
    }
    let members = work.members(group).await.hosted()?;
    if !members.iter().any(|member| member.bot == bot) {
      if u64::try_from(members.len()).unwrap_or(u64::MAX) >= GROUP_BOTS_MAX {
        return Err(Error::InvalidRelationship);
      }
      if !work.insert_group_bot(group, &bot).await.hosted()? {
        return Err(Error::InvalidRelationship);
      }
    }
    work.commit().await.hosted()?;
    Self::chat(&session, caller, group).await
  }

  async fn delete_group(&self, caller: &H::Caller, group: &ThreadId) -> Result<()> {
    let session = self.host.session().await.hosted()?;
    if session.delete_group(caller, group).await.hosted()? {
      return Ok(());
    }
    match session.reach(caller, group).await.hosted()? {
      Some(_) => Err(Error::BotThread),
      None => Err(Error::NotFound),
    }
  }

  async fn start_bot(
    &self,
    work: &mut <H::Session as Session>::Work<'_>,
    introduce_to: Option<&H::Caller>,
    bot: &Bot,
    space: &SpaceId,
  ) -> Result<()> {
    work.open_direct(space, &bot.id).await.hosted()?;
    let Some(caller) = introduce_to else {
      return Ok(());
    };
    let person = work.reach_space(caller, space).await.hosted()?.ok_or(Error::NotFound)?;
    // No introduction runs while the person needs a model, even for a bot with a model of its own.
    if work.needs_model(&person, space).await.hosted()? {
      return Ok(());
    }
    let thread = work.lock_thread(&ThreadId::from(bot.id)).await.hosted()?.ok_or(Error::NotFound)?;
    let intro = NewRun {
      run: Run::new(RunId::from(Uuid::now_v7()), thread.id, bot.id),
      person: &person,
      trigger: RunTrigger::Created,
      source: None,
      prompt: Some(INTRO_PROMPT),
      may_stay_silent: false,
      retry_of: None,
      fired: None,
      pin: None,
    };
    Self::queue(&*work, &intro).await?;
    Ok(())
  }

  async fn end_bot(&self, work: &mut <H::Session as Session>::Work<'_>, bot: &BotId) -> Result<()> {
    // Threads before the runs the deletion cascades to, the order every writer of a thread locks in.
    work.lock_bot_threads(bot).await.hosted()?;
    work.delete_groups_left_small(bot).await.hosted()
  }

  async fn work(&self) {
    tokio::join!(self.relay(), join_all((0..WORKERS).map(|_| self.worker())));
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_key_provider_the_models_page_offers_is_served() {
    for provider in [
      "openai",
      "anthropic",
      "openrouter",
      "google",
      "deepseek",
      "groq",
      "mistral",
      "xai",
      "together",
      "huggingface",
      "zai",
      "minimax",
      "moonshotai",
      "xiaomi",
      "opencode",
      "openai-compatible",
      "ollama",
    ] {
      assert!(Providers::serves(provider), "{provider} is not served");
    }
  }
}
