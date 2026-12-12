//! What a host's tests give the verifications: the runtime over an isolated copy of the host's data, and the people, bots and
//! conditions the verifications start from.

use std::{
  fmt::{self, Debug, Formatter},
  time::Duration,
};

use bot_runtime::{BotId, Host, ModelConnection, RoutineId, SpaceId, ThreadId};
use bot_runtime_rig::RigRuntime;

/// A person of the host under test, in the space the host gave them.
pub struct Member<H: Host> {
  /// Who they are to the host.
  pub caller: H::Caller,
  /// Their space.
  pub space: SpaceId,
}

impl<H: Host> Debug for Member<H> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("Member").field("space", &self.space).finish_non_exhaustive()
  }
}

/// A host under test, over data no other test reads or writes.
///
/// The model flows are recorded against what the workbench creates, so it must create the same every time: a person's stored name is
/// the `name` asked for, and a bot is named `Scout` with no description and no instructions.
pub trait Workbench: Sync {
  /// The host under test.
  type Host: Host;

  /// The runtime over the host.
  fn runtime(&self) -> &RigRuntime<Self::Host>;

  /// The host.
  fn host(&self) -> &Self::Host;

  /// A new person named `name`, a member of a space of their own, with no model set up.
  fn person(&self, name: &str) -> impl Future<Output = Member<Self::Host>>;

  /// Sets `model` up as the only model `person` chats with, replacing any other.
  fn connect(&self, person: &Member<Self::Host>, model: &ModelConnection) -> impl Future<Output = ()>;

  /// A new bot in `person`'s space, created by them through the host, so the runtime started its thread and, when a model is set up
  /// for them, queued its introduction to them.
  fn bot(&self, person: &Member<Self::Host>) -> impl Future<Output = BotId>;

  /// Makes `guest` a member of `owner`'s space.
  fn share(&self, owner: &Member<Self::Host>, guest: &Member<Self::Host>) -> impl Future<Output = ()>;

  /// Makes the lease of every claimed run expire now.
  fn expire_leases(&self) -> impl Future<Output = ()>;

  /// Moves the next slot of `routine` back by `by`, as if the server had been down since that slot passed.
  fn overdue(&self, routine: &RoutineId, by: Duration) -> impl Future<Output = ()>;

  /// Signals, as a committed event does, that the log of `thread` gained an event.
  fn signal(&self, thread: &ThreadId) -> impl Future<Output = ()>;
}
