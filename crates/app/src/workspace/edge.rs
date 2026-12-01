//! The resize edge: an 8pt focusable adjustable band that reports a drag and keys.

use nsh_base::theme;
use nsh_core::{AccessibilityValue, prelude::*};

use super::{
  input::{Keymap, accessibility_actions},
  length::{Offset, Width},
};

/// The width of the band a user grabs.
pub(super) const EDGE_WIDTH: f32 = 8.0;

/// The range an edge reports to assistive technologies: its name, its smallest value, and the largest and current
/// values as they change.
#[derive(Clone, Copy)]
pub(super) struct EdgeRange {
  /// The edge's accessible name.
  pub(super) label: &'static str,
  /// The smallest width the edge reaches.
  pub(super) min: Width,
  /// The largest width the edge reaches now.
  pub(super) max: Memo<Width>,
  /// The width the edge shows now.
  pub(super) now: Memo<Width>,
}

/// What an edge tells its owner as a drag runs.
pub(super) struct EdgeGesture<S, M, E> {
  /// Called when the gesture is granted.
  pub(super) on_start: S,
  /// Called with the offset from the press as the pointer moves.
  pub(super) on_move: M,
  /// Called with the final offset when the gesture is released or terminated.
  pub(super) on_end: E,
}

/// A resize edge whose keys and accessibility actions are read by `keys`.
///
/// `on_command` hears the commands the edge understands. The gesture reports through [`EdgeGesture`]. The caller
/// places the band with `.left(..)`.
pub(super) fn resize_edge<C: Copy + 'static>(
  range: EdgeRange,
  keys: Keymap<C>,
  on_command: impl Fn(C) + Copy + 'static,
  gesture: EdgeGesture<impl Fn() + 'static, impl Fn(Offset) + 'static, impl Fn(Offset) + Copy + 'static>,
) -> View {
  let EdgeGesture { on_start, on_move, on_end } = gesture;
  view()
    .absolute()
    .top(px(0.0))
    .bottom(px(0.0))
    .w(px(EDGE_WIDTH))
    .z_index(30)
    .cursor(Cursor::ColResize)
    .focusable(true)
    .role(AccessibilityRole::Adjustable)
    .label(range.label)
    .accessibility_value(move || {
      Some(AccessibilityValue {
        min: Some(range.min.points()),
        max: Some(range.max.get().points()),
        now: Some(range.now.get().points()),
        ..AccessibilityValue::default()
      })
    })
    .accessibility_actions(accessibility_actions())
    .on_accessibility_action(move |name: &str| {
      if let Some(command) = keys.command_for_action(name) {
        on_command(command);
      }
    })
    .on_key_down(move |event: &KeyEvent| {
      if let Some(command) = keys.command_for_key(event) {
        on_command(command);
      }
    })
    .hover(|s| s.bg(move || theme().sidebar_border))
    .active(|s| s.bg(move || theme().sidebar_border))
    .focus_visible(|s| s.bg(move || theme().sidebar_border))
    .claim_touches(TouchClaim::on_start().ask(|request: &ClaimRequest| request.claim()))
    .keep_touches(true)
    .on_responder_grant(move |_: &ResponderEvent| on_start())
    .on_responder_move(move |event: &ResponderEvent| on_move(Offset::new(event.gesture.delta.x.0)))
    .on_responder_release(move |event: &ResponderEvent| on_end(Offset::new(event.gesture.delta.x.0)))
    .on_responder_terminate(move |event: &ResponderEvent| on_end(Offset::new(event.gesture.delta.x.0)))
}
