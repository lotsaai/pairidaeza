//! The window's geometry: how much room the panel has, whether it sits beside the chat or over it, and the drag
//! that resizes it.

use super::{
  input::{KEY_STEP, Resize},
  length::{Offset, Width},
};

/// The least width the chat column keeps while the sidebar grows.
pub(super) const MIN_CHAT_WIDTH: Width = Width::new(320.0);
/// The narrowest the panel gets.
pub(super) const PANEL_MIN_WIDTH: Width = Width::new(320.0);
/// The panel's width until the user drags it.
pub(super) const PANEL_DEFAULT_WIDTH: Width = Width::new(384.0);
/// The room the sidebar leaves below which the panel sits over the chat instead of beside it.
const BESIDE_MIN: Width = Width::new(640.0);
/// The least of the chat that may show beside a panel that covers it.
const MIN_VISIBLE_CHAT: Width = Width::new(48.0);

/// The window and the sidebar's width in it: what decides the panel's room and place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Frame {
  window: Width,
  sidebar: Width,
}

impl Frame {
  /// A window `window` wide whose sidebar shows `sidebar` wide.
  pub(super) fn new(window: Width, sidebar: Width) -> Self {
    Self { window, sidebar }
  }

  /// What the sidebar leaves of the window.
  fn room(self) -> Width {
    self.window - self.sidebar
  }

  /// The widest the panel may be: all the room the sidebar leaves, floored at [`PANEL_MIN_WIDTH`] so the range stays valid.
  pub(super) fn panel_max(self) -> Width {
    self.room().clamped(PANEL_MIN_WIDTH, self.room())
  }

  /// `width` kept within the panel's minimum and [`Frame::panel_max`].
  pub(super) fn clamp_panel(self, width: Width) -> Width {
    width.clamped(PANEL_MIN_WIDTH, self.panel_max())
  }

  /// What `resize` leaves of a panel `shown` wide.
  pub(super) fn panel_after(self, resize: Resize, shown: Width) -> Width {
    let target = match resize {
      Resize::Grow => shown + KEY_STEP,
      Resize::Shrink => shown - KEY_STEP,
      Resize::Min => PANEL_MIN_WIDTH,
      Resize::Max => self.panel_max(),
    };
    self.clamp_panel(target)
  }

  /// Whether the room is too narrow for a panel beside the chat, so it sits over it.
  pub(super) fn is_panel_over(self) -> bool {
    self.room() < BESIDE_MIN
  }

  /// Whether a panel `width` wide covers the chat: it sits over it and leaves less than the visible minimum.
  pub(super) fn is_panel_covering(self, width: Width) -> bool {
    self.is_panel_over() && self.room() - width < MIN_VISIBLE_CHAT
  }
}

/// A panel edge gesture in progress.
#[derive(Debug, Clone, Copy)]
pub(super) struct PanelDrag {
  start: Width,
}

impl PanelDrag {
  /// A gesture that began on a panel `start` wide.
  pub(super) fn begin(start: Width) -> Self {
    Self { start }
  }

  /// How wide the panel is with the pointer `offset` from the press, in `frame`. The panel grows leftward, so a
  /// pointer moving left widens it.
  pub(super) fn follow(self, offset: Offset, frame: Frame) -> Width {
    frame.clamp_panel(self.start - offset)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const SIDEBAR: Width = Width::new(316.0);
  const SPARE: Width = Width::new(100.0);
  const ONE: Width = Width::new(1.0);
  const WIDE_WINDOW: Width = Width::new(3000.0);

  /// A frame whose room is `PANEL_MIN_WIDTH + SPARE`: the panel has `SPARE` to grow.
  fn roomy_frame() -> Frame {
    Frame::new(SIDEBAR + PANEL_MIN_WIDTH + SPARE, SIDEBAR)
  }

  #[test]
  fn panel_max_in_a_wide_window_is_the_room() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);

    // Act
    let max = frame.panel_max();

    // Assert
    assert_eq!(max, WIDE_WINDOW - SIDEBAR);
  }

  #[test]
  fn panel_max_in_a_narrow_window_is_the_panel_minimum() {
    // Arrange
    let frame = Frame::new(SIDEBAR, SIDEBAR);

    // Act
    let max = frame.panel_max();

    // Assert
    assert_eq!(max, PANEL_MIN_WIDTH);
  }

  #[test]
  fn panel_max_is_the_room_the_sidebar_leaves() {
    // Arrange
    let frame = roomy_frame();

    // Act
    let max = frame.panel_max();

    // Assert
    assert_eq!(max, PANEL_MIN_WIDTH + SPARE);
  }

  #[test]
  fn panel_sits_over_the_chat_when_the_room_is_below_the_beside_minimum() {
    // Arrange
    let frame = Frame::new(SIDEBAR + BESIDE_MIN - ONE, SIDEBAR);

    // Act
    let over = frame.is_panel_over();

    // Assert
    assert!(over);
  }

  #[test]
  fn panel_sits_beside_the_chat_when_the_room_is_the_beside_minimum() {
    // Arrange
    let frame = Frame::new(SIDEBAR + BESIDE_MIN, SIDEBAR);

    // Act
    let over = frame.is_panel_over();

    // Assert
    assert!(!over);
  }

  #[test]
  fn panel_covers_the_chat_when_it_sits_over_it_and_hides_all_but_a_sliver() {
    // Arrange
    let frame = Frame::new(SIDEBAR + BESIDE_MIN - ONE, SIDEBAR);
    let width = frame.room() - MIN_VISIBLE_CHAT + ONE;

    // Act
    let covers = frame.is_panel_covering(width);

    // Assert
    assert!(covers);
  }

  #[test]
  fn panel_does_not_cover_the_chat_when_the_visible_minimum_remains() {
    // Arrange
    let frame = Frame::new(SIDEBAR + BESIDE_MIN - ONE, SIDEBAR);
    let width = frame.room() - MIN_VISIBLE_CHAT;

    // Act
    let covers = frame.is_panel_covering(width);

    // Assert
    assert!(!covers);
  }

  #[test]
  fn panel_beside_the_chat_never_covers_it() {
    // Arrange
    let frame = Frame::new(SIDEBAR + BESIDE_MIN, SIDEBAR);
    let width = frame.room();

    // Act
    let covers = frame.is_panel_covering(width);

    // Assert
    assert!(!covers);
  }

  #[test]
  fn clamp_panel_raises_a_width_below_the_minimum() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);
    let width = PANEL_MIN_WIDTH - SPARE;

    // Act
    let clamped = frame.clamp_panel(width);

    // Assert
    assert_eq!(clamped, PANEL_MIN_WIDTH);
  }

  #[test]
  fn clamp_panel_lowers_a_width_above_the_room() {
    // Arrange
    let frame = roomy_frame();

    // Act
    let clamped = frame.clamp_panel(WIDE_WINDOW);

    // Assert
    assert_eq!(clamped, PANEL_MIN_WIDTH + SPARE);
  }

  #[test]
  fn growing_the_panel_adds_one_step() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);

    // Act
    let grown = frame.panel_after(Resize::Grow, PANEL_DEFAULT_WIDTH);

    // Assert
    assert_eq!(grown, PANEL_DEFAULT_WIDTH + KEY_STEP);
  }

  #[test]
  fn growing_the_panel_stops_at_the_max() {
    // Arrange
    let frame = roomy_frame();

    // Act
    let grown = frame.panel_after(Resize::Grow, frame.panel_max());

    // Assert
    assert_eq!(grown, frame.panel_max());
  }

  #[test]
  fn shrinking_the_panel_removes_one_step() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);

    // Act
    let shrunk = frame.panel_after(Resize::Shrink, PANEL_DEFAULT_WIDTH);

    // Assert
    assert_eq!(shrunk, PANEL_DEFAULT_WIDTH - KEY_STEP);
  }

  #[test]
  fn shrinking_the_panel_stops_at_the_minimum() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);

    // Act
    let shrunk = frame.panel_after(Resize::Shrink, PANEL_MIN_WIDTH);

    // Assert
    assert_eq!(shrunk, PANEL_MIN_WIDTH);
  }

  #[test]
  fn home_narrows_the_panel_to_its_minimum() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);

    // Act
    let narrowed = frame.panel_after(Resize::Min, PANEL_DEFAULT_WIDTH);

    // Assert
    assert_eq!(narrowed, PANEL_MIN_WIDTH);
  }

  #[test]
  fn end_widens_the_panel_to_the_max() {
    // Arrange
    let frame = roomy_frame();

    // Act
    let widened = frame.panel_after(Resize::Max, PANEL_MIN_WIDTH);

    // Assert
    assert_eq!(widened, frame.panel_max());
  }

  #[test]
  fn end_fills_the_room_in_a_wide_window() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);

    // Act
    let widened = frame.panel_after(Resize::Max, PANEL_DEFAULT_WIDTH);

    // Assert
    assert_eq!(widened, WIDE_WINDOW - SIDEBAR);
  }

  #[test]
  fn dragging_the_panel_left_widens_it() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);
    let drag = PanelDrag::begin(PANEL_DEFAULT_WIDTH);

    // Act
    let width = drag.follow(Offset::new(-SPARE.points()), frame);

    // Assert
    assert_eq!(width, PANEL_DEFAULT_WIDTH + SPARE);
  }

  #[test]
  fn dragging_the_panel_right_narrows_it() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);
    let drag = PanelDrag::begin(PANEL_DEFAULT_WIDTH);

    // Act
    let width = drag.follow(Offset::new(ONE.points()), frame);

    // Assert
    assert_eq!(width, PANEL_DEFAULT_WIDTH - ONE);
  }

  #[test]
  fn dragging_the_panel_right_stops_at_the_minimum() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);
    let drag = PanelDrag::begin(PANEL_DEFAULT_WIDTH);

    // Act
    let width = drag.follow(Offset::new(WIDE_WINDOW.points()), frame);

    // Assert
    assert_eq!(width, PANEL_MIN_WIDTH);
  }

  #[test]
  fn dragging_the_panel_left_stops_at_the_room() {
    // Arrange
    let frame = roomy_frame();
    let drag = PanelDrag::begin(PANEL_DEFAULT_WIDTH);

    // Act
    let width = drag.follow(Offset::new(-WIDE_WINDOW.points()), frame);

    // Assert
    assert_eq!(width, frame.panel_max());
  }

  #[test]
  fn dragging_the_panel_far_left_reaches_the_room_in_a_wide_window() {
    // Arrange
    let frame = Frame::new(WIDE_WINDOW, SIDEBAR);
    let drag = PanelDrag::begin(PANEL_DEFAULT_WIDTH);

    // Act
    let width = drag.follow(Offset::new(-WIDE_WINDOW.points()), frame);

    // Assert
    assert_eq!(width, WIDE_WINDOW - SIDEBAR);
  }
}
