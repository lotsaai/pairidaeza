use std::collections::HashSet;

use bot_runtime::BotId;
use protocol::{MessageBlock, MessageRole};
use rig_core::message::{AssistantContent, CallId, Message as RigMessage, ProviderCallId, ToolName};

use crate::{
  Error, Result,
  turn::{Heard, RunInput, RunRequest},
};

const PARTIAL_NOTE: &str = "(This reply was cut off before it was finished.)";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Transcript {
  pub(crate) history: Vec<RigMessage>,
  pub(crate) prompt: RigMessage,
}

impl TryFrom<&RunRequest> for Transcript {
  type Error = Error;

  fn try_from(request: &RunRequest) -> Result<Self> {
    let mut messages = match &request.input {
      RunInput::Prompt(prompt) => vec![RigMessage::user(prompt.clone())],
      RunInput::Thread(heard) => Self::read(&request.bot.id, heard)?,
    };
    let prompt = messages.pop().ok_or(Error::EmptyConversation)?;
    Ok(Self { history: messages, prompt })
  }
}

impl Transcript {
  fn read(bot: &BotId, heard: &[Heard]) -> Result<Vec<RigMessage>> {
    let answers: HashSet<&str> = heard
      .iter()
      .flat_map(|heard| &heard.message.blocks)
      .filter_map(|block| match block {
        MessageBlock::Ask(ask) => ask.answer_message_id.as_deref(),
        _ => None,
      })
      .collect();
    let mut messages = Vec::with_capacity(heard.len());
    let mut heard = heard.iter().peekable();
    while let Some(said) = heard.next_if(|said| !Self::ends_opening(bot, &answers, said)) {
      Self::opening_turn(&mut messages, said);
    }
    for said in heard {
      Self::turn(&mut messages, bot, &answers, said)?;
    }
    Ok(messages)
  }

  fn ends_opening(bot: &BotId, answers: &HashSet<&str>, said: &Heard) -> bool {
    match said.message.role {
      MessageRole::Bot => said.message.bot_id.as_ref() != Some(bot),
      MessageRole::User => !answers.contains(said.message.id.to_string().as_str()),
      MessageRole::System => false,
    }
  }

  fn spoken(said: &Heard) -> String {
    let text = said
      .message
      .blocks
      .iter()
      .filter_map(MessageBlock::spoken)
      .collect::<Vec<_>>()
      .join("\n\n");
    match said.quoted.as_deref().filter(|quoted| !quoted.is_empty()) {
      Some(quoted) => format!("(replying to \"{quoted}\") {text}"),
      None => text,
    }
  }

  fn own_words(said: &Heard) -> String {
    let text = Self::spoken(said);
    if said.message.partial {
      format!("{text}\n{PARTIAL_NOTE}")
    } else {
      text
    }
  }

  fn opening_turn(messages: &mut Vec<RigMessage>, said: &Heard) {
    if said.message.role != MessageRole::Bot {
      return;
    }
    let text = Self::own_words(said);
    if !text.is_empty() {
      messages.push(RigMessage::from(vec![AssistantContent::text(text)]));
    }
    let results = said.message.tool_history.iter().filter_map(|exchange| exchange.result.as_ref());
    messages.extend(results.map(|result| RigMessage::user(format!("The person answered: {result}"))));
  }

  fn turn(messages: &mut Vec<RigMessage>, bot: &BotId, answers: &HashSet<&str>, said: &Heard) -> Result<()> {
    let message = &said.message;
    match message.role {
      MessageRole::Bot if message.bot_id.as_ref() == Some(bot) => {
        let text = Self::own_words(said);
        let mut content = Vec::with_capacity(message.tool_history.len().saturating_add(1));
        if !text.is_empty() {
          content.push(AssistantContent::text(text));
        }
        let mut results = Vec::new();
        for exchange in &message.tool_history {
          let name = ToolName::new(exchange.call.name.clone())?;
          if let (Some(result), Some(id)) = (&exchange.result, ProviderCallId::new(exchange.call.id.clone())) {
            results.push(RigMessage::tool_result(
              CallId::from(id),
              name.clone(),
              format!("The person answered: {result}"),
            ));
          }
          content.push(AssistantContent::tool_call(
            exchange.call.id.clone(),
            name,
            exchange.call.arguments.clone(),
          ));
        }
        if !content.is_empty() {
          messages.push(RigMessage::from(content));
        }
        messages.extend(results);
      }
      MessageRole::Bot => {
        let author = said.author.as_deref().unwrap_or("Another bot");
        messages.push(RigMessage::user(format!("{author}: {}", Self::spoken(said))));
      }
      MessageRole::User if answers.contains(message.id.to_string().as_str()) => {}
      MessageRole::User => {
        let author = said.author.as_deref().unwrap_or("Someone");
        messages.push(RigMessage::user(format!("{author}: {}", Self::spoken(said))));
      }
      MessageRole::System => {}
    }
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use bot_runtime::{Bot, Message, MessageId, ToolCall, ToolExchange};
  use jiff::Timestamp;
  use protocol::{AskBlock, AskStatus, BotDefinition, RunTrigger, TextBlock};
  use serde_json::json;

  use super::*;

  const BOT: &str = "0190b6c4-0d7a-7c3e-9b1a-2f4e5d6c7c01";
  const OTHER_BOT: &str = "0190b6c4-0d7a-7c3e-9b1a-2f4e5d6c7c02";
  const THREAD: &str = "0190b6c4-0d7a-7c3e-9b1a-2f4e5d6c7d01";

  fn message(id: u8, role: MessageRole, text: &str, bot: Option<&str>) -> Message {
    Message {
      id: MessageId::parse(&format!("0190b6c4-0d7a-7c3e-9b1a-2f4e5d6c7b{id:02x}")).expect("a UUIDv7"),
      thread_id: THREAD.parse().expect("a thread id"),
      role,
      blocks: vec![MessageBlock::Text(TextBlock { text: text.into() })],
      bot_id: bot.map(|bot| bot.parse().expect("a bot id")),
      author: None,
      reply_to: None,
      created_at: Timestamp::UNIX_EPOCH,
      tool_history: Vec::new(),
      partial: false,
    }
  }

  fn heard(message: Message, author: Option<&str>) -> Heard {
    Heard {
      message,
      author: author.map(str::to_owned),
      quoted: None,
    }
  }

  fn request(input: RunInput) -> RunRequest {
    RunRequest {
      bot: Bot {
        id: BOT.parse().expect("a bot id"),
        parent_bot_id: None,
        definition: BotDefinition::default(),
      },
      trigger: RunTrigger::User,
      group: false,
      input,
      models: Vec::new(),
      may_stay_silent: false,
    }
  }

  fn read(thread: Vec<Heard>) -> Transcript {
    Transcript::try_from(&request(RunInput::Thread(thread))).expect("a transcript")
  }

  fn ask(id: &str, answer: Option<&str>) -> ToolExchange {
    ToolExchange {
      call: ToolCall {
        id: id.into(),
        name: "ask_user".into(),
        arguments: json!({"question": "Which day?", "options": ["Monday", "Friday"]}),
      },
      result: answer.map(str::to_owned),
    }
  }

  fn asked(answer_message: Option<&MessageId>) -> Message {
    let mut asked = message(1, MessageRole::Bot, "Let me check.", Some(BOT));
    asked.blocks.push(MessageBlock::Ask(AskBlock {
      text: "Which day?".into(),
      status: Some(AskStatus::Answered),
      answer: Some("Friday".into()),
      answer_message_id: answer_message.map(MessageId::to_string),
      actions: Vec::new(),
      detail: None,
      instruction_update: None,
    }));
    asked.tool_history = vec![ask("call-1", Some("Friday"))];
    asked
  }

  fn own_turn(text: &str, calls: &[ToolExchange]) -> RigMessage {
    let mut content = vec![AssistantContent::text(text)];
    content.extend(calls.iter().map(|exchange| {
      AssistantContent::tool_call(
        exchange.call.id.clone(),
        ToolName::new(exchange.call.name.clone()).expect("a tool name"),
        exchange.call.arguments.clone(),
      )
    }));
    RigMessage::from(content)
  }

  fn answer(id: &str, text: &str) -> RigMessage {
    RigMessage::tool_result(
      CallId::from(ProviderCallId::new(id).expect("a call id")),
      ToolName::new("ask_user").expect("a tool name"),
      text,
    )
  }

  fn spoken_first() -> Heard {
    heard(message(0, MessageRole::User, "Hello", None), Some("Ana"))
  }

  #[test]
  fn the_bots_own_reply_is_its_turn_with_the_tool_calls_it_made() {
    let mut own = message(1, MessageRole::Bot, "Let me check.", Some(BOT));
    own.tool_history = vec![ask("call-1", None)];
    let transcript = read(vec![
      spoken_first(),
      heard(own, None),
      heard(message(2, MessageRole::User, "Hi", None), Some("Ana")),
    ]);
    assert_eq!(
      transcript.history,
      vec![RigMessage::user("Ana: Hello"), own_turn("Let me check.", &[ask("call-1", None)])]
    );
  }

  #[test]
  fn an_answered_question_follows_its_call_as_the_persons_answer() {
    let transcript = read(vec![spoken_first(), heard(asked(None), None)]);
    assert_eq!(transcript.prompt, answer("call-1", "The person answered: Friday"));
  }

  #[test]
  fn a_typed_answer_reaches_the_model_only_as_its_questions_result() {
    let typed = message(2, MessageRole::User, "Friday", None);
    let transcript = read(vec![spoken_first(), heard(asked(Some(&typed.id)), None), heard(typed, Some("Ana"))]);
    assert_eq!(
      (transcript.history, transcript.prompt),
      (
        vec![
          RigMessage::user("Ana: Hello"),
          own_turn("Let me check.\n\nWhich day?", &[ask("call-1", Some("Friday"))])
        ],
        answer("call-1", "The person answered: Friday")
      )
    );
  }

  #[test]
  fn an_answered_opening_question_is_the_bots_words_then_the_persons_turn() {
    let typed = message(2, MessageRole::User, "Friday", None);
    let transcript = read(vec![heard(asked(Some(&typed.id)), None), heard(typed, Some("Ana"))]);
    assert_eq!(
      (transcript.history, transcript.prompt),
      (
        vec![RigMessage::from(vec![AssistantContent::text("Let me check.\n\nWhich day?")])],
        RigMessage::user("The person answered: Friday")
      )
    );
  }

  #[test]
  fn another_bots_words_come_under_its_name() {
    let transcript = read(vec![heard(message(1, MessageRole::Bot, "Done.", Some(OTHER_BOT)), Some("Scout"))]);
    assert_eq!(transcript.prompt, RigMessage::user("Scout: Done."));
  }

  #[test]
  fn a_bot_with_no_known_name_is_another_bot() {
    let transcript = read(vec![heard(message(1, MessageRole::Bot, "Done.", Some(OTHER_BOT)), None)]);
    assert_eq!(transcript.prompt, RigMessage::user("Another bot: Done."));
  }

  #[test]
  fn a_persons_words_come_under_their_name() {
    let transcript = read(vec![heard(message(1, MessageRole::User, "Hi", None), Some("Ana"))]);
    assert_eq!(transcript.prompt, RigMessage::user("Ana: Hi"));
  }

  #[test]
  fn a_person_with_no_known_name_is_someone() {
    let transcript = read(vec![heard(message(1, MessageRole::User, "Hi", None), None)]);
    assert_eq!(transcript.prompt, RigMessage::user("Someone: Hi"));
  }

  #[test]
  fn a_reply_carries_the_words_it_answers() {
    let mut reply = heard(message(1, MessageRole::User, "Yes", None), Some("Ana"));
    reply.quoted = Some("Shall I book it?".into());
    let transcript = read(vec![reply]);
    assert_eq!(transcript.prompt, RigMessage::user("Ana: (replying to \"Shall I book it?\") Yes"));
  }

  #[test]
  fn a_reply_of_its_own_that_was_cut_off_says_so() {
    let mut cut = message(1, MessageRole::Bot, "The flights are", Some(BOT));
    cut.partial = true;
    let transcript = read(vec![heard(cut, None)]);
    assert_eq!(transcript.prompt, own_turn(&format!("The flights are\n{PARTIAL_NOTE}"), &[]));
  }

  #[test]
  fn system_messages_are_left_out() {
    let transcript = read(vec![
      heard(message(1, MessageRole::User, "Hi", None), Some("Ana")),
      heard(message(2, MessageRole::System, "Stopped.", None), None),
    ]);
    assert_eq!((transcript.history.len(), transcript.prompt), (0, RigMessage::user("Ana: Hi")));
  }

  #[test]
  fn the_newest_message_is_the_prompt_and_the_rest_its_history() {
    let transcript = read(vec![
      heard(message(1, MessageRole::User, "Hi", None), Some("Ana")),
      heard(message(2, MessageRole::User, "Book it", None), Some("Ana")),
    ]);
    assert_eq!(
      (transcript.history, transcript.prompt),
      (vec![RigMessage::user("Ana: Hi")], RigMessage::user("Ana: Book it"))
    );
  }

  #[test]
  fn a_runs_own_prompt_is_the_whole_transcript() {
    let transcript = Transcript::try_from(&request(RunInput::Prompt("Introduce yourself.".into()))).expect("a transcript");
    assert_eq!(
      (transcript.history, transcript.prompt),
      (Vec::new(), RigMessage::user("Introduce yourself."))
    );
  }

  #[test]
  fn an_empty_thread_has_nothing_to_answer() {
    let transcript = Transcript::try_from(&request(RunInput::Thread(Vec::new())));
    assert!(matches!(transcript, Err(Error::EmptyConversation)));
  }
}
