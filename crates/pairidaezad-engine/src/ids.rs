//! Identifiers as the application's interface names them: text, which the engine reads once, where it arrives.

use uuid::Uuid;

use crate::{Error, Result};

/// Text that names a record by its identifier.
pub(crate) trait Named {
  /// The identifier of the record an operation is about.
  ///
  /// # Errors
  /// Returns not found for text that is not a UUID: it names no record.
  fn named<T: From<Uuid>>(&self) -> Result<T>;

  /// The identifier of a record a request relates another to: a bot's space or parent, a chat's section, a choice's connection.
  ///
  /// # Errors
  /// Returns an invalid relationship for text that is not a UUID: it names no record to relate to.
  fn related<T: From<Uuid>>(&self) -> Result<T>;
}

impl Named for str {
  fn named<T: From<Uuid>>(&self) -> Result<T> {
    Uuid::try_parse(self).ok().map(T::from).ok_or(Error::NotFound)
  }

  fn related<T: From<Uuid>>(&self) -> Result<T> {
    Uuid::try_parse(self).ok().map(T::from).ok_or(Error::InvalidRelationship)
  }
}
