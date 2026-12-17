use protocol::ThinkingLevel;
use rig_core::completion::{Effort, Reasoning};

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
