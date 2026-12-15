//! The verifications a host runs: each drives the runtime through its public operations over the host's data, with the model's part
//! replayed from a flow recorded from the real provider, and panics when the runtime or the host does not behave as the contract says.

use std::{
  fmt::{self, Debug, Formatter},
  path::{Path, PathBuf},
  time::{Duration, SystemTime, UNIX_EPOCH},
};

use bot_runtime::{
  BotId, Claimed, Error, Host, MessageId, MessageStore, ModelConnection, Page, Routine, RoutineDraft, RoutineId, RoutineRun, Routines,
  RunId, RunStore, RunSummary, Runtime, Schedule, SteeringStore, ThreadId, ThreadStore, TranscriptEntry,
};
use bot_runtime_rig::{Reply, RigRuntime, RunEnd};
use futures_util::{StreamExt, TryStreamExt};
use protocol::{
  AnswerAsk, ChatEventKind, MessageBlock, MessageRole, MessagesQuery, RunErrorKind, RunState, RunTrigger, RunsFilter, RunsQuery,
  STOPPED_NOTE, SendMessage, TextBlock, ThreadMessage,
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

/// The schedule of every routine a verification makes: each minute.
const EVERY_MINUTE: &str = "* * * * *";

/// The schedule of a routine a verification needs and must not see fire: each New Year's Day.
const NEW_YEAR: &str = "0 0 1 1 *";

/// How many active routines a bot may have.
const ROUTINES_MAX: usize = 50;

/// Asks the bot to schedule a repeating routine of its own.
const SCHEDULE_STANDUP: &str = "Use the schedule_create tool: name \"Standup\", instruction \"Remind me to post my standup.\", crons \
                                [\"0 9 * * 1-5\"], timezone Europe/Berlin. Then confirm in one short sentence.";

/// Asks the bot to set a one-time reminder.
const REMIND_ONCE: &str = "Use the schedule_create tool: name \"Dentist\", instruction \"Remind me of the dentist.\", at \
                           2030-01-02T09:00, timezone UTC. Then confirm in one short sentence.";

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

  /// The recorded flow of the verification `scenario`, replayed by the shape of each request: the schedule tools answer identifiers and
  /// times that differ on every run.
  async fn recorded_shaped(scenario: &'static str) -> Recorded {
    Recorded::start_shaped(&Self::fixtures(), scenario).await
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
    entries.iter().filter(|entry| entry.message.role == MessageRole::Bot).count()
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
    assert_eq!(self.newest_run(&thread).await.status, RunState::WaitingInput);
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
    let queued = session.runs(&thread, &[RunState::Queued]).await.expect("runs");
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
    let every = [
      RunState::Queued,
      RunState::Leased,
      RunState::Running,
      RunState::WaitingInput,
      RunState::WaitingTakeover,
      RunState::Completed,
      RunState::Failed,
      RunState::Cancelled,
    ];
    let runs = session.runs(&thread, &every).await.expect("runs");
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

    assert_eq!(self.newest_run(&thread).await.status, RunState::Cancelled);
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
    assert_eq!(self.newest_run(&thread).await.status, RunState::Queued);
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
    let session = self.bench.host().session().await.expect("session");
    let chats = session.chats(&ada.caller).await.expect("chats");
    assert!(chats.iter().any(|chat| chat.id == thread.to_string() && chat.unread));
    let query = RunsQuery {
      filter: RunsFilter::Recent,
      status: None,
    };
    let recent = self.runtime().activity(&ada.caller, &ada.space, &query).await.expect("activity");
    assert!(
      recent
        .iter()
        .any(|run| run.thread_id == thread.to_string() && run.status == RunState::Completed && run.prompt_snippet == HELLO),
      "{recent:?}"
    );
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
    // The runtime relays signals once one sent now reaches a follower of the space: the message's run is new to the follower, so the
    // first signal it hears brings a change.
    let watched = self.runtime().space_events(&ada.caller, &ada.space).await.expect("watch");
    let mut watched = Box::pin(watched);
    let first = self.say(&ada, &thread, HELLO).await;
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

  /// What a person sets on a routine of theirs that fires each minute.
  fn draft(active: bool) -> RoutineDraft {
    RoutineDraft {
      name: "Greeting".into(),
      instruction: HELLO.into(),
      schedule: Schedule::new([EVERY_MINUTE], "UTC").expect("schedule"),
      active,
      model: None,
    }
  }

  /// An active routine of the bot whose own thread is `thread`, made by `person`, replying there.
  async fn routine(&self, person: &Member<W::Host>, thread: &ThreadId) -> Routine {
    let bot = BotId::from(*thread.as_ref());
    self
      .runtime()
      .create_routine(&person.caller, &bot, thread, Self::draft(true))
      .await
      .expect("create routine")
  }

  /// A new person, their bot, and an active routine of the bot; no model is set up for the person.
  async fn routine_without_model(&self, name: &str) -> (Member<W::Host>, ThreadId, Routine) {
    let person = self.bench.person(name).await;
    let thread = ThreadId::from(self.bench.bot(&person).await);
    let routine = self.routine(&person, &thread).await;
    (person, thread, routine)
  }

  /// The routine `routine` as `person` reads it.
  async fn reread(&self, person: &Member<W::Host>, routine: &Routine) -> Routine {
    self
      .runtime()
      .routines(&person.caller, &routine.bot)
      .await
      .expect("routines")
      .into_iter()
      .find(|found| found.id == routine.id)
      .expect("the routine")
  }

  /// Every run of `routine`, newest first.
  async fn history(&self, person: &Member<W::Host>, routine: &RoutineId) -> Vec<RoutineRun> {
    self
      .runtime()
      .routine_history(&person.caller, routine, None, u32::MAX)
      .await
      .expect("history")
  }

  /// Runs `routine` by hand as `person`, as a new run.
  async fn run_now(&self, person: &Member<W::Host>, routine: &Routine) -> bool {
    self
      .runtime()
      .run_routine_now(&person.caller, &routine.id, RunId::from(Uuid::now_v7()))
      .await
      .expect("run now")
  }

  /// Runs `routine` by hand as `person`, and claims its run.
  async fn routine_run_working(&self, person: &Member<W::Host>, routine: &Routine) -> Claimed {
    assert!(self.run_now(person, routine).await, "run now queued nothing");
    self.runtime().claim().await.expect("claim").expect("the routine's run")
  }

  /// Runs `routine` by hand as `person` five times, each to its end; with no model set up, each fails the same way.
  async fn fail_five_times(&self, person: &Member<W::Host>, routine: &Routine) {
    for _ in 0..5 {
      self.run_now(person, routine).await;
      self.drain().await;
    }
  }

  /// A reply a test writes for a run whose model it does not call.
  fn written_reply() -> RunEnd {
    RunEnd::Completed(Reply {
      blocks: vec![MessageBlock::Text(TextBlock { text: "done".into() })],
      tools: Vec::new(),
    })
  }

  /// A routine whose slot came fires a run of its bot, and the bot's reply lands in the routine's chat.
  pub async fn a_due_routine_fires_and_its_reply_lands_in_its_chat(&self) {
    let recorded = Self::recorded("a_due_routine_fires_and_its_reply_lands_in_its_chat").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    let routine = self.routine(&ada, &thread).await;
    self.bench.overdue(&routine.id, Duration::from_secs(60)).await;

    self.drain().await;

    let reply = self.newest(&ada, &thread).await;
    let firsts: Vec<Option<String>> = self
      .history(&ada, &routine.id)
      .await
      .iter()
      .map(|run| run.first_message.map(|id| id.to_string()))
      .collect();
    assert_eq!((reply.role, firsts), (MessageRole::Bot, vec![Some(reply.id.clone())]));
    recorded.finish().await;
  }

  /// Two workers that reach the same due slot of a routine fire one run.
  pub async fn two_workers_on_one_due_slot_fire_one_run(&self) {
    let (ada, _, routine) = self.routine_without_model("ada").await;
    self.bench.overdue(&routine.id, Duration::from_secs(60)).await;

    let (first, second) = tokio::join!(self.runtime().fire_due(), self.runtime().fire_due());
    first.expect("fire");
    second.expect("fire");

    assert_eq!(self.history(&ada, &routine.id).await.len(), 1);
  }

  /// A routine whose slots passed while no worker ran fires once, late.
  pub async fn three_missed_slots_fire_one_late_run(&self) {
    let (ada, _, routine) = self.routine_without_model("ada").await;
    self.bench.overdue(&routine.id, Duration::from_secs(3 * 60)).await;

    while self.runtime().fire_due().await.expect("fire") {}

    let late: Vec<bool> = self.history(&ada, &routine.id).await.iter().map(|run| run.late).collect();
    assert_eq!(late, [true]);
  }

  /// The fifth run of a routine in a row that fails the same way pauses the routine and leaves a note in its chat.
  pub async fn five_identical_failures_pause_a_routine_with_a_note_in_its_chat(&self) {
    let (ada, thread, routine) = self.routine_without_model("ada").await;

    self.fail_five_times(&ada, &routine).await;

    let paused = self.reread(&ada, &routine).await;
    let note = self.newest(&ada, &thread).await;
    assert!(
      !paused.active
        && paused.paused_at.is_some()
        && note.role == MessageRole::Bot
        && matches!(note.blocks.as_slice(), [MessageBlock::Text(_)]),
      "{paused:?} {note:?}"
    );
  }

  /// Turning a paused routine on again clears its pause and its failures.
  pub async fn turning_a_paused_routine_on_clears_its_pause(&self) {
    let (ada, _, routine) = self.routine_without_model("ada").await;
    self.fail_five_times(&ada, &routine).await;
    let paused = self.reread(&ada, &routine).await;

    self
      .runtime()
      .update_routine(&ada.caller, &routine.id, paused.revision, Self::draft(true))
      .await
      .expect("turn on");

    let resumed = self.reread(&ada, &routine).await;
    assert_eq!((resumed.active, resumed.paused_at, resumed.failures), (true, None, 0));
  }

  /// Running a routine by hand leaves its next slot as it was.
  pub async fn run_now_leaves_the_next_slot_alone(&self) {
    let (ada, _, routine) = self.routine_without_model("ada").await;

    self.run_now(&ada, &routine).await;

    assert_eq!(self.reread(&ada, &routine).await.next_run_at, routine.next_run_at);
  }

  /// Running a routine by hand again with the same run identifier queues no second run.
  pub async fn a_resent_run_now_queues_no_second_run(&self) {
    let (ada, _, routine) = self.routine_without_model("ada").await;
    let run = RunId::from(Uuid::now_v7());
    self
      .runtime()
      .run_routine_now(&ada.caller, &routine.id, run)
      .await
      .expect("run now");

    let resent = self.runtime().run_routine_now(&ada.caller, &routine.id, run).await.expect("resend");

    assert_eq!((resent, self.history(&ada, &routine.id).await.len()), (false, 1));
  }

  /// Deleting a routine stops its run that works.
  pub async fn deleting_a_routine_stops_its_working_run(&self) {
    let (ada, thread, routine) = self.routine_without_model("ada").await;
    self.routine_run_working(&ada, &routine).await;

    self.runtime().delete_routine(&ada.caller, &routine.id).await.expect("delete");

    assert_eq!(self.newest_run(&thread).await.status, RunState::Cancelled);
  }

  /// Pausing a routine lets its run that works finish.
  pub async fn pausing_a_routine_lets_its_working_run_finish(&self) {
    let (ada, thread, routine) = self.routine_without_model("ada").await;
    let working = self.routine_run_working(&ada, &routine).await;
    self
      .runtime()
      .update_routine(&ada.caller, &routine.id, routine.revision, Self::draft(false))
      .await
      .expect("pause");

    self.runtime().finish(&working, Self::written_reply()).await.expect("finish");

    assert_eq!(self.newest_run(&thread).await.status, RunState::Completed);
  }

  /// A person's message sent while a routine's run works is not steered into it: it gets a run of its own once the routine's ends.
  pub async fn a_message_sent_during_a_routine_run_waits_for_its_own_run(&self) {
    let (ada, thread) = self.idle_chat("ada", &Recorded::uncalled()).await;
    let routine = self.routine(&ada, &thread).await;
    let working = self.routine_run_working(&ada, &routine).await;
    self.say(&ada, &thread, HELLO).await;

    self.runtime().finish(&working, Self::written_reply()).await.expect("finish");

    let session = self.bench.host().session().await.expect("session");
    let queued: Vec<RunTrigger> = session
      .runs(&thread, &[RunState::Queued])
      .await
      .expect("runs")
      .iter()
      .map(|run| run.trigger)
      .collect();
    assert_eq!(queued, [RunTrigger::Resume]);
  }

  /// A bot with as many active routines as a bot may have gets no more.
  pub async fn the_fifty_first_active_routine_of_a_bot_is_refused(&self) {
    let ada = self.bench.person("ada").await;
    let thread = ThreadId::from(self.bench.bot(&ada).await);
    for _ in 0..ROUTINES_MAX {
      self.routine(&ada, &thread).await;
    }

    let refused = self
      .runtime()
      .create_routine(&ada.caller, &BotId::from(*thread.as_ref()), &thread, Self::draft(true))
      .await;

    assert!(matches!(refused, Err(Error::RoutineLimit { .. })), "{refused:?}");
  }

  /// An active routine of the bot whose own thread is `thread`, made by `person`, whose next slot is a year away, so no verification
  /// sees it fire.
  async fn quiet_routine(&self, person: &Member<W::Host>, thread: &ThreadId) -> Routine {
    let draft = RoutineDraft {
      schedule: Schedule::new([NEW_YEAR], "UTC").expect("schedule"),
      ..Self::draft(true)
    };
    self
      .runtime()
      .create_routine(&person.caller, &BotId::from(*thread.as_ref()), thread, draft)
      .await
      .expect("create routine")
  }

  /// The routines of the bot whose own thread is `thread`, as `person` reads them.
  async fn routines_of(&self, person: &Member<W::Host>, thread: &ThreadId) -> Vec<Routine> {
    self
      .runtime()
      .routines(&person.caller, &BotId::from(*thread.as_ref()))
      .await
      .expect("routines")
  }

  /// Asked in chat, a bot schedules a routine of its own that repeats, replying in that chat.
  pub async fn a_bot_schedules_a_repeating_routine_when_asked(&self) {
    let recorded = Self::recorded_shaped("a_bot_schedules_a_repeating_routine_when_asked").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;

    self.say(&ada, &thread, SCHEDULE_STANDUP).await;
    self.drain().await;

    let made: Vec<(bool, bool, ThreadId)> = self
      .routines_of(&ada, &thread)
      .await
      .iter()
      .map(|routine| (routine.active, routine.schedule.is_once(), routine.thread))
      .collect();
    assert_eq!(made, [(true, false, thread)]);
    recorded.finish().await;
  }

  /// A one-time reminder a bot set fires once, then turns itself off.
  pub async fn a_one_time_reminder_fires_once_and_turns_itself_off(&self) {
    let recorded = Self::recorded_shaped("a_one_time_reminder_fires_once_and_turns_itself_off").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    self.say(&ada, &thread, REMIND_ONCE).await;
    self.drain().await;
    let reminder = self.routines_of(&ada, &thread).await.into_iter().next().expect("the reminder");
    // Its slot is years away: move it back past now, by its whole distance from now and a minute more.
    let slot = reminder.next_run_at.expect("the reminder's slot").as_second();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs();
    let ahead = u64::try_from(slot).expect("a slot after 1970").saturating_sub(now);
    self.bench.overdue(&reminder.id, Duration::from_secs(ahead + 60)).await;

    self.drain().await;

    let after = self.reread(&ada, &reminder).await;
    let fired = self.history(&ada, &reminder.id).await.len();
    assert_eq!((after.active, after.next_run_at, fired), (false, None, 1));
    recorded.finish().await;
  }

  /// A bot cannot cancel the routine of another bot from its chat: the schedule tools act on its own routines only.
  pub async fn a_bot_cannot_cancel_another_bots_routine(&self) {
    let recorded = Self::recorded_shaped("a_bot_cannot_cancel_another_bots_routine").await;
    let ada = self.bench.person("ada").await;
    let thread = ThreadId::from(self.bench.bot(&ada).await);
    let other = ThreadId::from(self.bench.bot(&ada).await);
    // Both bots exist before the model is set up, so neither introduces itself.
    self.bench.connect(&ada, &recorded.connection()).await;
    let theirs = self.quiet_routine(&ada, &other).await;

    self
      .say(
        &ada,
        &thread,
        &format!("Cancel the routine {} with the schedule_cancel tool.", theirs.id),
      )
      .await;
    self.drain().await;

    let kept: Vec<RoutineId> = self.routines_of(&ada, &other).await.iter().map(|routine| routine.id).collect();
    assert_eq!(kept, [theirs.id]);
    recorded.finish().await;
  }

  /// A bot cannot schedule work for a bot of a space its person is not a member of.
  pub async fn a_bot_cannot_schedule_work_for_a_bot_of_another_space(&self) {
    let recorded = Self::recorded_shaped("a_bot_cannot_schedule_work_for_a_bot_of_another_space").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    let bo = self.bench.person("bo").await;
    let elsewhere = ThreadId::from(self.bench.bot(&bo).await);

    self
      .say(
        &ada,
        &thread,
        &format!(
          "Use the create_child_routine tool for the bot {elsewhere}: name \"Digest\", instruction \"Sum up the day.\", crons [\"0 18 * * *\"], timezone UTC."
        ),
      )
      .await;
    self.drain().await;

    assert!(self.routines_of(&bo, &elsewhere).await.is_empty());
    recorded.finish().await;
  }

  /// A bot with as many active routines as a bot may have schedules no more from chat.
  pub async fn a_bot_at_its_routine_limit_schedules_no_more_from_chat(&self) {
    let recorded = Self::recorded_shaped("a_bot_at_its_routine_limit_schedules_no_more_from_chat").await;
    let (ada, thread) = self.idle_chat("ada", &recorded.connection()).await;
    for _ in 0..ROUTINES_MAX {
      self.quiet_routine(&ada, &thread).await;
    }

    self.say(&ada, &thread, SCHEDULE_STANDUP).await;
    self.drain().await;

    assert_eq!(self.routines_of(&ada, &thread).await.len(), ROUTINES_MAX);
    recorded.finish().await;
  }
}
