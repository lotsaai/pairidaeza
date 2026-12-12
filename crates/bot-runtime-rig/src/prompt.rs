//! The bot's system prompt, written from its definition, what started the run and whether the thread is a group.

use std::fmt::{self, Display, Formatter};

use bot_runtime::RunTrigger;
use protocol::BotDefinition;

use crate::{ask::ASK_USER, turn::RunRequest};

/// What the bot is told of a thread that people and other bots share.
const GROUP: &str =
  "This is a group chat with people and other bots; each message starts with who wrote it. Reply only to what is meant for you.";

/// What the bot is told of a thread with its person.
const DIRECT: &str = "Each person's message starts with their name.";

/// What the bot is told of a scheduled run of one of its routines, as the reference product tells it: nobody is waiting on a reply.
const ROUTINE: &str = "This is one scheduled run of your routine: do the work now, and do not schedule it again. If only the person can \
                       unblock you, ask for the specific action you need.";

/// Who the bot is and how it works, as its system prompt says. The profile is what teammates see; the instructions are private.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SystemPrompt<'a> {
  /// The bot's definition.
  definition: &'a BotDefinition,
  /// What started the run.
  trigger: RunTrigger,
  /// Whether people and other bots share the thread.
  group: bool,
}

impl<'a> From<&'a RunRequest> for SystemPrompt<'a> {
  fn from(request: &'a RunRequest) -> Self {
    Self {
      definition: &request.bot.definition,
      trigger: request.trigger,
      group: request.group,
    }
  }
}

impl Display for SystemPrompt<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    let definition = self.definition;
    let description = definition.description.trim();
    let instructions = definition.instructions.trim();
    if self.trigger == RunTrigger::Created {
      let description = if description.is_empty() { "(none)" } else { description };
      write!(f, "Name: {}\nDescription: {description}\n", definition.name)?;
      if instructions.is_empty() {
        f.write_str("Instructions: (none)")?;
      } else {
        write!(f, "Instructions:\n{instructions}")?;
      }
    } else {
      f.write_str(&definition.name)?;
      if !description.is_empty() {
        write!(f, "\n{description}")?;
      }
      if !instructions.is_empty() && instructions != description {
        write!(
          f,
          "\nTeammates see only the profile above. These instructions are private to you:\n{instructions}"
        )?;
      }
    }
    let room = if self.group { GROUP } else { DIRECT };
    write!(
      f,
      "\n\n{room} Use {ASK_USER} when you need a decision from the person before you can go on."
    )?;
    if self.trigger == RunTrigger::Routine {
      write!(f, "\n\n{ROUTINE}")?;
    }
    Ok(())
  }
}

#[cfg(test)]
mod tests {

  use super::*;

  fn definition(description: &str, instructions: &str) -> BotDefinition {
    BotDefinition {
      name: "Scout".into(),
      description: description.into(),
      instructions: instructions.into(),
      ..BotDefinition::default()
    }
  }

  fn prompt(definition: &BotDefinition, trigger: RunTrigger, group: bool) -> String {
    SystemPrompt {
      definition,
      trigger,
      group,
    }
    .to_string()
  }

  #[test]
  fn an_introduction_names_the_bot_its_description_and_its_instructions() {
    let written = prompt(&definition("", "Find flights."), RunTrigger::Created, false);
    assert!(written.starts_with("Name: Scout\nDescription: (none)\nInstructions:\nFind flights.\n\n"));
  }

  #[test]
  fn instructions_that_differ_from_the_profile_are_marked_private() {
    let written = prompt(&definition("Travel help", "Find flights."), RunTrigger::User, false);
    assert!(
      written
        .starts_with("Scout\nTravel help\nTeammates see only the profile above. These instructions are private to you:\nFind flights.\n\n")
    );
  }

  #[test]
  fn instructions_equal_to_the_description_are_not_repeated() {
    let written = prompt(&definition("Travel help", "Travel help"), RunTrigger::User, false);
    assert!(written.starts_with("Scout\nTravel help\n\n"));
  }

  #[test]
  fn a_group_thread_tells_the_bot_to_reply_only_to_what_is_meant_for_it() {
    let written = prompt(&definition("", ""), RunTrigger::User, true);
    assert!(written.contains(GROUP));
  }

  #[test]
  fn a_direct_thread_tells_the_bot_messages_start_with_the_persons_name() {
    let written = prompt(&definition("", ""), RunTrigger::User, false);
    assert!(written.contains(DIRECT));
  }

  #[test]
  fn the_prompt_ends_by_offering_ask_user_for_a_decision() {
    let written = prompt(&definition("", ""), RunTrigger::User, false);
    assert!(written.ends_with("Use ask_user when you need a decision from the person before you can go on."));
  }

  #[test]
  fn a_routine_run_is_told_to_do_the_work_now() {
    let written = prompt(&definition("", ""), RunTrigger::Routine, false);
    assert!(written.ends_with(ROUTINE));
  }
}
