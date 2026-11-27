//! The widths the user dragged to, kept in the app's storage across runs.
//!
//! A missing entry is the normal first run and silently means the default width. An entry that is not a
//! usable width, or a write the storage refuses, is an [`Error`] for the caller to report: the width then
//! holds for this run only.

use nsh_core::storage::Storage;

use super::{
  frame::{PANEL_DEFAULT_WIDTH, PANEL_MIN_WIDTH},
  length::Width,
  sidebar::{SIDEBAR_DEFAULT_WIDTH, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH},
};
use crate::{Error, Result};

/// The storage key of the panel's width: one for the app.
const PANEL_WIDTH_KEY: &str = "pairidaeza.panelWidth";
/// The storage key prefix of a user's sidebar width.
const SIDEBAR_WIDTH_KEY: &str = "pairidaeza.sidebarWidth";

/// The widths in the app's storage: one user's sidebar width and the app's panel width.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SavedWidths {
  sidebar_key: String,
}

impl SavedWidths {
  /// The widths `user` keeps: each user has their own sidebar width.
  pub(super) fn for_user(user: &str) -> Self {
    Self {
      sidebar_key: format!("{SIDEBAR_WIDTH_KEY}:{user}"),
    }
  }

  /// The sidebar width saved, kept within the sidebar's range, or the default for a first run.
  ///
  /// # Errors
  ///
  /// [`Error::WidthNotANumber`], [`Error::WidthNotFinite`] or [`Error::WidthBelowMinimum`] when the entry is not a usable width.
  pub(super) fn sidebar_width(&self) -> Result<Width> {
    Self::decode_sidebar_width(&self.sidebar_key, Storage::get_item(&self.sidebar_key).as_deref())
  }

  /// The panel width saved, kept within the panel's range, or the default for a first run.
  ///
  /// # Errors
  ///
  /// [`Error::WidthNotANumber`], [`Error::WidthNotFinite`] or [`Error::WidthBelowMinimum`] when the entry is not a usable width.
  pub(super) fn panel_width(&self) -> Result<Width> {
    Self::decode_panel_width(PANEL_WIDTH_KEY, Storage::get_item(PANEL_WIDTH_KEY).as_deref())
  }

  /// Saves the sidebar `width`.
  ///
  /// # Errors
  ///
  /// [`Error::SaveWidth`] when the storage refuses the write.
  pub(super) fn save_sidebar_width(&self, width: Width) -> Result<()> {
    Self::write_width(&self.sidebar_key, width)
  }

  /// Saves the panel `width`.
  ///
  /// # Errors
  ///
  /// [`Error::SaveWidth`] when the storage refuses the write.
  pub(super) fn save_panel_width(&self, width: Width) -> Result<()> {
    Self::write_width(PANEL_WIDTH_KEY, width)
  }

  /// Writes `width` rounded to whole points.
  fn write_width(key: &str, width: Width) -> Result<()> {
    Storage::set_item(key, width.points().round().to_string()).map_err(|source| Error::SaveWidth {
      key: key.to_owned(),
      width: width.points(),
      source,
    })
  }

  /// The finite number in `saved` that is at least `min`.
  fn parse_width(key: &str, saved: &str, min: Width) -> Result<Width> {
    let points = saved.parse::<f32>().map_err(|source| Error::WidthNotANumber {
      key: key.to_owned(),
      saved: saved.to_owned(),
      source,
    })?;
    let width = Width::new(points);
    if !width.is_finite() {
      return Err(Error::WidthNotFinite {
        key: key.to_owned(),
        width: points,
      });
    }
    if width < min {
      return Err(Error::WidthBelowMinimum {
        key: key.to_owned(),
        width: points,
        min: min.points(),
      });
    }
    Ok(width)
  }

  /// The sidebar width in `saved`, kept within the sidebar's range, or the default when there is none.
  fn decode_sidebar_width(key: &str, saved: Option<&str>) -> Result<Width> {
    saved.map_or(Ok(SIDEBAR_DEFAULT_WIDTH), |saved| {
      Self::parse_width(key, saved, SIDEBAR_MIN_WIDTH).map(|width| width.clamped(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH))
    })
  }

  /// The panel width in `saved`, or the default when there is none. The window's room caps it at render, not here.
  fn decode_panel_width(key: &str, saved: Option<&str>) -> Result<Width> {
    saved.map_or(Ok(PANEL_DEFAULT_WIDTH), |saved| Self::parse_width(key, saved, PANEL_MIN_WIDTH))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const KEY: &str = "test.width";
  const BEYOND: Width = Width::new(100.0);
  const ONE: Width = Width::new(1.0);
  const NOT_A_NUMBER: &str = "abc";
  const NAN: &str = "NaN";
  const INFINITY: &str = "inf";

  fn text(width: Width) -> String {
    width.points().to_string()
  }

  #[test]
  fn sidebar_key_names_the_user() {
    // Arrange
    let user = "u-1";

    // Act
    let saved = SavedWidths::for_user(user);

    // Assert
    assert_eq!(saved.sidebar_key, "pairidaeza.sidebarWidth:u-1");
  }

  #[test]
  fn missing_sidebar_width_is_the_default() {
    // Arrange
    let saved = None;

    // Act
    let width = SavedWidths::decode_sidebar_width(KEY, saved);

    // Assert
    assert!(matches!(width, Ok(width) if width == SIDEBAR_DEFAULT_WIDTH));
  }

  #[test]
  fn sidebar_width_in_range_is_kept() {
    // Arrange
    let in_range = SIDEBAR_MIN_WIDTH + ONE;
    let saved = text(in_range);

    // Act
    let width = SavedWidths::decode_sidebar_width(KEY, Some(&saved));

    // Assert
    assert!(matches!(width, Ok(width) if width == in_range));
  }

  #[test]
  fn sidebar_width_below_the_minimum_is_an_error() {
    // Arrange
    let saved = text(SIDEBAR_MIN_WIDTH - ONE);

    // Act
    let width = SavedWidths::decode_sidebar_width(KEY, Some(&saved));

    // Assert
    assert!(matches!(width, Err(Error::WidthBelowMinimum { key, width, min }) if key == KEY && width == 239.0 && min == 240.0));
  }

  #[test]
  fn sidebar_width_above_the_maximum_is_the_maximum() {
    // Arrange
    let saved = text(SIDEBAR_MAX_WIDTH + BEYOND);

    // Act
    let width = SavedWidths::decode_sidebar_width(KEY, Some(&saved));

    // Assert
    assert!(matches!(width, Ok(width) if width == SIDEBAR_MAX_WIDTH));
  }

  #[test]
  fn sidebar_width_that_is_not_a_number_is_an_error() {
    // Arrange
    let saved = NOT_A_NUMBER;

    // Act
    let width = SavedWidths::decode_sidebar_width(KEY, Some(saved));

    // Assert
    assert!(matches!(width, Err(Error::WidthNotANumber { key, saved, .. }) if key == KEY && saved == NOT_A_NUMBER));
  }

  #[test]
  fn sidebar_width_of_nan_is_an_error() {
    // Arrange
    let saved = NAN;

    // Act
    let width = SavedWidths::decode_sidebar_width(KEY, Some(saved));

    // Assert
    assert!(matches!(width, Err(Error::WidthNotFinite { key, .. }) if key == KEY));
  }

  #[test]
  fn sidebar_width_of_infinity_is_an_error() {
    // Arrange
    let saved = INFINITY;

    // Act
    let width = SavedWidths::decode_sidebar_width(KEY, Some(saved));

    // Assert
    assert!(matches!(width, Err(Error::WidthNotFinite { key, .. }) if key == KEY));
  }

  #[test]
  fn missing_panel_width_is_the_default() {
    // Arrange
    let saved = None;

    // Act
    let width = SavedWidths::decode_panel_width(KEY, saved);

    // Assert
    assert!(matches!(width, Ok(width) if width == PANEL_DEFAULT_WIDTH));
  }

  #[test]
  fn panel_width_in_range_is_kept() {
    // Arrange
    let in_range = PANEL_MIN_WIDTH + BEYOND;
    let saved = text(in_range);

    // Act
    let width = SavedWidths::decode_panel_width(KEY, Some(&saved));

    // Assert
    assert!(matches!(width, Ok(width) if width == in_range));
  }

  #[test]
  fn panel_width_below_the_minimum_is_an_error() {
    // Arrange
    let saved = text(PANEL_MIN_WIDTH - ONE);

    // Act
    let width = SavedWidths::decode_panel_width(KEY, Some(&saved));

    // Assert
    assert!(matches!(width, Err(Error::WidthBelowMinimum { key, width, min }) if key == KEY && width == 319.0 && min == 320.0));
  }

  #[test]
  fn panel_width_above_any_cap_is_kept_for_the_frame_to_clamp() {
    // Arrange
    let saved = text(Width::new(5000.0));

    // Act
    let width = SavedWidths::decode_panel_width(KEY, Some(&saved));

    // Assert
    assert!(matches!(width, Ok(width) if width == Width::new(5000.0)));
  }

  #[test]
  fn panel_width_that_is_not_a_number_is_an_error() {
    // Arrange
    let saved = NOT_A_NUMBER;

    // Act
    let width = SavedWidths::decode_panel_width(KEY, Some(saved));

    // Assert
    assert!(matches!(width, Err(Error::WidthNotANumber { key, saved, .. }) if key == KEY && saved == NOT_A_NUMBER));
  }

  #[test]
  fn panel_width_of_nan_is_an_error() {
    // Arrange
    let saved = NAN;

    // Act
    let width = SavedWidths::decode_panel_width(KEY, Some(saved));

    // Assert
    assert!(matches!(width, Err(Error::WidthNotFinite { key, .. }) if key == KEY));
  }

  #[test]
  fn panel_width_of_infinity_is_an_error() {
    // Arrange
    let saved = INFINITY;

    // Act
    let width = SavedWidths::decode_panel_width(KEY, Some(saved));

    // Assert
    assert!(matches!(width, Err(Error::WidthNotFinite { key, .. }) if key == KEY));
  }
}
