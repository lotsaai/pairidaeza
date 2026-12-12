//! One run of a bot over its models, in order. Rig's agent calls each model; a model that fails before the reply says anything gives
//! way to the next, when a backup may avoid the failure and another model remains.

use std::{error::Error as StdError, mem, vec};

use bot_runtime::{ModelConnection, RunFailure};
use futures_util::{StreamExt, stream};
use rig_agent::{
  AgentBuilder,
  agent::{MultiTurnStreamItem, StreamingResult},
  completion::PromptError,
};
use rig_core::{
  completion::OnUnsupported,
  driver::DynModel,
  operation::Completion,
  streaming::{Item, StreamEvent},
};

use crate::{
  Error, Result,
  ask::{AskUser, StopAtQuestion},
  prompt::SystemPrompt,
  reasoning::Thinking,
  reply::Draft,
  transcript::Transcript,
  turn::{Reply, RunEnd, RunEvent, RunRequest, RunStream},
};

/// The most model calls one model makes in a run: the first, and two more after `ask_user` calls that broke its limits.
const MODEL_CALLS: usize = 3;

/// Connects the model a connection names.
pub(crate) trait Connect {
  /// The model `connection` names, reached with its key.
  fn connect(&mut self, connection: &ModelConnection) -> Result<DynModel<Completion>>;
}

/// The tools a run offers its bot besides `ask_user`.
pub(crate) trait Tools: Send + Sync {
  /// `agent` with the tools added.
  fn add(&self, agent: AgentBuilder) -> AgentBuilder;
}

/// No tools besides `ask_user`.
impl Tools for () {
  fn add(&self, agent: AgentBuilder) -> AgentBuilder {
    agent
  }
}

/// Where a run is.
enum Step {
  /// The next model is to be called.
  Next,
  /// A model is being called.
  Calling(StreamingResult),
  /// The last model called failed.
  Failed(Error),
  /// The run ended.
  Ended,
}

/// A run of a bot: what it reads, the models left to try and what the model being called has written.
pub(crate) struct Run<C> {
  /// Connects each model before it is called.
  connect: C,
  /// The run, without its models.
  request: RunRequest,
  /// The models left to try, in order.
  connections: vec::IntoIter<ModelConnection>,
  /// Where the run is.
  step: Step,
  /// The reply of the model being called.
  draft: Draft,
  /// The tools the bot may call besides `ask_user`.
  tools: Box<dyn Tools>,
}

impl<C: Connect + Send + 'static> Run<C> {
  /// A run of `request`, connecting its models with `connect`.
  pub(crate) fn new(mut request: RunRequest, connect: C) -> Self {
    let connections = mem::take(&mut request.models).into_iter();
    Self {
      connect,
      request,
      connections,
      step: Step::Next,
      draft: Draft::default(),
      tools: Box::new(()),
    }
  }

  /// The run, offering its bot `tools` besides `ask_user`.
  pub(crate) fn with_tools(mut self, tools: impl Tools + 'static) -> Self {
    self.tools = Box::new(tools);
    self
  }

  /// The run's events; `RunEvent::Ended` is the last. Nothing runs until the stream is polled, and dropping it stops the run.
  pub(crate) fn stream(self) -> RunStream {
    Box::pin(stream::unfold(self, |mut run| async move {
      let event = run.next().await?;
      Some((event, run))
    }))
  }

  /// The run's next event, or `None` once it ended.
  async fn next(&mut self) -> Option<RunEvent> {
    loop {
      match mem::replace(&mut self.step, Step::Ended) {
        Step::Ended => return None,
        Step::Next => {
          if let Some(event) = self.call() {
            return Some(event);
          }
        }
        Step::Failed(error) => {
          if let Some(end) = self.fail(error) {
            return Some(end);
          }
          self.step = Step::Next;
        }
        Step::Calling(mut reply) => match reply.next().await {
          Some(Ok(item)) => {
            self.step = Step::Calling(reply);
            if let Some(event) = self.hear(item) {
              return Some(event);
            }
          }
          Some(Err(PromptError::Cancelled { .. })) if self.draft.asks() => {
            let reply = Reply::from(mem::take(&mut self.draft));
            return Some(self.end(RunEnd::Asked(reply)));
          }
          Some(Err(error)) => self.step = Step::Failed(Error::Run(Box::new(error))),
          None => self.step = Step::Failed(Error::Unfinished),
        },
      }
    }
  }

  /// Starts calling the next model and announces it. With no model at all, the run is left to fail as needing one.
  fn call(&mut self) -> Option<RunEvent> {
    let Some(connection) = self.connections.next() else {
      self.step = Step::Failed(Error::NoModel);
      return None;
    };
    self.draft = Draft::default();
    self.step = match self.agent(&connection) {
      Ok(reply) => Step::Calling(reply),
      Err(error) => Step::Failed(error),
    };
    Some(RunEvent::Calling {
      provider: connection.provider,
      model: connection.model,
      thinking: connection.thinking,
    })
  }

  /// Rig's agent run of the bot on the model `connection` names.
  fn agent(&mut self, connection: &ModelConnection) -> Result<StreamingResult> {
    let model = self.connect.connect(connection)?;
    let transcript = Transcript::try_from(&self.request)?;
    let agent = AgentBuilder::new(model)
      .preamble(SystemPrompt::from(&self.request).to_string())
      .tool(AskUser)
      .add_hook(StopAtQuestion)
      .default_max_turns(MODEL_CALLS)
      .on_unsupported(OnUnsupported::Ignore);
    let mut agent = self.tools.add(agent);
    if let Some(max_tokens) = connection.max_tokens {
      agent = agent.max_tokens(max_tokens);
    }
    if let Some(level) = connection.thinking {
      agent = agent.reasoning(Thinking(level));
    }
    Ok(agent.build().prompt(transcript.prompt).history(transcript.history).stream())
  }

  /// What the reply gains from an item of Rig's run, and the event that tells of it.
  fn hear(&mut self, item: MultiTurnStreamItem) -> Option<RunEvent> {
    match item {
      MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Text { text, .. })) => {
        self.draft.grow(&text);
        Some(RunEvent::Text(text))
      }
      MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Reasoning { .. })) => {
        self.draft.think().then_some(RunEvent::Thinking)
      }
      MultiTurnStreamItem::ToolCall { tool_call } => {
        self.draft.hear(&tool_call);
        None
      }
      MultiTurnStreamItem::FinalResponse(_) => {
        let reply = Reply::from(mem::take(&mut self.draft));
        let end = if reply.blocks.is_empty() && !self.request.may_stay_silent {
          RunEnd::Failed {
            failure: RunFailure::Output,
            reply,
          }
        } else {
          RunEnd::Completed(reply)
        };
        Some(self.end(end))
      }
      _ => None,
    }
  }

  /// Logs why the model failed, then ends the run, unless the reply said nothing, a backup may avoid the failure and another model
  /// remains.
  fn fail(&mut self, error: Error) -> Option<RunEvent> {
    let failure = RunFailure::from(&error);
    tracing::warn!(
      error = &error as &(dyn StdError + 'static),
      failure = failure.as_ref(),
      "a bot run's model failed"
    );
    if self.draft.said_nothing() && failure.falls_back() && !self.connections.as_slice().is_empty() {
      return None;
    }
    let reply = Reply::from(mem::take(&mut self.draft));
    Some(self.end(RunEnd::Failed { failure, reply }))
  }

  /// Ends the run.
  fn end(&mut self, end: RunEnd) -> RunEvent {
    self.step = Step::Ended;
    RunEvent::Ended(end)
  }
}

#[cfg(test)]
mod tests {
  use std::collections::VecDeque;

  use bot_runtime::{Bot, RunTrigger};
  use http::StatusCode;
  use protocol::{AskAction, AskBlock, AskStatus, BotDefinition, MessageBlock, TextBlock, ThinkingLevel};
  use rig_core::{
    ProviderResponseError,
    test_utils::{MockCompletionModel, MockError, MockStreamEvent},
  };
  use secrecy::SecretString;
  use serde_json::json;
  use tokio::task;

  use super::*;
  use crate::{ask::Limit, provider::Providers, recorded::Recorded, turn::RunInput};

  /// Asks for a plain reply.
  const HELLO: &str = "Say hello in one short sentence.";

  /// Asks for no reply at all.
  const SILENCE: &str = "Reply with nothing at all. Your reply must be empty: no words, no punctuation and no tool call.";

  /// Asks for one question.
  const ASK: &str = "Ask me which day suits me, Monday or Friday. Use the ask_user tool, and write nothing else.";

  /// Asks for a question that breaks the limit of at least two options.
  const ONE_OPTION: &str = "Call the ask_user tool with the question \"Which day?\" and exactly one option, \"Monday\". Offer no \
                            second option.";

  /// Asks for a question that breaks a limit, then for words once the tool says so.
  const ONE_OPTION_THEN_SAY: &str = "Call the ask_user tool with the question \"Which day?\" and exactly one option, \"Monday\". \
                                     Offer no second option. When the tool reports an error, do not call it again: reply with the \
                                     words Monday then.";

  /// Asks for two questions in one turn.
  const TWO_ASKS: &str = "In this one turn, call the ask_user tool twice: first with the question \"Which day?\" and the options \
                          \"Monday\" and \"Friday\", then with the question \"What time?\" and the options \"Morning\" and \
                          \"Evening\". Make both calls before you stop, and write nothing else.";

  /// Asks for a question that breaks a limit, again every time the tool says so.
  const ONE_OPTION_ALWAYS: &str = "This is a test of a tool's error handling. Call the ask_user tool with the question \"Which \
                                   day?\" and exactly one option, \"Monday\". Every time the tool reports an error, call it again \
                                   with exactly the same arguments. Never offer a second option, and never reply with words.";

  /// Models from a script, connected in the order the run asks for them: for the failures a provider gives only when it fails.
  struct Scripted(VecDeque<MockCompletionModel>);

  impl Connect for Scripted {
    fn connect(&mut self, _connection: &ModelConnection) -> Result<DynModel<Completion>> {
      Ok(self.0.pop_front().expect("a scripted model for each connection").into())
    }
  }

  /// A run of the default bot told `prompt`, over `models`.
  fn told(prompt: &str, models: Vec<ModelConnection>) -> RunRequest {
    RunRequest {
      bot: Bot {
        id: "0190b6c4-0d7a-7c3e-9b1a-2f4e5d6c7c01".parse().expect("a bot id"),
        parent_bot_id: None,
        definition: BotDefinition::default(),
      },
      trigger: RunTrigger::User,
      group: false,
      input: RunInput::Prompt(prompt.into()),
      models,
      may_stay_silent: false,
    }
  }

  /// A run over `models` scripted models.
  fn request(models: usize) -> RunRequest {
    told(
      "Hello",
      (0..models)
        .map(|index| ModelConnection {
          provider: "mock".into(),
          base_url: None,
          model: format!("model-{index}"),
          api_key: SecretString::from("key"),
          thinking: None,
          max_tokens: None,
        })
        .collect(),
    )
  }

  fn model(turns: impl IntoIterator<Item = Vec<MockStreamEvent>>) -> MockCompletionModel {
    MockCompletionModel::from_stream_turns(turns)
  }

  fn said(text: &str) -> Vec<MockStreamEvent> {
    vec![MockStreamEvent::text(text), MockStreamEvent::final_response_with_default_usage()]
  }

  fn failing(error: MockError) -> MockCompletionModel {
    model([vec![MockStreamEvent::Error(error)]])
  }

  fn replied(status: u16, body: &str) -> MockError {
    MockError::ProviderResponse(ProviderResponseError::new(
      StatusCode::from_u16(status).expect("an HTTP status"),
      body,
    ))
  }

  fn text(text: &str) -> MessageBlock {
    MessageBlock::Text(TextBlock { text: text.into() })
  }

  fn question(text: &str, options: &[&str]) -> MessageBlock {
    MessageBlock::Ask(AskBlock {
      text: text.into(),
      status: Some(AskStatus::Pending),
      answer: None,
      answer_message_id: None,
      actions: options
        .iter()
        .enumerate()
        .map(|(index, label)| AskAction {
          id: format!("option-{}", index + 1),
          label: (*label).to_owned(),
          outcome: None,
        })
        .collect(),
      detail: None,
      instruction_update: None,
    })
  }

  async fn events(request: RunRequest, models: impl IntoIterator<Item = MockCompletionModel>) -> Vec<RunEvent> {
    Run::new(request, Scripted(models.into_iter().collect())).stream().collect().await
  }

  async fn ended(request: RunRequest, models: impl IntoIterator<Item = MockCompletionModel>) -> Option<RunEnd> {
    match events(request, models).await.pop() {
      Some(RunEvent::Ended(end)) => Some(end),
      _ => None,
    }
  }

  async fn failure(model: MockCompletionModel) -> Option<RunFailure> {
    match ended(request(1), [model]).await {
      Some(RunEnd::Failed { failure, .. }) => Some(failure),
      _ => None,
    }
  }

  /// The events of `request` over the replies its models' provider gave.
  async fn replayed(request: RunRequest) -> Vec<RunEvent> {
    Run::new(request, Providers).stream().collect().await
  }

  /// What a run ended with.
  fn end(events: &[RunEvent]) -> Option<&RunEnd> {
    match events.last() {
      Some(RunEvent::Ended(end)) => Some(end),
      _ => None,
    }
  }

  /// The words a run's text deltas spell.
  fn spoken(events: &[RunEvent]) -> String {
    events
      .iter()
      .filter_map(|event| match event {
        RunEvent::Text(delta) => Some(delta.as_str()),
        _ => None,
      })
      .collect()
  }

  #[tokio::test]
  async fn each_model_is_announced_with_its_thinking_level_before_it_is_called() {
    let recorded = Recorded::start("announced_with_its_thinking_level").await;
    let mut thinking = recorded.connection();
    thinking.thinking = Some(ThinkingLevel::High);
    let announced = RunEvent::Calling {
      provider: thinking.provider.clone(),
      model: thinking.model.clone(),
      thinking: thinking.thinking,
    };
    let events = replayed(told(HELLO, vec![thinking])).await;
    assert_eq!(events.first(), Some(&announced));
    recorded.finish().await;
  }

  #[tokio::test]
  async fn each_text_delta_grows_the_reply() {
    let recorded = Recorded::start("a_reply_in_deltas").await;
    let events = replayed(told(HELLO, vec![recorded.connection()])).await;
    let deltas = events.iter().filter(|event| matches!(event, RunEvent::Text(_))).count();
    assert!(
      deltas > 1 && matches!(end(&events), Some(RunEnd::Completed(reply)) if reply.blocks == [text(&spoken(&events))]),
      "{events:?}"
    );
    recorded.finish().await;
  }

  #[tokio::test]
  async fn thinking_is_announced_once_for_each_model_at_its_first_reasoning() {
    let first = model([vec![
      MockStreamEvent::reasoning_delta("Let me"),
      MockStreamEvent::reasoning_delta(" see"),
      MockStreamEvent::Error(replied(503, "{}")),
    ]]);
    let second = model([vec![
      MockStreamEvent::reasoning_delta("Hm"),
      MockStreamEvent::text("Hi"),
      MockStreamEvent::final_response_with_default_usage(),
    ]]);
    let events = events(request(2), [first, second]).await;
    assert_eq!(events.iter().filter(|event| **event == RunEvent::Thinking).count(), 2);
  }

  #[tokio::test]
  async fn a_completed_reply_ends_the_run_last() {
    let recorded = Recorded::start("a_completed_reply").await;
    let events = replayed(told(HELLO, vec![recorded.connection()])).await;
    assert_eq!(
      events.last(),
      Some(&RunEvent::Ended(RunEnd::Completed(Reply {
        blocks: vec![text(&spoken(&events))],
        tools: Vec::new(),
      })))
    );
    recorded.finish().await;
  }

  #[tokio::test]
  async fn a_failure_after_text_ends_the_run_with_the_text_so_far() {
    let cut = model([vec![
      MockStreamEvent::text("The flights"),
      MockStreamEvent::Error(replied(503, "{}")),
    ]]);
    assert_eq!(
      ended(request(1), [cut]).await,
      Some(RunEnd::Failed {
        failure: RunFailure::Overloaded,
        reply: Reply {
          blocks: vec![text("The flights")],
          tools: Vec::new(),
        },
      })
    );
  }

  #[tokio::test]
  async fn a_reply_that_says_nothing_fails_as_unusable() {
    let recorded = Recorded::start("a_silent_reply").await;
    let events = replayed(told(SILENCE, vec![recorded.connection()])).await;
    assert_eq!(
      end(&events),
      Some(&RunEnd::Failed {
        failure: RunFailure::Output,
        reply: Reply::default(),
      })
    );
    recorded.finish().await;
  }

  #[tokio::test]
  async fn a_reply_that_says_nothing_completes_a_run_free_to_stay_silent() {
    let recorded = Recorded::start("a_silent_reply_allowed").await;
    let mut silent = told(SILENCE, vec![recorded.connection()]);
    silent.may_stay_silent = true;
    let events = replayed(silent).await;
    assert_eq!(end(&events), Some(&RunEnd::Completed(Reply::default())));
    recorded.finish().await;
  }

  #[tokio::test]
  async fn a_model_that_fails_before_saying_anything_gives_way_to_the_next() {
    let events = events(request(2), [failing(replied(503, "{}")), model([said("Hi")])]).await;
    assert_eq!(
      events.last(),
      Some(&RunEvent::Ended(RunEnd::Completed(Reply {
        blocks: vec![text("Hi")],
        tools: Vec::new(),
      })))
    );
  }

  #[tokio::test]
  async fn a_model_that_failed_after_saying_something_does_not_give_way() {
    let backup = model([said("Hi")]);
    let cut = model([vec![
      MockStreamEvent::text("The flights"),
      MockStreamEvent::Error(replied(503, "{}")),
    ]]);
    events(request(2), [cut, backup.clone()]).await;
    assert_eq!(backup.request_count(), 0);
  }

  #[tokio::test]
  async fn a_failure_every_model_shares_does_not_give_way() {
    let backup = model([said("Hi")]);
    events(request(2), [failing(replied(413, "{}")), backup.clone()]).await;
    assert_eq!(backup.request_count(), 0);
  }

  #[tokio::test]
  async fn the_last_models_failure_ends_the_run() {
    assert_eq!(
      ended(request(2), [failing(replied(503, "{}")), failing(replied(401, "{}"))]).await,
      Some(RunEnd::Failed {
        failure: RunFailure::Auth,
        reply: Reply::default(),
      })
    );
  }

  #[tokio::test]
  async fn a_run_with_no_model_needs_one() {
    assert_eq!(
      ended(request(0), []).await,
      Some(RunEnd::Failed {
        failure: RunFailure::ModelRequired,
        reply: Reply::default(),
      })
    );
  }

  #[tokio::test]
  async fn rejected_credentials_fail_as_auth() {
    assert_eq!(failure(failing(replied(401, "{}"))).await, Some(RunFailure::Auth));
  }

  #[tokio::test]
  async fn a_rate_limit_fails_as_rate() {
    assert_eq!(failure(failing(replied(429, "{}"))).await, Some(RunFailure::Rate));
  }

  #[tokio::test]
  async fn an_overloaded_provider_fails_as_overloaded() {
    assert_eq!(failure(failing(replied(503, "{}"))).await, Some(RunFailure::Overloaded));
  }

  #[tokio::test]
  async fn a_broken_connection_fails_as_unreachable() {
    let broken = MockError::ProviderResponse(ProviderResponseError::without_status("connection reset").with_transient(Some(true)));
    assert_eq!(failure(failing(broken)).await, Some(RunFailure::Unreachable));
  }

  #[tokio::test]
  async fn a_stalled_reply_fails_as_timeout() {
    assert_eq!(failure(failing(replied(504, "{}"))).await, Some(RunFailure::Timeout));
  }

  #[tokio::test]
  async fn an_overflowing_conversation_fails_as_context() {
    assert_eq!(failure(failing(replied(413, "{}"))).await, Some(RunFailure::Context));
  }

  #[tokio::test]
  async fn a_model_the_provider_does_not_have_fails_as_model() {
    assert_eq!(failure(failing(replied(404, "{}"))).await, Some(RunFailure::Model));
  }

  #[tokio::test]
  async fn a_payment_required_fails_as_credit() {
    assert_eq!(failure(failing(replied(402, "{}"))).await, Some(RunFailure::Credit));
  }

  #[tokio::test]
  async fn a_spent_quota_code_fails_as_credit() {
    let spent = replied(
      429,
      r#"{"error":{"code":"insufficient_quota","message":"You exceeded your current quota."}}"#,
    );
    assert_eq!(failure(failing(spent)).await, Some(RunFailure::Credit));
  }

  #[tokio::test]
  async fn another_final_failure_fails_as_provider() {
    assert_eq!(failure(failing(replied(400, "{}"))).await, Some(RunFailure::Provider));
  }

  #[tokio::test]
  async fn a_refusal_fails_as_provider() {
    let refused = MockError::ProviderResponse(ProviderResponseError::new(StatusCode::BAD_REQUEST, "{}").with_refusal(true));
    assert_eq!(failure(failing(refused)).await, Some(RunFailure::Provider));
  }

  #[tokio::test]
  async fn a_thread_with_nothing_to_answer_fails_as_internal() {
    let mut empty = request(1);
    empty.input = RunInput::Thread(Vec::new());
    assert!(matches!(
      ended(empty, [model([said("Hi")])]).await,
      Some(RunEnd::Failed {
        failure: RunFailure::Internal,
        ..
      })
    ));
  }

  #[tokio::test]
  async fn a_question_ends_the_run_as_asked() {
    let recorded = Recorded::start("a_question").await;
    let events = replayed(told(ASK, vec![recorded.connection()])).await;
    assert!(
      matches!(
        end(&events),
        Some(RunEnd::Asked(Reply { blocks, tools }))
          if matches!(blocks.as_slice(), [MessageBlock::Ask(ask)] if ask.status == Some(AskStatus::Pending) && ask.actions.len() >= 2)
            && matches!(tools.as_slice(), [exchange] if exchange.result.is_none())
      ),
      "{events:?}"
    );
    recorded.finish().await;
  }

  #[tokio::test]
  async fn a_question_stops_the_run_before_the_model_is_called_again() {
    let recorded = Recorded::start("a_question_asked_once").await;
    let events = replayed(told(ASK, vec![recorded.connection()])).await;
    recorded.finish().await;
    assert!(
      matches!(end(&events), Some(RunEnd::Asked(_))) && Recorded::requests("a_question_asked_once").len() == 1,
      "{events:?}"
    );
  }

  #[tokio::test]
  async fn every_question_of_the_turn_is_asked_in_call_order() {
    let recorded = Recorded::start("two_questions").await;
    let events = replayed(told(TWO_ASKS, vec![recorded.connection()])).await;
    assert!(
      matches!(
        end(&events),
        Some(RunEnd::Asked(Reply { blocks, tools }))
          if *blocks == [question("Which day?", &["Monday", "Friday"]), question("What time?", &["Morning", "Evening"])]
            && tools.len() == 2
      ),
      "{events:?}"
    );
    recorded.finish().await;
  }

  #[tokio::test]
  async fn the_text_before_a_question_comes_first() {
    // Scripted: the provider sends a tool call with no text beside it, however the model is asked.
    let asks = model([vec![
      MockStreamEvent::text("Sure."),
      MockStreamEvent::tool_call(
        "part-call-1",
        "ask_user",
        json!({"question": "Which day?", "options": ["Monday", "Friday"]}),
      )
      .with_call_id("call-1"),
      MockStreamEvent::final_response_with_default_usage(),
    ]]);
    let blocks = match ended(request(1), [asks]).await {
      Some(RunEnd::Asked(reply)) => reply.blocks,
      _ => Vec::new(),
    };
    assert_eq!(blocks, vec![text("Sure."), question("Which day?", &["Monday", "Friday"])]);
  }

  #[tokio::test]
  async fn a_question_that_breaks_a_limit_is_answered_with_the_limit() {
    let recorded = Recorded::start("a_question_with_one_option").await;
    replayed(told(ONE_OPTION, vec![recorded.connection()])).await;
    recorded.finish().await;
    let limit = serde_json::to_string(&Limit::OptionCount.to_string()).expect("the limit as JSON text");
    let requests = Recorded::requests("a_question_with_one_option");
    assert!(
      requests.get(1).is_some_and(|answered| answered.contains(limit.trim_matches('"'))),
      "{requests:?}"
    );
  }

  #[tokio::test]
  async fn a_run_corrected_within_its_budget_completes() {
    let recorded = Recorded::start("a_corrected_question").await;
    let events = replayed(told(ONE_OPTION_THEN_SAY, vec![recorded.connection()])).await;
    recorded.finish().await;
    assert!(
      matches!(
        end(&events),
        Some(RunEnd::Completed(Reply { blocks, tools })) if *blocks == [text(&spoken(&events))] && tools.is_empty()
      ) && Recorded::requests("a_corrected_question").len() > 1,
      "{events:?}"
    );
  }

  #[tokio::test]
  async fn a_run_past_its_budget_fails_as_unusable() {
    let recorded = Recorded::start("a_question_never_corrected").await;
    let events = replayed(told(ONE_OPTION_ALWAYS, vec![recorded.connection()])).await;
    assert!(
      matches!(
        end(&events),
        Some(RunEnd::Failed {
          failure: RunFailure::Output,
          ..
        })
      ),
      "{events:?}"
    );
    recorded.finish().await;
  }

  #[tokio::test]
  async fn dropping_the_stream_stops_the_run() {
    let recorded = Recorded::start("a_dropped_run").await;
    let mut run = Run::new(told(ONE_OPTION_THEN_SAY, vec![recorded.connection()]), Providers).stream();
    while let Some(event) = run.next().await {
      if event == RunEvent::Thinking {
        break;
      }
    }
    drop(run);
    for _ in 0..10 {
      task::yield_now().await;
    }
    recorded.finish().await;
    assert_eq!(Recorded::requests("a_dropped_run").len(), 1);
  }

  #[tokio::test]
  async fn the_thinking_level_reaches_the_model_with_unsupported_options_ignored() {
    let recorded = Recorded::start("a_reply_with_thinking").await;
    let mut thinking = recorded.connection();
    thinking.thinking = Some(ThinkingLevel::High);
    let events = replayed(told(HELLO, vec![thinking])).await;
    recorded.finish().await;
    let requests = Recorded::requests("a_reply_with_thinking");
    assert!(
      matches!(end(&events), Some(RunEnd::Completed(_))) && requests.first().is_some_and(|request| request.contains("\"high\"")),
      "{requests:?}"
    );
  }

  #[tokio::test]
  async fn the_token_limit_reaches_the_model() {
    let recorded = Recorded::start("a_reply_with_a_token_limit").await;
    let mut limited = recorded.connection();
    limited.max_tokens = Some(512);
    replayed(told(HELLO, vec![limited])).await;
    recorded.finish().await;
    let requests = Recorded::requests("a_reply_with_a_token_limit");
    assert!(requests.first().is_some_and(|request| request.contains("512")), "{requests:?}");
  }

  #[tokio::test]
  async fn a_provider_rig_does_not_serve_fails_the_run_as_needing_a_model() {
    let unserved = ModelConnection {
      provider: "acme".into(),
      base_url: None,
      model: "model".into(),
      api_key: SecretString::from("key"),
      thinking: None,
      max_tokens: None,
    };
    let events = replayed(told(HELLO, vec![unserved])).await;
    assert!(matches!(
      end(&events),
      Some(RunEnd::Failed {
        failure: RunFailure::ModelRequired,
        ..
      })
    ));
  }

  #[tokio::test]
  async fn a_real_model_streams_its_reply_and_completes() {
    let recorded = Recorded::start("a_reply").await;
    let events = replayed(told(HELLO, vec![recorded.connection()])).await;
    assert!(
      events.iter().any(|event| matches!(event, RunEvent::Text(_))) && matches!(end(&events), Some(RunEnd::Completed(_))),
      "{events:?}"
    );
    recorded.finish().await;
  }

  #[tokio::test]
  async fn a_wrong_key_fails_the_run_as_rejected() {
    let recorded = Recorded::start("a_wrong_key").await;
    let events = replayed(told(HELLO, vec![recorded.wrong_key()])).await;
    assert!(
      matches!(
        end(&events),
        Some(RunEnd::Failed {
          failure: RunFailure::Auth,
          ..
        })
      ),
      "{events:?}"
    );
    recorded.finish().await;
  }
}
