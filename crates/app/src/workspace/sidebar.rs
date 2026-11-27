//! The sidebar's widths: the rail it folds to, the range it grows in, and the drag that moves it between them.

use super::{
  frame::MIN_CHAT_WIDTH,
  input::{KEY_STEP, Resize},
  length::{Offset, Width},
};

/// The width of the rail the sidebar folds to.
pub(super) const RAIL_WIDTH: Width = Width::new(72.0);
/// The sidebar's width until the user drags it.
pub(super) const SIDEBAR_DEFAULT_WIDTH: Width = Width::new(316.0);
/// The narrowest the sidebar gets before it folds to the rail.
pub(super) const SIDEBAR_MIN_WIDTH: Width = Width::new(240.0);
/// The widest the sidebar gets, however wide the window is.
pub(super) const SIDEBAR_MAX_WIDTH: Width = Width::new(480.0);
/// The width below which a drag, a step or a release shows the rail.
const SNAP_WIDTH: Width = Width::new(160.0);
/// The distance either side of [`SNAP_WIDTH`] a drag must cross to swap between the rail and the sidebar, so it does not flicker.
const SNAP_BAND: Width = Width::new(16.0);
/// How far the pointer may move and still count as a press.
const PRESS_SLOP: Offset = Offset::new(4.0);

/// The widest the sidebar may be in a window `window` wide: the chat keeps [`MIN_CHAT_WIDTH`].
pub(super) fn sidebar_max(window: Width) -> Width {
  (window - MIN_CHAT_WIDTH).clamped(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
}

/// `width` kept within the sidebar's minimum and `max`.
pub(super) fn clamp_sidebar(width: Width, max: Width) -> Width {
  width.clamped(SIDEBAR_MIN_WIDTH, max)
}

/// What the sidebar shows: the rail, or a width of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Shown {
  /// Folded to the rail.
  Rail,
  /// Open, this wide.
  Open(Width),
}

impl Shown {
  /// The sidebar as folded or open at `width`.
  pub(super) fn new(is_collapsed: bool, width: Width) -> Self {
    if is_collapsed { Self::Rail } else { Self::Open(width) }
  }

  /// How wide it shows.
  pub(super) fn width(self) -> Width {
    match self {
      Self::Rail => RAIL_WIDTH,
      Self::Open(width) => width,
    }
  }

  /// Whether it shows the rail.
  pub(super) fn is_rail(self) -> bool {
    matches!(self, Self::Rail)
  }

  /// What `resize` leaves of the sidebar as it shows now, in a window that lets it grow to `max`.
  pub(super) fn after(self, resize: Resize, max: Width) -> Self {
    match resize {
      Resize::Grow => {
        let next = self.width() + KEY_STEP;
        Self::Open(if next < SNAP_WIDTH { SIDEBAR_MIN_WIDTH } else { next })
      }
      Resize::Shrink => {
        let next = self.width() - KEY_STEP;
        if next < SIDEBAR_MIN_WIDTH { Self::Rail } else { Self::Open(next) }
      }
      Resize::Min => Self::Rail,
      Resize::Max => Self::Open(max),
    }
  }
}

/// A sidebar edge gesture in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SidebarDrag {
  start: Shown,
  shown: Shown,
  moved: bool,
}

impl SidebarDrag {
  /// A gesture that began on a sidebar showing `start`.
  pub(super) fn begin(start: Shown) -> Self {
    Self {
      start,
      shown: start,
      moved: false,
    }
  }

  /// How wide the sidebar shows now.
  pub(super) fn width(self) -> Width {
    self.shown.width()
  }

  /// Whether the sidebar showed the rail when the gesture began.
  pub(super) fn is_rail_at_start(self) -> bool {
    self.start.is_rail()
  }

  /// Whether the sidebar shows the rail now.
  pub(super) fn is_showing_rail(self) -> bool {
    self.shown.is_rail()
  }

  /// What the sidebar shows with the pointer `offset` from the press, in a window that lets it grow to `max`.
  /// The rail swaps in below the snap point, with a band so it does not flicker.
  pub(super) fn preview(self, offset: Offset, max: Width) -> Shown {
    let raw = self.start.width() + offset;
    let threshold = if self.shown.is_rail() {
      SNAP_WIDTH + SNAP_BAND
    } else {
      SNAP_WIDTH - SNAP_BAND
    };
    if raw < threshold {
      Shown::Rail
    } else {
      Shown::Open(clamp_sidebar(raw, max))
    }
  }

  /// Follows the pointer to `offset` from the press and returns what the sidebar shows there.
  pub(super) fn follow(&mut self, offset: Offset, max: Width) -> Shown {
    if offset.abs() >= PRESS_SLOP {
      self.moved = true;
    }
    self.shown = self.preview(offset, max);
    self.shown
  }

  /// Whether a release at `offset` ends a press: the pointer never left the slop.
  pub(super) fn is_press(self, offset: Offset) -> bool {
    !self.moved && offset.abs() < PRESS_SLOP
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const WINDOW: Width = Width::new(700.0);
  const WIDE: Width = Width::new(SIDEBAR_MAX_WIDTH.points() * 3.0);
  const BEYOND: Width = Width::new(100.0);
  const ONE: Width = Width::new(1.0);
  const AT_THE_PRESS: Offset = Offset::new(0.0);

  fn open_drag() -> SidebarDrag {
    SidebarDrag::begin(Shown::Open(SIDEBAR_DEFAULT_WIDTH))
  }

  fn rail_drag() -> SidebarDrag {
    SidebarDrag::begin(Shown::Rail)
  }

  /// The offset that puts the pointer exactly `at` points wide for a drag that began at `start`.
  fn offset_to(at: Width, start: Width) -> Offset {
    Offset::new(at.points() - start.points())
  }

  #[test]
  fn sidebar_max_in_a_wide_window_is_the_widest_sidebar() {
    // Arrange
    let window = WIDE;

    // Act
    let max = sidebar_max(window);

    // Assert
    assert_eq!(max, SIDEBAR_MAX_WIDTH);
  }

  #[test]
  fn sidebar_max_in_a_narrow_window_is_the_narrowest_sidebar() {
    // Arrange
    let window = MIN_CHAT_WIDTH;

    // Act
    let max = sidebar_max(window);

    // Assert
    assert_eq!(max, SIDEBAR_MIN_WIDTH);
  }

  #[test]
  fn sidebar_max_between_the_bounds_leaves_the_chat_its_minimum() {
    // Arrange
    let window = WINDOW;

    // Act
    let max = sidebar_max(window);

    // Assert
    assert_eq!(max, WINDOW - MIN_CHAT_WIDTH);
  }

  #[test]
  fn clamp_sidebar_raises_a_width_below_the_minimum() {
    // Arrange
    let width = SIDEBAR_MIN_WIDTH - BEYOND;

    // Act
    let clamped = clamp_sidebar(width, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(clamped, SIDEBAR_MIN_WIDTH);
  }

  #[test]
  fn clamp_sidebar_lowers_a_width_above_the_max() {
    // Arrange
    let width = SIDEBAR_MAX_WIDTH + BEYOND;

    // Act
    let clamped = clamp_sidebar(width, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(clamped, SIDEBAR_MAX_WIDTH);
  }

  #[test]
  fn shown_folded_is_the_rail_whatever_the_width() {
    // Arrange
    let width = SIDEBAR_DEFAULT_WIDTH;

    // Act
    let shown = Shown::new(true, width);

    // Assert
    assert_eq!(shown, Shown::Rail);
  }

  #[test]
  fn shown_open_has_the_given_width() {
    // Arrange
    let width = SIDEBAR_DEFAULT_WIDTH;

    // Act
    let shown = Shown::new(false, width);

    // Assert
    assert_eq!(shown, Shown::Open(width));
  }

  #[test]
  fn rail_shows_the_rail_width() {
    // Arrange
    let shown = Shown::Rail;

    // Act
    let width = shown.width();

    // Assert
    assert_eq!(width, RAIL_WIDTH);
  }

  #[test]
  fn growing_the_rail_opens_the_sidebar_at_its_minimum() {
    // Arrange
    let shown = Shown::Rail;

    // Act
    let grown = shown.after(Resize::Grow, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(grown, Shown::Open(SIDEBAR_MIN_WIDTH));
  }

  #[test]
  fn growing_an_open_sidebar_adds_one_step() {
    // Arrange
    let shown = Shown::Open(SIDEBAR_DEFAULT_WIDTH);

    // Act
    let grown = shown.after(Resize::Grow, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(grown, Shown::Open(SIDEBAR_DEFAULT_WIDTH + KEY_STEP));
  }

  #[test]
  fn shrinking_an_open_sidebar_removes_one_step() {
    // Arrange
    let shown = Shown::Open(SIDEBAR_DEFAULT_WIDTH);

    // Act
    let shrunk = shown.after(Resize::Shrink, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(shrunk, Shown::Open(SIDEBAR_DEFAULT_WIDTH - KEY_STEP));
  }

  #[test]
  fn shrinking_the_minimum_sidebar_folds_it_to_the_rail() {
    // Arrange
    let shown = Shown::Open(SIDEBAR_MIN_WIDTH);

    // Act
    let shrunk = shown.after(Resize::Shrink, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(shrunk, Shown::Rail);
  }

  #[test]
  fn home_folds_the_sidebar_to_the_rail() {
    // Arrange
    let shown = Shown::Open(SIDEBAR_DEFAULT_WIDTH);

    // Act
    let folded = shown.after(Resize::Min, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(folded, Shown::Rail);
  }

  #[test]
  fn end_opens_the_sidebar_to_the_max() {
    // Arrange
    let shown = Shown::Open(SIDEBAR_DEFAULT_WIDTH);
    let max = SIDEBAR_MAX_WIDTH - BEYOND;

    // Act
    let opened = shown.after(Resize::Max, max);

    // Assert
    assert_eq!(opened, Shown::Open(max));
  }

  #[test]
  fn drag_to_the_snap_band_keeps_the_sidebar_open_at_its_minimum() {
    // Arrange
    let offset = offset_to(SNAP_WIDTH - SNAP_BAND, SIDEBAR_DEFAULT_WIDTH);

    // Act
    let shown = open_drag().preview(offset, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(shown, Shown::Open(SIDEBAR_MIN_WIDTH));
  }

  #[test]
  fn drag_below_the_snap_band_shows_the_rail() {
    // Arrange
    let offset = offset_to(SNAP_WIDTH - SNAP_BAND - ONE, SIDEBAR_DEFAULT_WIDTH);

    // Act
    let shown = open_drag().preview(offset, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(shown, Shown::Rail);
  }

  #[test]
  fn drag_from_the_rail_below_the_upper_band_keeps_the_rail() {
    // Arrange
    let offset = offset_to(SNAP_WIDTH + SNAP_BAND - ONE, RAIL_WIDTH);

    // Act
    let shown = rail_drag().preview(offset, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(shown, Shown::Rail);
  }

  #[test]
  fn drag_from_the_rail_to_the_upper_band_opens_the_sidebar_at_its_minimum() {
    // Arrange
    let offset = offset_to(SNAP_WIDTH + SNAP_BAND, RAIL_WIDTH);

    // Act
    let shown = rail_drag().preview(offset, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(shown, Shown::Open(SIDEBAR_MIN_WIDTH));
  }

  #[test]
  fn drag_beyond_the_max_stops_at_the_max() {
    // Arrange
    let offset = Offset::new(SIDEBAR_MAX_WIDTH.points());

    // Act
    let shown = open_drag().preview(offset, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(shown, Shown::Open(SIDEBAR_MAX_WIDTH));
  }

  #[test]
  fn following_across_the_snap_band_switches_to_the_rail() {
    // Arrange
    let mut drag = open_drag();
    let offset = offset_to(SNAP_WIDTH - SNAP_BAND - ONE, SIDEBAR_DEFAULT_WIDTH);

    // Act
    let shown = drag.follow(offset, SIDEBAR_MAX_WIDTH);

    // Assert
    assert!(shown.is_rail());
    assert!(drag.is_showing_rail());
  }

  #[test]
  fn following_reports_the_width_the_drag_shows() {
    // Arrange
    let mut drag = open_drag();
    let offset = offset_to(SIDEBAR_MAX_WIDTH, SIDEBAR_DEFAULT_WIDTH);

    // Act
    drag.follow(offset, SIDEBAR_MAX_WIDTH);

    // Assert
    assert_eq!(drag.width(), SIDEBAR_MAX_WIDTH);
  }

  #[test]
  fn a_drag_that_began_on_the_rail_remembers_it() {
    // Arrange
    let mut drag = rail_drag();
    let offset = offset_to(SIDEBAR_MAX_WIDTH, RAIL_WIDTH);

    // Act
    drag.follow(offset, SIDEBAR_MAX_WIDTH);

    // Assert
    assert!(drag.is_rail_at_start());
    assert!(!drag.is_showing_rail());
  }

  #[test]
  fn release_within_the_slop_of_an_untouched_drag_is_a_press() {
    // Arrange
    let drag = open_drag();

    // Act
    let press = drag.is_press(AT_THE_PRESS);

    // Assert
    assert!(press);
  }

  #[test]
  fn release_after_the_pointer_left_the_slop_is_not_a_press() {
    // Arrange
    let mut drag = open_drag();

    // Act
    drag.follow(PRESS_SLOP, SIDEBAR_MAX_WIDTH);
    let press = drag.is_press(AT_THE_PRESS);

    // Assert
    assert!(!press);
  }

  #[test]
  fn release_beyond_the_slop_is_not_a_press() {
    // Arrange
    let drag = open_drag();

    // Act
    let press = drag.is_press(PRESS_SLOP);

    // Assert
    assert!(!press);
  }
}
