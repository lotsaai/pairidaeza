//! What a resize edge is asked to do, parsed once from NSH's raw key and accessibility-action names.

use nsh_core::{AccessibilityActionDef, prelude::*};

use super::length::Width;

/// How far one key press moves an edge.
pub(super) const KEY_STEP: Width = Width::new(32.0);
/// The accessibility action that makes the edge's neighbour bigger.
const INCREMENT: &str = "increment";
/// The accessibility action that makes the edge's neighbour smaller.
const DECREMENT: &str = "decrement";

/// A change of width an edge asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Resize {
  /// One step wider.
  Grow,
  /// One step narrower.
  Shrink,
  /// As narrow as it goes.
  Min,
  /// As wide as it goes.
  Max,
}

impl Resize {
  /// The change an arrow, Home or End `key` asks: `right_arrow` and `left_arrow` are what the edge's own two
  /// arrows do, as they grow it in opposite directions on the two edges. `None` for any other key.
  fn from_key(key: &str, right_arrow: Self, left_arrow: Self) -> Option<Self> {
    match key {
      "ArrowRight" => Some(right_arrow),
      "ArrowLeft" => Some(left_arrow),
      "Home" => Some(Self::Min),
      "End" => Some(Self::Max),
      _ => None,
    }
  }

  /// The change an accessibility action named `name` asks, `None` for a name the edge did not declare.
  fn from_action(name: &str) -> Option<Self> {
    match name {
      INCREMENT => Some(Self::Grow),
      DECREMENT => Some(Self::Shrink),
      _ => None,
    }
  }
}

/// What a key or an accessibility action asks of the sidebar's edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
  /// Change the width.
  Resize(Resize),
  /// Fold or unfold the sidebar.
  Toggle,
}

/// How an edge reads its keys and accessibility actions into the commands it understands. The command type is the
/// edge's own, so an edge cannot be handed a command it has no meaning for.
#[derive(Debug, Clone, Copy)]
pub(super) struct Keymap<C> {
  from_key: fn(&KeyEvent) -> Option<C>,
  from_action: fn(&str) -> Option<C>,
}

impl<C> Keymap<C> {
  /// The command a key press asks of the edge, from the key's name or, failing that, its physical code.
  /// `None` for any other key.
  pub(super) fn command_for_key(self, event: &KeyEvent) -> Option<C> {
    (self.from_key)(event)
  }

  /// The command an accessibility action named `name` asks, `None` for a name the edge did not declare.
  pub(super) fn command_for_action(self, name: &str) -> Option<C> {
    (self.from_action)(name)
  }
}

/// The edge on the sidebar's right: it grows rightward and folds the sidebar to the rail.
pub(super) const SIDEBAR_KEYS: Keymap<Command> = Keymap {
  from_key: sidebar_command_for_key,
  from_action: sidebar_command_for_action,
};

/// The edge on the panel's left: it grows leftward and has nothing to fold, so it asks only for a change of width.
pub(super) const PANEL_KEYS: Keymap<Resize> = Keymap {
  from_key: panel_command_for_key,
  from_action: Resize::from_action,
};

fn sidebar_command_for_key(event: &KeyEvent) -> Option<Command> {
  let key: &str = &event.key;
  let code: &str = &event.code;
  match Resize::from_key(key, Resize::Grow, Resize::Shrink) {
    Some(resize) => Some(Command::Resize(resize)),
    None if matches!(key, "Enter" | " ") || code == "Space" => Some(Command::Toggle),
    None => None,
  }
}

fn sidebar_command_for_action(name: &str) -> Option<Command> {
  Resize::from_action(name).map(Command::Resize)
}

fn panel_command_for_key(event: &KeyEvent) -> Option<Resize> {
  let key: &str = &event.key;
  Resize::from_key(key, Resize::Shrink, Resize::Grow)
}

/// The accessibility actions an edge declares: the ones [`Keymap::command_for_action`] understands.
pub(super) fn accessibility_actions() -> Vec<AccessibilityActionDef> {
  [INCREMENT, DECREMENT]
    .map(|name| AccessibilityActionDef {
      name: name.into(),
      label: None,
    })
    .into()
}

/// Whether `event` is an Escape the focused view did not already consume.
pub(super) fn is_escape(event: &KeyEvent) -> bool {
  let key: &str = &event.key;
  key == "Escape" && !event.default_prevented
}

#[cfg(test)]
mod tests {
  use super::*;

  const ARROW_LEFT: &str = "ArrowLeft";
  const ARROW_RIGHT: &str = "ArrowRight";
  const HOME: &str = "Home";
  const END: &str = "End";
  const ENTER: &str = "Enter";
  const SPACE_KEY: &str = " ";
  const SPACE_CODE: &str = "Space";
  const ESCAPE: &str = "Escape";
  const LETTER: &str = "a";
  const UNIDENTIFIED: &str = "Unidentified";

  fn key_event(key: &'static str, code: &'static str) -> KeyEvent {
    let mut event = KeyEvent::default();
    event.key = key.into();
    event.code = code.into();
    event
  }

  #[test]
  fn right_arrow_grows_the_sidebar() {
    // Arrange
    let event = key_event(ARROW_RIGHT, "");

    // Act
    let command = SIDEBAR_KEYS.command_for_key(&event);

    // Assert
    assert_eq!(command, Some(Command::Resize(Resize::Grow)));
  }

  #[test]
  fn left_arrow_shrinks_the_sidebar() {
    // Arrange
    let event = key_event(ARROW_LEFT, "");

    // Act
    let command = SIDEBAR_KEYS.command_for_key(&event);

    // Assert
    assert_eq!(command, Some(Command::Resize(Resize::Shrink)));
  }

  #[test]
  fn left_arrow_grows_the_panel() {
    // Arrange
    let event = key_event(ARROW_LEFT, "");

    // Act
    let resize = PANEL_KEYS.command_for_key(&event);

    // Assert
    assert_eq!(resize, Some(Resize::Grow));
  }

  #[test]
  fn right_arrow_shrinks_the_panel() {
    // Arrange
    let event = key_event(ARROW_RIGHT, "");

    // Act
    let resize = PANEL_KEYS.command_for_key(&event);

    // Assert
    assert_eq!(resize, Some(Resize::Shrink));
  }

  #[test]
  fn home_goes_to_the_minimum_on_both_edges() {
    // Arrange
    let event = key_event(HOME, "");

    // Act
    let (sidebar, panel) = (SIDEBAR_KEYS.command_for_key(&event), PANEL_KEYS.command_for_key(&event));

    // Assert
    assert_eq!((sidebar, panel), (Some(Command::Resize(Resize::Min)), Some(Resize::Min)));
  }

  #[test]
  fn end_goes_to_the_maximum_on_both_edges() {
    // Arrange
    let event = key_event(END, "");

    // Act
    let (sidebar, panel) = (SIDEBAR_KEYS.command_for_key(&event), PANEL_KEYS.command_for_key(&event));

    // Assert
    assert_eq!((sidebar, panel), (Some(Command::Resize(Resize::Max)), Some(Resize::Max)));
  }

  #[test]
  fn enter_toggles_the_sidebar() {
    // Arrange
    let event = key_event(ENTER, "");

    // Act
    let command = SIDEBAR_KEYS.command_for_key(&event);

    // Assert
    assert_eq!(command, Some(Command::Toggle));
  }

  #[test]
  fn space_key_toggles_the_sidebar() {
    // Arrange
    let event = key_event(SPACE_KEY, "");

    // Act
    let command = SIDEBAR_KEYS.command_for_key(&event);

    // Assert
    assert_eq!(command, Some(Command::Toggle));
  }

  #[test]
  fn space_code_toggles_the_sidebar_when_the_key_is_unidentified() {
    // Arrange
    let event = key_event(UNIDENTIFIED, SPACE_CODE);

    // Act
    let command = SIDEBAR_KEYS.command_for_key(&event);

    // Assert
    assert_eq!(command, Some(Command::Toggle));
  }

  #[test]
  fn enter_asks_nothing_of_the_panel() {
    // Arrange
    let event = key_event(ENTER, "");

    // Act
    let resize = PANEL_KEYS.command_for_key(&event);

    // Assert
    assert_eq!(resize, None);
  }

  #[test]
  fn space_code_asks_nothing_of_the_panel() {
    // Arrange
    let event = key_event(UNIDENTIFIED, SPACE_CODE);

    // Act
    let resize = PANEL_KEYS.command_for_key(&event);

    // Assert
    assert_eq!(resize, None);
  }

  #[test]
  fn an_unrelated_key_asks_nothing() {
    // Arrange
    let event = key_event(LETTER, "");

    // Act
    let (sidebar, panel) = (SIDEBAR_KEYS.command_for_key(&event), PANEL_KEYS.command_for_key(&event));

    // Assert
    assert_eq!((sidebar, panel), (None, None));
  }

  #[test]
  fn increment_action_grows_both_edges() {
    // Arrange
    let name = INCREMENT;

    // Act
    let (sidebar, panel) = (SIDEBAR_KEYS.command_for_action(name), PANEL_KEYS.command_for_action(name));

    // Assert
    assert_eq!((sidebar, panel), (Some(Command::Resize(Resize::Grow)), Some(Resize::Grow)));
  }

  #[test]
  fn decrement_action_shrinks_both_edges() {
    // Arrange
    let name = DECREMENT;

    // Act
    let (sidebar, panel) = (SIDEBAR_KEYS.command_for_action(name), PANEL_KEYS.command_for_action(name));

    // Assert
    assert_eq!((sidebar, panel), (Some(Command::Resize(Resize::Shrink)), Some(Resize::Shrink)));
  }

  #[test]
  fn an_undeclared_action_asks_nothing() {
    // Arrange
    let name = ESCAPE;

    // Act
    let (sidebar, panel) = (SIDEBAR_KEYS.command_for_action(name), PANEL_KEYS.command_for_action(name));

    // Assert
    assert_eq!((sidebar, panel), (None, None));
  }

  #[test]
  fn escape_is_recognised() {
    // Arrange
    let event = key_event(ESCAPE, "");

    // Act
    let escape = is_escape(&event);

    // Assert
    assert!(escape);
  }

  #[test]
  fn escape_the_focused_view_consumed_is_not_recognised() {
    // Arrange
    let mut event = key_event(ESCAPE, "");
    event.default_prevented = true;

    // Act
    let escape = is_escape(&event);

    // Assert
    assert!(!escape);
  }

  #[test]
  fn declared_actions_are_the_ones_parsed() {
    // Arrange
    let declared = accessibility_actions();

    // Act
    let parsed = declared
      .iter()
      .map(|action| SIDEBAR_KEYS.command_for_action(&action.name))
      .collect::<Vec<_>>();

    // Assert
    assert_eq!(parsed, [Some(Command::Resize(Resize::Grow)), Some(Command::Resize(Resize::Shrink))]);
  }
}
