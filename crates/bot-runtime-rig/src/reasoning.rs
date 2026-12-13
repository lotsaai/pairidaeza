//! A bot's thinking level, as Rig's reasoning setting, and Rig's effort levels as thinking levels.

use protocol::ThinkingLevel;
use rig_core::completion::{Effort, Reasoning};

/// How hard a bot thinks, as its connection sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Thinking(pub(crate) ThinkingLevel);

impl From<Thinking> for Reasoning {
  fn from(Thinking(level): Thinking) -> Self {
    match level {
      ThinkingLevel::Off => Self::Off,
      ThinkingLevel::Minimal => Effort::Minimal.into(),
      ThinkingLevel::Low => Effort::Low.into(),
      ThinkingLevel::Medium => Effort::Medium.into(),
      ThinkingLevel::High => Effort::High.into(),
      ThinkingLevel::Xhigh => Effort::XHigh.into(),
      ThinkingLevel::Max => Effort::Max.into(),
    }
  }
}

impl Thinking {
  /// The thinking level of Rig's `effort`, or `None` for an effort a later Rig adds that no thinking level names yet.
  pub(crate) fn of(effort: Effort) -> Option<Self> {
    let level = match effort {
      Effort::Minimal => ThinkingLevel::Minimal,
      Effort::Low => ThinkingLevel::Low,
      Effort::Medium => ThinkingLevel::Medium,
      Effort::High => ThinkingLevel::High,
      Effort::XHigh => ThinkingLevel::Xhigh,
      Effort::Max => ThinkingLevel::Max,
      _ => return None,
    };
    Some(Self(level))
  }
}
