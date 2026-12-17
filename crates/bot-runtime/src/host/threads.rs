use protocol::Chat;

use super::HostTypes;
use crate::{BotId, SpaceId, ThreadId};

/// A thread locked for the writes that order its runs and events. Only [`ThreadStore::lock_thread`] gives one, so a write that takes
/// it runs after the lock.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LockedThread {
  /// The thread.
  pub id: ThreadId,
  /// Its space.
  pub space: SpaceId,
  /// The bot whose own thread it is; `None` for a group.
  pub bot: Option<BotId>,
}

impl LockedThread {
  /// The lock on the thread `id` of `space`, the own thread of `bot` or a group's: for [`ThreadStore::lock_thread`] implementations.
  #[must_use]
  pub fn new(id: ThreadId, space: SpaceId, bot: Option<BotId>) -> Self {
    Self { id, space, bot }
  }
}

/// The threads a bot's deletion removes or changes, locked. Only [`ThreadStore::lock_bot_threads`] gives one.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BotThreadsLocked {
  /// The bot being deleted.
  pub bot: BotId,
}

impl BotThreadsLocked {
  /// The lock on the threads of `bot`: for [`ThreadStore::lock_bot_threads`] implementations.
  #[must_use]
  pub fn new(bot: BotId) -> Self {
    Self { bot }
  }
}

/// The host's threads: their locks, a bot's own thread, and groups of bots.
pub trait ThreadStore: HostTypes {
  /// Locks `thread` until the unit of work ends. This lock orders every write of the thread's runs and events: every writer takes it
  /// before it touches the thread's runs. `None` when the thread does not exist.
  fn lock_thread(&self, thread: &ThreadId) -> impl Future<Output = Result<Option<LockedThread>, Self::Error>> + Send;

  /// Holds `thread` still until the unit of work ends, so its messages, runs and event cursor read together: writers wait until then.
  /// `false` when the thread does not exist.
  fn share_thread(&self, thread: &ThreadId) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Locks, until the unit of work ends, the threads a bot's deletion removes or changes: its own thread and the groups it is in, in
  /// one stable order (by thread identifier), before the deletion reaches their runs.
  fn lock_bot_threads(&self, bot: &BotId) -> impl Future<Output = Result<BotThreadsLocked, Self::Error>> + Send;

  /// The space a thread belongs to. `None` when the thread does not exist.
  fn thread_space(&self, thread: &ThreadId) -> impl Future<Output = Result<Option<SpaceId>, Self::Error>> + Send;

  /// Starts a bot's own thread, whose identifier is the bot's, in the bot's space.
  fn open_direct(&self, space: &SpaceId, bot: &BotId) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// Deletes, with their messages, runs and events, the groups that hold the locked bot and fewer than three bots: the groups the
  /// bot's leaving would leave with fewer than two.
  fn delete_groups_left_small(&self, locked: &BotThreadsLocked) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// Creates the group `group`, named `name`, in `space`, with no bots. `false`, and nothing stored, when the caller is not a member of
  /// the space.
  fn insert_group(
    &self,
    caller: &Self::Caller,
    group: &ThreadId,
    space: &SpaceId,
    name: &str,
  ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Adds `bots` to a new group, in the order given. Answers the bots it added: only bots of the group's space are added.
  fn insert_group_bots(&self, group: &ThreadId, bots: &[BotId]) -> impl Future<Output = Result<Vec<BotId>, Self::Error>> + Send;

  /// Locks a group the caller reaches until the unit of work ends, so concurrent additions cannot pass its size limit. `false` when the
  /// thread does not exist, is not a group, or the caller is not a member of its space.
  fn lock_group(&self, caller: &Self::Caller, group: &ThreadId) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Adds `bot` to a group, after its last bot. `false`, and nothing stored, when the bot is not in the group's space.
  fn insert_group_bot(&self, group: &ThreadId, bot: &BotId) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Deletes a group the caller reaches, with its messages, runs and events. `false`, and nothing deleted, when the thread does not
  /// exist, is a bot's own thread, or the caller is not a member of its space.
  fn delete_group(&self, caller: &Self::Caller, group: &ThreadId) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// The caller's chats in every space they are a member of, in the order their chat list shows them, each with its newest words and
  /// the caller's own state of it.
  fn chats(&self, caller: &Self::Caller) -> impl Future<Output = Result<Vec<Chat>, Self::Error>> + Send;
}
