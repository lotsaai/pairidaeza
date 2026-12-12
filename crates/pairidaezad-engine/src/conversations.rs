//! Bot conversations as the application calls them: each operation names its thread, message, run or space as the API's text, and the
//! bot runtime the engine hosts does the work.

use bot_runtime::{MessageId, RunId, Runtime, Sent, SpaceId, ThreadId};
use futures_util::{Stream, TryStreamExt};
use protocol::{
  AnswerAsk, Chat, ChatEvent, CreateGroup, JoinGroup, MessagePage, MessagesQuery, RunActivity, RunsQuery, SendMessage, SpaceChange,
  ThreadMessage,
};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{Engine, Error, Identity, Result, host::PostgresHost};

impl<R: Runtime<Host = PostgresHost>> Engine<R> {
  /// Send a message to a thread the caller reaches, and give the bots it reaches their work: a new run, or steering for a bot's busy
  /// run. A bare "stop" stops the thread's runs; a reaction to a bot's newest message wakes that bot; typed text answers the question
  /// the caller's run waits on. Sending an identifier that this caller already stored in this thread returns that message and starts
  /// nothing.
  ///
  /// # Errors
  /// Returns model required when no bot the message reaches has a model set up for the caller; not found for a thread the caller does
  /// not reach; an invalid or taken identifier; a clock error; an invalid reply; or a database, encryption or serialization error.
  pub async fn send(&self, caller: &Identity, thread_id: &str, request: SendMessage) -> Result<Sent> {
    let thread: ThreadId = thread_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.send(caller, &thread, request).await?)
  }

  /// Answer a bot's question with one of the actions it offers, and queue again the run that waits on the answer.
  ///
  /// # Errors
  /// Returns not yours when the question waits on another person; not found; not asked; already answered; or a database, encryption
  /// or serialization error.
  pub async fn answer(&self, caller: &Identity, thread_id: &str, message_id: &str, request: AnswerAsk) -> Result<ThreadMessage> {
    let thread: ThreadId = thread_id.parse().map_err(Error::UnknownId)?;
    let message = MessageId::parse(message_id).ok().ok_or(Error::NotFound)?;
    Ok(self.runtime.answer(caller, &thread, message, request).await?)
  }

  /// Stop every run of a thread the caller reaches that works or waits.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach, or a database or encryption error.
  pub async fn stop(&self, caller: &Identity, thread_id: &str) -> Result<()> {
    let thread: ThreadId = thread_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.stop(caller, &thread).await?)
  }

  /// Clear a thread the caller reaches: stop its runs, delete every message the caller may delete, and tell its followers.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach, or a database error.
  pub async fn clear(&self, caller: &Identity, thread_id: &str) -> Result<()> {
    let thread: ThreadId = thread_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.clear(caller, &thread).await?)
  }

  /// Delete a message of a thread the caller reaches: a bot's or the application's, or the caller's own.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach or a message that is not in it, a forbidden error for another
  /// person's message, or a database error.
  pub async fn delete_message(&self, caller: &Identity, thread_id: &str, message_id: &str) -> Result<()> {
    let thread: ThreadId = thread_id.parse().map_err(Error::UnknownId)?;
    let message = MessageId::parse(message_id).ok().ok_or(Error::NotFound)?;
    Ok(self.runtime.delete_message(caller, &thread, message).await?)
  }

  /// Run again the caller's failed reply `run_id` in a thread they reach, while nobody wrote in the thread since.
  ///
  /// # Errors
  /// Returns not found for a run or thread the caller does not reach, not retryable for a run that did not fail, is not a reply to
  /// people, is another person's, was retried already or that the chat moved past, or a database error.
  pub async fn retry(&self, caller: &Identity, thread_id: &str, run_id: &str) -> Result<()> {
    let run = RunId::from(Uuid::parse_str(run_id).ok().ok_or(Error::NotFound)?);
    let thread: ThreadId = thread_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.retry(caller, &thread, run).await?)
  }

  /// A page of a thread's transcript read together with its event cursor, its working and waiting runs and, on the newest page, its
  /// newest run when that failed: a client follows the chat's events after the cursor and misses nothing.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach, an invalid cursor, or a database, decryption or stored-data error.
  pub async fn page(&self, caller: &Identity, thread_id: &str, query: MessagesQuery) -> Result<MessagePage> {
    let thread: ThreadId = thread_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.page(caller, &thread, query).await?)
  }

  /// The runs of a space its Activity lists, as `query` asks: those that work or wait, or each chat's latest settled run.
  ///
  /// # Errors
  /// Returns an unknown-identifier error for a space identifier that is not a UUID, not found for a space the caller is not a member
  /// of, or a database, decryption or stored-data error.
  pub async fn activity(&self, caller: &Identity, space_id: &str, query: &RunsQuery) -> Result<Vec<RunActivity>> {
    let space: SpaceId = space_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.activity(caller, &space, query).await?)
  }

  /// A change each time a run of a space changes status. The stream ends when the reader stops polling it.
  ///
  /// # Errors
  /// Returns not found for a space the caller is not a member of, or a database or stored-data error; the stream yields them too.
  pub async fn space_events(&self, caller: &Identity, space_id: &str) -> Result<impl Stream<Item = Result<SpaceChange>> + Send + use<R>> {
    let space: SpaceId = space_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.space_events(caller, &space).await?.map_err(Error::from))
  }

  /// The events of a thread the caller reaches after the cursor `after`, then each new one as it is committed. The stream ends when the
  /// reader stops polling it, or when the caller no longer reaches the thread.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach, or a database error; the stream yields database and decryption errors.
  pub async fn events(
    &self,
    caller: &Identity,
    thread_id: &str,
    after: i64,
  ) -> Result<impl Stream<Item = Result<ChatEvent>> + Send + use<R>> {
    let thread: ThreadId = thread_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.events(caller, &thread, after).await?.map_err(Error::from))
  }

  /// Create a group chat of bots of one space the caller belongs to; it starts at the top of their list.
  ///
  /// # Errors
  /// Returns not found for a space the caller is not in, an invalid relationship for a bot of another space, or a database error.
  pub async fn create_group(&self, caller: &Identity, request: CreateGroup) -> Result<Chat> {
    Ok(self.runtime.create_group(caller, request).await?)
  }

  /// Add a bot of the group's space to a group chat; a bot already in it changes nothing.
  ///
  /// # Errors
  /// Returns not found, an invalid relationship for a full group or a bot of another space, or a database error.
  pub async fn join_group(&self, caller: &Identity, id: &str, request: JoinGroup) -> Result<Chat> {
    let group: ThreadId = id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.join_group(caller, &group, request).await?)
  }

  /// Delete a group chat the caller reaches.
  ///
  /// # Errors
  /// Returns not found, a bot-thread error for a bot's own chat (deleted with the bot), or a database error.
  pub async fn delete_group(&self, caller: &Identity, id: &str) -> Result<()> {
    let group: ThreadId = id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.delete_group(caller, &group).await?)
  }
}

impl<R: Runtime<Host = PostgresHost> + Clone> Engine<R> {
  /// Runs the bot runtime's workers and its relay of event signals to this process's followers, until `stop` is cancelled. A run cut
  /// short by the stop is taken over by a worker once its lease expires.
  pub fn start(&self, stop: CancellationToken) -> JoinHandle<()> {
    let runtime = self.runtime.clone();
    tokio::spawn(async move {
      tokio::select! {
        () = stop.cancelled() => {}
        () = runtime.work() => {}
      }
    })
  }
}

#[cfg(test)]
mod tests {
  use bot_runtime_testsupport::Verifications;
  use test_context::test_context;

  use crate::test_database::Database;

  #[test_context(Database)]
  #[tokio::test]
  async fn an_expired_lease_is_reclaimed_under_a_new_fence(database: &mut Database) {
    Verifications::new(database).an_expired_lease_is_reclaimed_under_a_new_fence().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_stale_fence_cannot_write(database: &mut Database) {
    Verifications::new(database).a_stale_fence_cannot_write().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn an_answered_ask_resumes_its_run(database: &mut Database) {
    Verifications::new(database).an_answered_ask_resumes_its_run().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn typed_text_answers_the_question_its_sender_waits_on(database: &mut Database) {
    Verifications::new(database)
      .typed_text_answers_the_question_its_sender_waits_on()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn another_persons_answer_is_refused(database: &mut Database) {
    Verifications::new(database).another_persons_answer_is_refused().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_message_sent_while_a_run_is_busy_steers_it_instead_of_queuing_a_second_run(database: &mut Database) {
    Verifications::new(database)
      .a_message_sent_while_a_run_is_busy_steers_it_instead_of_queuing_a_second_run()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn sending_a_message_to_a_bot_queues_exactly_one_run_and_a_resend_queues_nothing(database: &mut Database) {
    Verifications::new(database)
      .sending_a_message_to_a_bot_queues_exactly_one_run_and_a_resend_queues_nothing()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_message_without_a_model_is_refused(database: &mut Database) {
    Verifications::new(database).a_message_without_a_model_is_refused().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_new_bot_introduces_itself_with_a_question(database: &mut Database) {
    Verifications::new(database).a_new_bot_introduces_itself_with_a_question().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_bare_stop_stops_the_working_run_and_leaves_a_note(database: &mut Database) {
    Verifications::new(database)
      .a_bare_stop_stops_the_working_run_and_leaves_a_note()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_failed_reply_shows_its_failure_and_retries(database: &mut Database) {
    Verifications::new(database).a_failed_reply_shows_its_failure_and_retries().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn the_reply_is_written_once_and_marks_the_chat_unread(database: &mut Database) {
    Verifications::new(database)
      .the_reply_is_written_once_and_marks_the_chat_unread()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn events_after_a_cursor_arrive_in_order_and_a_signal_wakes_a_follower(database: &mut Database) {
    Verifications::new(database)
      .events_after_a_cursor_arrive_in_order_and_a_signal_wakes_a_follower()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_due_routine_fires_and_its_reply_lands_in_its_chat(database: &mut Database) {
    Verifications::new(database)
      .a_due_routine_fires_and_its_reply_lands_in_its_chat()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn two_workers_on_one_due_slot_fire_one_run(database: &mut Database) {
    Verifications::new(database).two_workers_on_one_due_slot_fire_one_run().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn three_missed_slots_fire_one_late_run(database: &mut Database) {
    Verifications::new(database).three_missed_slots_fire_one_late_run().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn five_identical_failures_pause_a_routine_with_a_note_in_its_chat(database: &mut Database) {
    Verifications::new(database)
      .five_identical_failures_pause_a_routine_with_a_note_in_its_chat()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn turning_a_paused_routine_on_clears_its_pause(database: &mut Database) {
    Verifications::new(database).turning_a_paused_routine_on_clears_its_pause().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn run_now_leaves_the_next_slot_alone(database: &mut Database) {
    Verifications::new(database).run_now_leaves_the_next_slot_alone().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_resent_run_now_queues_no_second_run(database: &mut Database) {
    Verifications::new(database).a_resent_run_now_queues_no_second_run().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_routine_stops_its_working_run(database: &mut Database) {
    Verifications::new(database).deleting_a_routine_stops_its_working_run().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn pausing_a_routine_lets_its_working_run_finish(database: &mut Database) {
    Verifications::new(database).pausing_a_routine_lets_its_working_run_finish().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_message_sent_during_a_routine_run_waits_for_its_own_run(database: &mut Database) {
    Verifications::new(database)
      .a_message_sent_during_a_routine_run_waits_for_its_own_run()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn the_fifty_first_active_routine_of_a_bot_is_refused(database: &mut Database) {
    Verifications::new(database)
      .the_fifty_first_active_routine_of_a_bot_is_refused()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_bot_schedules_a_repeating_routine_when_asked(database: &mut Database) {
    Verifications::new(database).a_bot_schedules_a_repeating_routine_when_asked().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_one_time_reminder_fires_once_and_turns_itself_off(database: &mut Database) {
    Verifications::new(database)
      .a_one_time_reminder_fires_once_and_turns_itself_off()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_bot_cannot_cancel_another_bots_routine(database: &mut Database) {
    Verifications::new(database).a_bot_cannot_cancel_another_bots_routine().await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_bot_cannot_schedule_work_for_a_bot_of_another_space(database: &mut Database) {
    Verifications::new(database)
      .a_bot_cannot_schedule_work_for_a_bot_of_another_space()
      .await;
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_bot_at_its_routine_limit_schedules_no_more_from_chat(database: &mut Database) {
    Verifications::new(database)
      .a_bot_at_its_routine_limit_schedules_no_more_from_chat()
      .await;
  }
}
