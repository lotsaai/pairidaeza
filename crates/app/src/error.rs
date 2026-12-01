//! The crate's one error type: what the native components cannot read from, or keep in, the app's storage.

use std::num::ParseFloatError;

use nsh_core::storage::StorageFull;
use thiserror::Error;

/// Why a width could not be read from, or kept in, the app's storage.
#[derive(Debug, Error)]
pub enum Error {
  /// The saved width is not a number.
  #[error("the saved width {saved:?} at {key} is not a number")]
  WidthNotANumber {
    /// The storage key of the width.
    key: String,
    /// What the storage holds at `key`.
    saved: String,
    /// Why the text does not parse.
    #[source]
    source: ParseFloatError,
  },
  /// The saved width is a number that is not finite.
  #[error("the saved width {width} at {key} is not finite")]
  WidthNotFinite {
    /// The storage key of the width.
    key: String,
    /// The number the storage holds at `key`, in points.
    width: f32,
  },
  /// The saved width is narrower than the least the component keeps.
  #[error("the saved width {width} at {key} is narrower than the minimum of {min}")]
  WidthBelowMinimum {
    /// The storage key of the width.
    key: String,
    /// The number the storage holds at `key`, in points.
    width: f32,
    /// The least width the component keeps, in points.
    min: f32,
  },
  /// The storage refused to keep a width.
  #[error("the width {width} was not saved at {key}")]
  SaveWidth {
    /// The storage key of the width.
    key: String,
    /// The width that was refused, in points.
    width: f32,
    /// Why the storage refused it.
    #[source]
    source: StorageFull,
  },
}

/// A `Result` of this crate's [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
