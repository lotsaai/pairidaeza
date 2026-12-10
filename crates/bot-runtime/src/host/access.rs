use super::HostTypes;
use crate::{PersonId, SpaceId, ThreadId};

/// A thread as a caller reaches it: the space it belongs to, and the stored person the caller is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
  /// The thread's space.
  pub space: SpaceId,
  /// The person the caller is in that space.
  pub person: PersonId,
}

/// Who reaches what: the host's checks of a caller against its threads and spaces.
pub trait Access: HostTypes {
  /// Where the caller reaches `thread`, and as which person.
  ///
  /// The caller reaches a thread only as a member of its space. `None` when the thread does not exist or the caller is not a member
  /// of its space.
  fn reach(&self, caller: &Self::Caller, thread: &ThreadId) -> impl Future<Output = Result<Option<Reach>, Self::Error>> + Send;

  /// The person the caller is in `space`. `None` when the caller is not a member of it.
  fn reach_space(&self, caller: &Self::Caller, space: &SpaceId) -> impl Future<Output = Result<Option<PersonId>, Self::Error>> + Send;

  /// The caller a stored person is, for work done on their behalf. `None` when the person is no longer stored.
  fn caller(&self, person: &PersonId) -> impl Future<Output = Result<Option<Self::Caller>, Self::Error>> + Send;
}
