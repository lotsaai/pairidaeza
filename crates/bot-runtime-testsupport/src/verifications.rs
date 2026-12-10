//! The verifications a host runs: each drives the runtime through its public operations over the host's data, with the model's part
//! replayed from a flow recorded from the real provider, and panics when the runtime or the host does not behave as the contract says.

use std::{
  fmt::{self, Debug, Formatter},
  path::{Path, PathBuf},
  time::Duration,
};

use bot_runtime::{
  Error, Host, MessageId, MessageStore, ModelConnection, Page, Role, RunStatus, RunStore, RunSummary, RunTrigger, Runtime, SteeringStore,
  ThreadId, TranscriptEntry,
};
use bot_runtime_rig::{Reply, RigRuntime, RunEnd};
use futures_util::{StreamExt, TryStreamExt};
use protocol::{
  AnswerAsk, ChatEventKind, MessageBlock, MessageRole, MessagesQuery, RunErrorKind, RunState, STOPPED_NOTE, SendMessage, TextBlock,
  ThreadMessage,
};
use uuid::Uuid;

use crate::{
  recorded::Recorded,
  workbench::{Member, Workbench},
};

/// Asks for a plain reply.
const HELLO: &str = "Say hello in one short sentence.";

/// Asks for one question, then for a plain reply once it is answered.
const ASK: &str = "Ask me which day suits me, Monday or Friday. Use the ask_user tool, and write nothing else. Once I answer, confirm \
                   the day in one short sentence and ask nothing more.";

/// How long a follower may wait for an event that a signal announces. Shorter than the interval after which a follower reads its
/// log again unasked, so an event in time proves the signal arrived.
const SIGNALLED: Duration = Duration::from_secs(5);

/// How long the probe waits for one signal to reach the runtime's followers before it signals again.
const PROBE: Duration = Duration::from_millis(200);

/// The verifications of the runtime over the host a workbench holds.
pub struct Verifications<'a, W> {
  /// The host under test.
  bench: &'a W,
}

impl<W> Debug for Verifications<'_, W> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("Verifications").finish_non_exhaustive()
  }
}

impl<'a, W: Workbench> Verifications<'a, W> {
  /// The verifications over `bench`.
  pub fn new(bench: &'a W) -> Self {
    Self { bench }
  }

  /// Where the verifications' recordings are.
  fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
  }

  /// The recorded flow of the verification `scenario`.
  async fn recorded(scenario: &'static str) -> Recorded {
    Recorded::start(&Self::fixtures(), scenario).await
  }

  fn runtime(&self) -> &RigRuntime<W::Host> {
    self.bench.runtime()
  }

  /// A person named `name` with a bot whose chat is idle: the bot was created before `model` was set up, so it introduced itself to
  /// nobody. Answers the person and the bot's thread.
  async fn idle_chat(&self, name: &str, model: &ModelConnection) -> (Member<W::Host>, ThreadId) {
    let person = self.bench.person(name).await;
    let bot = self.bench.bot(&person).await;
    self.bench.connect(&person, model).await;
    (person, ThreadId::from(bot))
  }

  fn text(words: &str) -> SendMessage {
    SendMessage {
      id: Uuid::now_v7().to_string(),
      blocks: vec![MessageBlock::Text(TextBlock { text: words.into() })],
      reply_to_message_id: None,
    }
  }

  /// Sends `words` from `person` to `thread`; answers the message's identifier.
  async fn say(&self, person: &Member<W::Host>, thread: &ThreadId, words: &str) -> String {
    self
      .runtime()
      .send(&person.caller, thread, Self::text(words))
      .await
      .expect("send")
      .message
      .id
  }

  /// Runs every due run until none is left.
  async fn drain(&self) {
    while self.runtime().run_due().await.expect("work") {}
  }

  /// The newest message of `thread` as `person` reads it.
  async fn newest(&self, person: &Member<W::Host>, thread: &ThreadId) -> ThreadMessage {
    let page = self
      .runtime()
      .page(&person.caller, thread, MessagesQuery::default())
      .await
      .expect("page");
    page.messages.into_iter().next().expect("a message")
  }

  /// The newest run of `thread`.
  async fn newest_run(&self, thread: &ThreadId) -> RunSummary {
    let session = self.bench.host().session().await.expect("session");
    session.newest_run(thread).await.expect("runs").expect("a run")
  }

  /// How many messages of `thread` bots wrote.
  async fn bot_messages(&self, thread: &ThreadId) -> usize {
    let session = self.bench.host().session().await.expect("session");
    let page = Page {
      before: None,
      limit: u32::MAX,
    };
    let entries: Vec<TranscriptEntry> = session.transcript(thread, page).try_collect().await.expect("transcript");
    entries.iter().filter(|entry| entry.message.role == Role::Bot).count()
  }

  /// Answers the question `question` asks with the first action it offers, as `person`.
  async fn answer(&self, person: &Member<W::Host>, thread: &ThreadId, question: &ThreadMessage) -> Result<ThreadMessage, Error> {
    let action_id = question
      .blocks
      .iter()
      .find_map(|block| match block {
        MessageBlock::Ask(ask) => ask.actions.first().map(|action| action.id.clone()),
        _ => None,
      })
      .expect("a question with an action");
    let message = MessageId::parse(&question.id).expect("a message id");
    self
      .runtime()
      .answer(&person.caller, thread, message, AnswerAsk { action_id })
      .await
  }

  /// A run whose lease expired is claimed again, under the fence after the one it had.
  pub async fn an_expired_lease_is_reclaimed_under_a_new_fence(&self) {
    let (ada, thread) = self.idle_chat("ada", &Recorded::uncalled()).await;
    self.say(&ada, &thread, HELLO).await;
    let first = self.runtime().claim().await.expect("claim").expect("a due run");
    self.bench.expire_leases().await;

    let second = self.runtime().claim().await.expect("claim").expect("the expired run");

    assert_eq!((second.run.id(), second.run.fence()), (first.run.id(), first.run.fence().next()));
  }

  /// A worker whose run another worker took over writes no reply.
  pub async fn a_stale_fence_cannot_write(&self) {
    let (ada, thread) = self.idle_chat("ada", &Recorded::uncalled()).await;
    self.say(&ada, &thread, HELLO).await;
    let before = self.bot_messages(&thread).await;
    let stale = self.runtime().claim().await.expect("claim").expect("a due run");
    self.bench.expire_leases().await;
    self.runtime().claim().await.expect("claim").expect("the expired run");

    let reply = Reply {
      blocks: vec![MessageBlock::Text(TextBlock { text: "too late".into() })],
      tools: Vec::new(),
    };
    let written = self.runtime().finish(&stale, RunEnd::Completed(reply)).await;

    assert!(matches!(written, Err(Error::LeaseLost)));
    assert_eq!(self.bot_messages(&thread).await, before);
  }

  /// Answering a bot's question with one of its actions runs the bot again, and it replies.
  pub async fn an_answered_ask_resumes_its_run(&self) {
    let recorded = Self::recorded("an_answered_ask_resumes_its_run").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    self.say(&ada, &thread, ASK).await;
    self.drain().await;
    assert_eq!(self.newest_run(&thread).await.status, RunStatus::WaitingInput);
    let question = self.newest(&ada, &thread).await;

    self.answer(&ada, &thread, &question).await.expect("answer");
    self.drain().await;

    let reply = self.newest(&ada, &thread).await;
    assert!(
      reply.role == MessageRole::Bot && reply.id != question.id && matches!(reply.blocks.as_slice(), [MessageBlock::Text(_)]),
      "{reply:?}"
    );
    recorded.finish().await;
  }

  /// Text a person types while their run waits on a question answers the question, and the bot replies.
  pub async fn typed_text_answers_the_question_its_sender_waits_on(&self) {
    let recorded = Self::recorded("typed_text_answers_the_question_its_sender_waits_on").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    self.say(&ada, &thread, ASK).await;
    self.drain().await;
    let question = self.newest(&ada, &thread).await;
    assert!(matches!(question.blocks.as_slice(), [MessageBlock::Ask(_)]), "{question:?}");

    self.say(&ada, &thread, "Friday").await;
    self.drain().await;

    let reply = self.newest(&ada, &thread).await;
    assert!(
      reply.role == MessageRole::Bot && reply.id != question.id && matches!(reply.blocks.as_slice(), [MessageBlock::Text(_)]),
      "{reply:?}"
    );
    recorded.finish().await;
  }

  /// A question waits on the person its run works for; another member's answer is refused.
  pub async fn another_persons_answer_is_refused(&self) {
    let recorded = Self::recorded("another_persons_answer_is_refused").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    let bob = self.bench.person("bob").await;
    self.bench.share(&ada, &bob).await;
    self.say(&ada, &thread, ASK).await;
    self.drain().await;
    let question = self.newest(&ada, &thread).await;

    let answered = self.answer(&bob, &thread, &question).await;

    assert!(matches!(answered, Err(Error::NotYours)), "{answered:?}");
    recorded.finish().await;
  }

  /// A message sent while the bot's run is busy is held for that run; no second run is queued.
  pub async fn a_message_sent_while_a_run_is_busy_steers_it_instead_of_queuing_a_second_run(&self) {
    let (ada, thread) = self.idle_chat("ada", &Recorded::uncalled()).await;
    self.say(&ada, &thread, "first").await;

    let second = self.say(&ada, &thread, "second").await;

    let session = self.bench.host().session().await.expect("session");
    let queued = session.runs(&thread, &[RunStatus::Queued]).await.expect("runs");
    let bot = queued.first().expect("a queued run").bot;
    let held = session.oldest_held(&thread, &bot).await.expect("held").expect("a held message");
    assert_eq!((queued.len(), held.message.to_string()), (1, second));
  }

  /// A message starts one run, and sending it again starts none.
  pub async fn sending_a_message_to_a_bot_queues_exactly_one_run_and_a_resend_queues_nothing(&self) {
    let recorded = Self::recorded("sending_a_message_to_a_bot_queues_exactly_one_run_and_a_resend_queues_nothing").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    let request = Self::text(HELLO);
    self.runtime().send(&ada.caller, &thread, request.clone()).await.expect("send");
    self.drain().await;

    let resent = self.runtime().send(&ada.caller, &thread, request).await.expect("resend");

    let session = self.bench.host().session().await.expect("session");
    let runs = session.runs(&thread, &RunStatus::ALL).await.expect("runs");
    assert_eq!(
      (resent.created, runs.iter().filter(|run| run.trigger == RunTrigger::User).count()),
      (false, 1)
    );
    recorded.finish().await;
  }

  /// A message to a bot is refused while no model is set up for its sender.
  pub async fn a_message_without_a_model_is_refused(&self) {
    let ada = self.bench.person("ada").await;
    let thread = ThreadId::from(self.bench.bot(&ada).await);

    let sent = self.runtime().send(&ada.caller, &thread, Self::text(HELLO)).await;

    assert!(matches!(sent, Err(Error::ModelRequired)));
  }

  /// A bot created by a person with a model introduces itself to them with a question.
  pub async fn a_new_bot_introduces_itself_with_a_question(&self) {
    let recorded = Self::recorded("a_new_bot_introduces_itself_with_a_question").await;
    let ada = self.bench.person("ada").await;
    self.bench.connect(&ada, &recorded.connection()).await;
    let thread = ThreadId::from(self.bench.bot(&ada).await);

    self.drain().await;

    let intro = self.newest(&ada, &thread).await;
    assert!(matches!(intro.blocks.as_slice(), [MessageBlock::Ask(_)]), "{intro:?}");
    recorded.finish().await;
  }

  /// A bare "stop" stops the thread's run and leaves the bot's note that it stopped.
  pub async fn a_bare_stop_stops_the_working_run_and_leaves_a_note(&self) {
    let (ada, thread) = self.idle_chat("ada", &Recorded::uncalled()).await;
    self.say(&ada, &thread, HELLO).await;

    self.say(&ada, &thread, "stop").await;

    assert_eq!(self.newest_run(&thread).await.status, RunStatus::Cancelled);
    assert_eq!(
      self.newest(&ada, &thread).await.blocks,
      [MessageBlock::Text(TextBlock { text: STOPPED_NOTE.into() })]
    );
  }

  /// A run the provider refuses for its key fails as an authentication failure the chat shows, and its person may run it again.
  pub async fn a_failed_reply_shows_its_failure_and_retries(&self) {
    let recorded = Self::recorded("a_failed_reply_shows_its_failure_and_retries").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.wrong_key()).await;
    self.say(&ada, &thread, HELLO).await;
    self.drain().await;

    let page = self
      .runtime()
      .page(&ada.caller, &thread, MessagesQuery::default())
      .await
      .expect("page");
    let failed = page.failed_run.expect("a failed run");
    assert_eq!(failed.error.as_ref().and_then(|error| error.kind), Some(RunErrorKind::Auth));

    let run = Uuid::parse_str(&failed.id).expect("a run id").into();
    self.runtime().retry(&ada.caller, &thread, run).await.expect("retry");
    assert_eq!(self.newest_run(&thread).await.status, RunStatus::Queued);
    recorded.finish().await;
  }

  /// A run's reply is written as its bot's message, and marks the chat unread.
  pub async fn the_reply_is_written_once_and_marks_the_chat_unread(&self) {
    let recorded = Self::recorded("the_reply_is_written_once_and_marks_the_chat_unread").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    self.say(&ada, &thread, HELLO).await;

    self.drain().await;

    let reply = self.newest(&ada, &thread).await;
    assert!(
      reply.role == MessageRole::Bot
        && reply.bot_id == Some(thread.to_string())
        && matches!(reply.blocks.as_slice(), [MessageBlock::Text(text)] if !text.text.is_empty()),
      "{reply:?}"
    );
    assert_eq!(self.bot_messages(&thread).await, 1);
    let activity = self.runtime().activity(&ada.caller, &ada.space).await.expect("activity");
    assert!(activity.iter().any(|chat| chat.chat_id == thread.to_string() && chat.unread));
    recorded.finish().await;
  }

  /// A follower reads a chat's events after its cursor in the order they committed, and the host's signal wakes it for each new one.
  pub async fn events_after_a_cursor_arrive_in_order_and_a_signal_wakes_a_follower(&self) {
    let recorded = Self::recorded("events_after_a_cursor_arrive_in_order_and_a_signal_wakes_a_follower").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    let start = self
      .runtime()
      .page(&ada.caller, &thread, MessagesQuery::default())
      .await
      .expect("page")
      .cursor;
    let working = tokio::spawn({
      let runtime = self.runtime().clone();
      async move { runtime.work().await }
    });
    // The runtime relays signals once one sent now reaches a follower of the space.
    let shown = self.runtime().activity(&ada.caller, &ada.space).await.expect("activity").len();
    let watched = self.runtime().space_events(&ada.caller, &ada.space).await.expect("watch");
    let mut watched = Box::pin(watched.skip(shown));
    loop {
      self.bench.signal(&thread).await;
      if tokio::time::timeout(PROBE, watched.next()).await.is_ok() {
        break;
      }
    }
    let events = self.runtime().events(&ada.caller, &thread, start).await.expect("follow");
    let mut events = Box::pin(events);
    let mut next = async || {
      tokio::time::timeout(SIGNALLED, events.next())
        .await
        .expect("an event in time")
        .expect("an event")
        .expect("readable")
    };

    let first = self.say(&ada, &thread, HELLO).await;
    let message = next().await;
    let queued = next().await;
    let mut kinds = Vec::new();
    loop {
      let event = next().await;
      let done = matches!(&event.kind, ChatEventKind::Run { run } if run.status == RunState::Completed);
      kinds.push(event.kind);
      if done {
        break;
      }
    }

    working.abort();
    assert!(matches!(&message.kind, ChatEventKind::Message { message } if message.id == first));
    assert!(matches!(&queued.kind, ChatEventKind::Run { run } if run.status == RunState::Queued && run.working));
    assert!(
      kinds
        .iter()
        .any(|kind| matches!(kind, ChatEventKind::Message { message } if message.role == MessageRole::Bot))
    );
    recorded.finish().await;
  }
}
