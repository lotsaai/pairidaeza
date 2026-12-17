use uuid::Uuid;

use crate::{Error, Result};

pub(crate) trait Named {
  fn named<T: From<Uuid>>(&self) -> Result<T>;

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
