//! The wide-window frame: the sidebar, the chat column and the panel in one row.

mod edge;
mod frame;
mod input;
mod length;
mod saved;
mod sidebar;

use std::{error::Error as _, time::Duration};

use nsh_base::theme;
use nsh_core::{LayoutAnimation, LayoutCurve, LayoutTransition, prelude::*};

use crate::{Error, Result};
use edge::{EDGE_WIDTH, EdgeGesture, EdgeRange, resize_edge};
use frame::{Frame, PANEL_DEFAULT_WIDTH, PANEL_MIN_WIDTH, PanelDrag};
use input::{Command, PANEL_KEYS, Resize, SIDEBAR_KEYS, is_escape};
use length::{Offset, Width};
use saved::SavedWidths;
use sidebar::{RAIL_WIDTH, SIDEBAR_DEFAULT_WIDTH, Shown, SidebarDrag, clamp_sidebar, sidebar_max};

/// How long the sidebar takes to glide to its new width.
const SIDEBAR_GLIDE: Duration = Duration::from_millis(200);
/// How long the panel takes to glide to its new width.
const PANEL_GLIDE: Duration = Duration::from_millis(150);

/// The props of [`Workspace`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct WorkspaceProps {
  /// The signed-in user's id: each user keeps their own sidebar width.
  pub user_id: Prop<SharedString>,
  /// The sidebar is folded to the rail.
  #[prop(default)]
  pub collapsed: Prop<bool>,
  /// A panel is open beside or over the chat.
  #[prop(default)]
  pub panel_open: Prop<bool>,
  /// The sidebar's content.
  pub sidebar: Prop<Option<Slot>>,
  /// The panel's content.
  pub panel: Prop<Option<Slot>>,
  /// The chat column's content.
  pub children: Prop<Children>,
}

/// The events of a [`Workspace`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum WorkspaceEvent {
  /// The user folded or unfolded the sidebar from its edge: a press, a key, or a drag released.
  #[args(collapsed)]
  CollapsedChange(bool),
  /// While the sidebar's edge is dragged: whether the sidebar now shows as the rail.
  #[args(collapsed)]
  PreviewChange(bool),
  /// The drag of the sidebar's edge ended: nothing is previewed any more.
  PreviewEnd,
  /// Escape was pressed inside the panel.
  PanelEscape,
}

/// Glides the next layout change over `duration`, unless the user asked for reduced motion.
fn glide(duration: Duration) {
  if !reduce_motion() {
    animate_layout(LayoutAnimation {
      update: Some(LayoutTransition::new(LayoutCurve::EaseOut, duration.as_secs_f32() * 1000.0)),
      ..LayoutAnimation::default()
    });
  }
}

/// How wide the window is now. Reading it subscribes the running computation.
fn window_width() -> Width {
  Width::new(window().width.0)
}

/// Logs `error` and its causes, then what the frame does instead.
fn warn(error: &Error, instead: &str) {
  let mut message = format!("{error}");
  let mut cause = error.source();
  while let Some(source) = cause {
    message = format!("{message}: {source}");
    cause = source.source();
  }
  log::warn!("{message}: {instead}");
}

/// The width `read` found, or `fallback` after logging why the saved entry is not a usable width.
fn width_or(read: Result<Width>, fallback: Width) -> Width {
  read.unwrap_or_else(|error| {
    warn(&error, "using the default width");
    fallback
  })
}

/// Logs a width the storage refused: it then holds for this run only.
fn warn_unless_saved(saved: Result<()>) {
  if let Err(error) = saved {
    warn(&error, "the width holds for this run only");
  }
}

/// The wide-window frame: the sidebar, the chat column and the panel in one row. It owns their widths, the panel's place beside or over the chat, and both resize edges.
/// Its props are [`WorkspaceProps`] and its events are [`WorkspaceEvent`].
#[component]
pub fn Workspace(props: WorkspaceProps, cx: Scope<WorkspaceEvent>) -> impl IntoElement {
  let saved = computed(move || SavedWidths::for_user(&props.user_id.get()));
  let preferred = signal(SIDEBAR_DEFAULT_WIDTH);
  effect(move || {
    let saved = saved.get();
    untracked(|| preferred.set(width_or(saved.sidebar_width(), SIDEBAR_DEFAULT_WIDTH)));
  });
  let drag = signal(None::<SidebarDrag>);
  let max = computed(move || sidebar_max(window_width()));
  let sidebar_width = computed(move || match drag.get() {
    Some(gesture) => gesture.width().narrower(max.get()),
    None if props.collapsed.get() => RAIL_WIDTH,
    None => clamp_sidebar(preferred.get(), max.get()),
  });
  let panel_preferred = signal(width_or(saved.get_untracked().panel_width(), PANEL_DEFAULT_WIDTH));
  let panel_drag = stored(None::<PanelDrag>);
  let frame = computed(move || Frame::new(window_width(), sidebar_width.get()));
  let is_over = computed(move || frame.get().is_panel_over());
  let panel_limit = computed(move || frame.get().panel_max());
  let panel_width = computed(move || frame.get().clamp_panel(panel_preferred.get()));
  let is_covering = computed(move || props.panel_open.get() && frame.get().is_panel_covering(panel_width.get()));
  let panel_ref = element_ref();
  effect(move || {
    if is_covering.get() {
      untracked(|| panel_ref.focus());
    }
  });

  // Sidebar handlers.
  let commit = move |next: Shown| match next {
    Shown::Rail => cx.emit(WorkspaceEvent::CollapsedChange(true)),
    Shown::Open(width) => {
      let width = clamp_sidebar(width, max.get_untracked());
      preferred.set(width);
      warn_unless_saved(saved.get_untracked().save_sidebar_width(width));
      cx.emit(WorkspaceEvent::CollapsedChange(false));
    }
  };
  let sidebar_command = move |command: Command| {
    glide(SIDEBAR_GLIDE);
    match command {
      Command::Toggle => cx.emit(WorkspaceEvent::CollapsedChange(!props.collapsed.get_untracked())),
      Command::Resize(resize) => {
        let shown = Shown::new(props.collapsed.get_untracked(), sidebar_width.get_untracked());
        commit(shown.after(resize, max.get_untracked()));
      }
    }
  };
  let sidebar_start = move || {
    let start = Shown::new(props.collapsed.get_untracked(), sidebar_width.get_untracked());
    drag.set(Some(SidebarDrag::begin(start)));
  };
  let sidebar_move = move |offset: Offset| {
    let Some(mut gesture) = drag.get_untracked() else { return };
    let was_rail = gesture.is_showing_rail();
    let shown = gesture.follow(offset, max.get_untracked());
    if shown.is_rail() != was_rail {
      cx.emit(WorkspaceEvent::PreviewChange(shown.is_rail()));
    }
    drag.set(Some(gesture));
  };
  let sidebar_end = move |offset: Offset| {
    let Some(gesture) = drag.get_untracked() else { return };
    if gesture.is_press(offset) {
      glide(SIDEBAR_GLIDE);
      cx.emit(WorkspaceEvent::CollapsedChange(!gesture.is_rail_at_start()));
    } else {
      commit(gesture.preview(offset, max.get_untracked()));
    }
    drag.set(None);
    cx.emit(WorkspaceEvent::PreviewEnd);
  };

  // Panel handlers.
  let save_panel = move || warn_unless_saved(saved.get_untracked().save_panel_width(panel_preferred.get_untracked()));
  let panel_command = move |resize: Resize| {
    glide(PANEL_GLIDE);
    panel_preferred.set(frame.get_untracked().panel_after(resize, panel_width.get_untracked()));
    save_panel();
  };
  let panel_edge = move || {
    resize_edge(
      EdgeRange {
        label: "Resize panel",
        min: PANEL_MIN_WIDTH,
        max: panel_limit,
        now: panel_width,
      },
      PANEL_KEYS,
      panel_command,
      EdgeGesture {
        on_start: move || panel_drag.with(|gesture| *gesture = Some(PanelDrag::begin(panel_width.get_untracked()))),
        on_move: move |offset| {
          if let Some(gesture) = panel_drag.get() {
            panel_preferred.set(gesture.follow(offset, frame.get_untracked()));
          }
        },
        on_end: move |_| {
          if panel_drag.replace(None).is_some() {
            save_panel();
          }
        },
      },
    )
    .left(px(0.0))
  };
  let escape = move |event: &KeyEvent| {
    if is_escape(event) {
      cx.emit(WorkspaceEvent::PanelEscape);
    }
  };

  view()
    .flex_1()
    .flex_row()
    .relative()
    .min_w(px(0.0))
    .overflow_hidden()
    .child(
      view()
        .relative()
        .flex_shrink_0()
        .w(move || Length::from(px(sidebar_width.get().points())))
        .border_r_1()
        .border_color(move || theme().sidebar_border)
        .overflow_hidden()
        .child(props.sidebar.place(|s| s.flex_1())),
    )
    .child(
      view()
        .flex_1()
        .min_w(px(0.0))
        .pointer_events(move || {
          if is_covering.get() {
            PointerEvents::None
          } else {
            PointerEvents::Auto
          }
        })
        .accessibility_elements_hidden(is_covering)
        .child(props.children),
    )
    .child(when(props.panel_open, move || {
      view()
        .flex_col()
        .flex_shrink_0()
        .w(move || Length::from(px(panel_width.get().points())))
        .border_l_1()
        .border_color(move || theme().sidebar_border)
        .bg(move || theme().background)
        // A Tab stop only while it covers the chat and takes the focus there; beside the chat the keyboard reaches its content.
        .focusable(is_covering)
        .role(AccessibilityRole::Region)
        .label("Side panel")
        .element_ref(&panel_ref)
        .on_key_down(escape)
        .style_with(move |s| {
          if is_over.get() {
            s.absolute().top(px(0.0)).bottom(px(0.0)).right(px(0.0)).z_index(20)
          } else {
            s.relative()
          }
        })
        .child(panel_edge())
        .child(props.panel.place(|s| s.flex_1()))
    }))
    .child(
      resize_edge(
        EdgeRange {
          label: "Resize bots sidebar",
          min: RAIL_WIDTH,
          max,
          now: sidebar_width,
        },
        SIDEBAR_KEYS,
        sidebar_command,
        EdgeGesture {
          on_start: sidebar_start,
          on_move: sidebar_move,
          on_end: sidebar_end,
        },
      )
      .left(move || Length::from(px(sidebar_width.get().points() - EDGE_WIDTH / 2.0))),
    )
}
