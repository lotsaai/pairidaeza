use nsh_core::prelude::*;
use uuid::Uuid;

/// Makes the ids the app gives what it creates.
#[module]
pub struct Ids;

#[module]
impl Ids {
  /// A new UUID version 7: ordered by creation time.
  pub fn new_id() -> String {
    Uuid::now_v7().to_string()
  }
}

#[cfg(test)]
mod tests {
  use uuid::Version;

  use super::*;

  #[test]
  fn new_id_is_a_uuid_version_7() {
    let id = Uuid::parse_str(&Ids::new_id()).unwrap();
    assert_eq!(id.get_version(), Some(Version::SortRand));
  }
}
