use std::{error::Error as StdError, mem, vec};

use bot_runtime::{ModelConnection, ModelUsage, RunFailure};
use futures_util::{StreamExt, stream};
use rig_agent::{
  AgentBuilder,
  agent::{MultiTurnStreamItem, StreamingResult},
  completion::PromptError,
};
use rig_core::{
  completion::{OnUnsupported, Usage},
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

const MODEL_CALLS: usize = 3;

pub(crate) trait Connect {
  fn connect(&mut self, connection: &ModelConnection) -> Result<AgentBuilder>;

  fn cause(&mut self, reported: Error) -> Error {
    reported
  }
}

pub(crate) trait Tools: Send + Sync {
  fn add(&self, agent: AgentBuilder) -> AgentBuilder;
}

impl Tools for () {
  fn add(&self, agent: AgentBuilder) -> AgentBuilder {
    agent
  }
}

enum Step {
  Next,
  Calling(StreamingResult),
  Failed(Error),
  Ended,
}

pub(crate) struct Run<C> {
  connect: C,
  request: RunRequest,
  connections: vec::IntoIter<ModelConnection>,
  step: Step,
  draft: Draft,
  tools: Box<dyn Tools>,
  called: bool,
}

impl<C: Connect + Send + 'static> Run<C> {
  pub(crate) fn new(mut request: RunRequest, connect: C) -> Self {
    let connections = mem::take(&mut request.models).into_iter();
    Self {
      connect,
      request,
      connections,
      step: Step::Next,
      draft: Draft::default(),
      tools: Box::new(()),
      called: false,
    }
  }

  pub(crate) fn with_tools(mut self, tools: impl Tools + 'static) -> Self {
    self.tools = Box::new(tools);
    self
  }

  pub(crate) fn stream(self) -> RunStream {
    Box::pin(stream::unfold(self, |mut run| async move {
      let event = run.next().await?;
      Some((event, run))
    }))
  }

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
    let backup = mem::replace(&mut self.called, true);
    Some(RunEvent::Calling {
      provider: connection.provider,
      model: connection.model,
      thinking: connection.thinking,
      connection: connection.connection,
      backup,
    })
  }

  fn agent(&mut self, connection: &ModelConnection) -> Result<StreamingResult> {
    let agent = self.connect.connect(connection)?;
    let transcript = Transcript::try_from(&self.request)?;
    let agent = agent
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
      MultiTurnStreamItem::CompletionCall(call) => Some(RunEvent::Used(used(call.usage))),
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

  fn fail(&mut self, error: Error) -> Option<RunEvent> {
    let error = self.connect.cause(error);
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

  fn end(&mut self, end: RunEnd) -> RunEvent {
    self.step = Step::Ended;
    RunEvent::Ended(end)
  }
}

fn used(usage: Usage) -> ModelUsage {
  ModelUsage {
    input_tokens: usage.input_tokens,
    output_tokens: usage.output_tokens,
    total_tokens: usage.total_tokens,
    cached_tokens: usage.cached_input_tokens,
    cost_usd: usage.cost.filter(|cost| cost.is_complete()).map(|cost| cost.total),
  }
}

#[cfg(test)]
mod tests {
  use std::collections::VecDeque;

  use bot_runtime::{Bot, Credential, Message, MessageId, ToolCall, ToolExchange};
  use http::StatusCode;
  use jiff::Timestamp;
  use protocol::{AskAction, AskBlock, AskStatus, BotDefinition, MessageBlock, MessageRole, RunTrigger, TextBlock, ThinkingLevel};
  use rig_core::{
    ProviderResponseError,
    test_utils::{MockCompletionModel, MockError, MockStreamEvent},
  };
  use secrecy::SecretString;
  use serde_json::json;
  use tokio::task;

  use super::*;
  use crate::{
    ask::Limit,
    provider::Provider,
    recorded::Recorded,
    turn::{Heard, RunInput},
  };

  const HELLO: &str = "Say hello in one short sentence.";

  const ASK: &str = "Ask me which day suits me, Monday or Friday. Use the ask_user tool, and write nothing else.";

  const ONE_OPTION_THEN_SAY: &str = "Call the ask_user tool with the question \"Which day?\" and exactly one option, \"Monday\". \
                                     Offer no second option. When the tool reports an error, do not call it again: reply with the \
                                     words Monday then.";

  const TWO_ASKS: &str = "In this one turn, call the ask_user tool twice: first with the question \"Which day?\" and the options \
                          \"Monday\" and \"Friday\", then with the question \"What time?\" and the options \"Morning\" and \
                          \"Evening\". Make both calls before you stop, and write nothing else.";

  struct Scripted(VecDeque<MockCompletionModel>);

  impl Connect for Scripted {
    fn connect(&mut self, _connection: &ModelConnection) -> Result<AgentBuilder> {
      Ok(AgentBuilder::new(self.0.pop_front().expect("a scripted model for each connection")))
    }
  }

  struct Keyed;

  impl Connect for Keyed {
    fn connect(&mut self, connection: &ModelConnection) -> Result<AgentBuilder> {
      let Credential::ApiKey(key) = &connection.credential else {
        panic!("a connection with a key");
      };
      Ok(AgentBuilder::new(
        connection.provider.parse::<Provider>()?.connect(connection, key)?,
      ))
    }
  }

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

  fn request(models: usize) -> RunRequest {
    told(
      "Hello",
      (0..models)
        .map(|index| ModelConnection {
          provider: "mock".into(),
          base_url: None,
          model: format!("model-{index}"),
          credential: Credential::ApiKey(SecretString::from("key")),
          connection: None,
          own_model: false,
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

  async fn replayed(request: RunRequest) -> Vec<RunEvent> {
    Run::new(request, Keyed).stream().collect().await
  }

  fn end(events: &[RunEvent]) -> Option<&RunEnd> {
    match events.last() {
      Some(RunEvent::Ended(end)) => Some(end),
      _ => None,
    }
  }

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
      connection: None,
      backup: false,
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
    assert!(
      events
        .iter()
        .any(|event| matches!(event, RunEvent::Used(usage) if usage.input_tokens.is_some_and(|tokens| tokens > 0)))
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
    // Scripted: the test model will not stay silent, however it is asked.
    let silent = model([vec![MockStreamEvent::final_response_with_default_usage()]]);
    assert_eq!(
      ended(request(1), [silent]).await,
      Some(RunEnd::Failed {
        failure: RunFailure::Output,
        reply: Reply::default(),
      })
    );
  }

  #[tokio::test]
  async fn a_reply_that_says_nothing_completes_a_run_free_to_stay_silent() {
    // Scripted: the test model will not stay silent, however it is asked.
    let silent = model([vec![MockStreamEvent::final_response_with_default_usage()]]);
    let mut free = request(1);
    free.may_stay_silent = true;
    assert_eq!(ended(free, [silent]).await, Some(RunEnd::Completed(Reply::default())));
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

  fn one_option(turn: usize) -> Vec<MockStreamEvent> {
    vec![
      MockStreamEvent::tool_call(
        format!("part-call-{turn}"),
        "ask_user",
        json!({"question": "Which day?", "options": ["Monday"]}),
      )
      .with_call_id(format!("call-{turn}")),
      MockStreamEvent::final_response_with_default_usage(),
    ]
  }

  #[tokio::test]
  async fn a_question_that_breaks_a_limit_is_answered_with_the_limit() {
    // Scripted: the test model will not offer a single option, however it is asked.
    let asks = model([one_option(1), said("Monday then.")]);
    ended(request(1), [asks.clone()]).await;
    let requests = asks.requests();
    assert!(
      requests
        .get(1)
        .is_some_and(|answered| format!("{answered:?}").contains(&Limit::OptionCount.to_string())),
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
    // Scripted: the test model will not repeat a call the tool refused, however it is asked.
    let insists = model((1..=MODEL_CALLS + 1).map(one_option));
    assert!(matches!(
      ended(request(1), [insists]).await,
      Some(RunEnd::Failed {
        failure: RunFailure::Output,
        ..
      })
    ));
  }

  #[tokio::test]
  async fn dropping_the_stream_stops_the_run() {
    let recorded = Recorded::start("a_dropped_run").await;
    let mut run = Run::new(told(ONE_OPTION_THEN_SAY, vec![recorded.connection()]), Keyed).stream();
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
      credential: Credential::ApiKey(SecretString::from("key")),
      connection: None,
      own_model: false,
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

  #[tokio::test]
  async fn an_answered_introduction_gets_a_reply() {
    let recorded = Recorded::start("an_answered_introduction").await;
    let typed_id = MessageId::parse("0190b6c4-0d7a-7c3e-9b1a-2f4e5d6c7b02").expect("an id");
    let intro = Message {
      id: MessageId::parse("0190b6c4-0d7a-7c3e-9b1a-2f4e5d6c7b01").expect("an id"),
      thread_id: "0190b6c4-0d7a-7c3e-9b1a-2f4e5d6c7d01".parse().expect("a thread"),
      role: MessageRole::Bot,
      blocks: vec![MessageBlock::Ask(AskBlock {
        text: "Hi! What do you want me for?".into(),
        status: Some(AskStatus::Answered),
        answer: Some("what does next week look like?".into()),
        answer_message_id: Some(typed_id.to_string()),
        actions: Vec::new(),
        detail: None,
        instruction_update: None,
      })],
      bot_id: Some("0190b6c4-0d7a-7c3e-9b1a-2f4e5d6c7c01".parse().expect("a bot")),
      author: None,
      reply_to: None,
      created_at: Timestamp::UNIX_EPOCH,
      tool_history: vec![ToolExchange {
        call: ToolCall {
          id: "call-1".into(),
          name: "ask_user".into(),
          arguments: json!({"question": "Hi! What do you want me for?", "options": ["Plan my week", "Research"]}),
        },
        result: Some("what does next week look like?".into()),
      }],
      partial: false,
    };
    let typed = Message {
      id: typed_id,
      role: MessageRole::User,
      blocks: vec![text("what does next week look like?")],
      bot_id: None,
      tool_history: Vec::new(),
      ..intro.clone()
    };
    let mut request = told(HELLO, vec![recorded.connection()]);
    request.input = RunInput::Thread(vec![
      Heard {
        message: intro,
        author: None,
        quoted: None,
      },
      Heard {
        message: typed,
        author: Some("Ana".into()),
        quoted: None,
      },
    ]);
    let events = replayed(request).await;
    recorded.finish().await;
    assert!(matches!(end(&events), Some(RunEnd::Completed(_) | RunEnd::Asked(_))), "{events:?}");
  }
}
