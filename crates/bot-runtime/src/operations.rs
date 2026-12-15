use std::{
  fmt::{self, Debug, Formatter},
  pin::Pin,
};

use futures_core::Stream;
use protocol::{
  AnswerAsk, Chat, ChatEvent, CreateGroup, JoinGroup, ListedModel, MediaKind, MessagePage, MessagesQuery, ModelFacts, RunActivity,
  RunsQuery, SendMessage, SignInMode, SignInProvider, SpaceChange, ThreadMessage,
};
use secrecy::SecretString;

use crate::{
  Bot, BotId, Host, MessageId, ProviderAccess, Result, Routine, RoutineDraft, RoutineId, RoutineRun, RunId, Session, SpaceId, ThreadId,
};

/// A person's message as the runtime accepted it.
#[derive(Clone, Debug)]
pub struct Sent {
  /// The message as stored.
  pub message: ThreadMessage,
  /// `false` when an earlier request stored the message under the same identifier, which this one repeated; it then started nothing.
  pub created: bool,
}

/// A device-code sign-in the runtime started with a provider: what the person enters where, and the rest of the sign-in.
pub struct DeviceSignIn {
  /// The page where the person enters the code.
  pub verification_uri: String,
  /// The code the person enters there.
  pub user_code: String,
  /// The rest of the sign-in: waits for the person to enter the code, then answers the sign-in as the runtime keeps it, which the
  /// host seals into the person's connection. Fails when the person refused, the code expired or the provider failed. Nothing runs
  /// until it is polled, and dropping it ends the sign-in.
  pub signed_in: Pin<Box<dyn Future<Output = Result<SecretString>> + Send>>,
}

impl Debug for DeviceSignIn {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("DeviceSignIn")
      .field("verification_uri", &self.verification_uri)
      .finish_non_exhaustive()
  }
}

/// A sign-in the person completes in their browser and pastes back: the provider's page to open, and what the runtime needs to
/// finish it from the pasted value.
#[derive(Debug)]
pub struct BrowserSignIn {
  /// The provider's sign-in page.
  pub authorize_url: String,
  /// What finishing it needs; the host keeps it until the person pastes the value back.
  pub pending: PendingSignIn,
}

/// A browser sign-in waiting for its pasted value: the provider, the state the pasted value must carry, the PKCE verifier the
/// code is exchanged with, and the redirect address the provider was given.
#[derive(Clone, Debug)]
pub struct PendingSignIn {
  /// The provider signed in to.
  pub provider: SignInProvider,
  /// The state the authorize page was sent; a pasted value naming another is refused.
  pub state: String,
  /// The PKCE verifier.
  pub verifier: SecretString,
  /// The redirect address the authorize page was sent, which the exchange repeats.
  pub redirect_uri: String,
}

/// A sign-in the runtime started, by how the person completes it.
#[derive(Debug)]
pub enum SignIn {
  /// The person enters a code on the provider's page.
  Device(DeviceSignIn),
  /// The person opens the provider's page and pastes back where it sent them.
  Browser(BrowserSignIn),
}

/// A bot runtime: everything that runs bot-based conversations, over the host it is given.
pub trait Runtime: Send + Sync + 'static {
  /// The host it runs in.
  type Host: Host;

  /// Whether the runtime can call models of `provider`.
  fn serves(&self, provider: &str) -> bool;

  /// Every provider [`Self::serves`] accepts, by the identifier a connection names it with, in order.
  fn providers(&self) -> Vec<String>;

  /// The models `access`'s provider serves with its key, in the order the provider lists them, each with what the runtime's model
  /// catalog knows of it. Refuses a provider the runtime does not serve, and answers the provider's failure to list them as a
  /// listing error; no other list stands in for the provider's.
  fn models(&self, access: &ProviderAccess) -> impl Future<Output = Result<Vec<ListedModel>>> + Send;

  /// The models `provider` makes `kind` of media with, each by the identifier the provider names it with and its name; none when it
  /// makes none. A provider that publishes its media models is read live, and its failure to answer is a listing error.
  fn media_models(&self, provider: &str, kind: MediaKind) -> impl Future<Output = Result<Vec<ListedModel>>> + Send;

  /// Every model of `provider` the runtime's model catalog lists, with what it knows of each, without asking the provider; none for
  /// a provider whose models the catalog does not file.
  fn catalog_models(&self, provider: &str) -> Vec<ListedModel>;

  /// What the runtime's model catalog knows of `model` of `provider`, without asking the provider; `None` when it does not list it.
  fn model_facts(&self, provider: &str, model: &str) -> Option<ModelFacts>;

  /// Starts signing a person in to `provider` in `mode`: answers once the provider gave a device code, or with the provider's
  /// page for a browser sign-in. Fails with a sign-in error when the provider gives no code or does not offer `mode`.
  fn sign_in(&self, provider: SignInProvider, mode: SignInMode) -> impl Future<Output = Result<SignIn>> + Send;

  /// Finishes the browser sign-in `pending` with the value the person `pasted`: answers the sign-in as the runtime keeps it, which
  /// the host seals into the person's connection. Refuses a value that holds no code, or that names another sign-in's state (the
  /// person pastes again); fails with a sign-in error when the provider refused the sign-in or the code exchange.
  fn finish_sign_in(&self, pending: &PendingSignIn, pasted: &str) -> impl Future<Output = Result<SecretString>> + Send;

  /// Sends the caller's message to a thread they reach and, in the same unit of work, gives the bots it reaches their work: a new run,
  /// or the message held for a bot's busy run. A bare "stop" stops the thread's runs; a reaction to a bot's message may wake that bot;
  /// typed text answers the question the caller's run waits on. Repeating an identifier this caller already stored in this thread
  /// answers that message and starts nothing.
  fn send(
    &self,
    caller: &<Self::Host as Host>::Caller,
    thread: &ThreadId,
    request: SendMessage,
  ) -> impl Future<Output = Result<Sent>> + Send;

  /// Answers a bot's question in `message` with one of the actions it offers, and queues again the run that waits on the answer.
  fn answer(
    &self,
    caller: &<Self::Host as Host>::Caller,
    thread: &ThreadId,
    message: MessageId,
    request: AnswerAsk,
  ) -> impl Future<Output = Result<ThreadMessage>> + Send;

  /// Stops every run of a thread the caller reaches that works or waits.
  fn stop(&self, caller: &<Self::Host as Host>::Caller, thread: &ThreadId) -> impl Future<Output = Result<()>> + Send;

  /// Clears a thread the caller reaches: stops its runs and deletes every message the caller may delete.
  fn clear(&self, caller: &<Self::Host as Host>::Caller, thread: &ThreadId) -> impl Future<Output = Result<()>> + Send;

  /// Deletes the message `message` of a thread the caller reaches: a bot's or the application's, or the caller's own. Refuses another
  /// person's message as forbidden, and a message the thread does not hold as not found.
  fn delete_message(
    &self,
    caller: &<Self::Host as Host>::Caller,
    thread: &ThreadId,
    message: MessageId,
  ) -> impl Future<Output = Result<()>> + Send;

  /// Runs again the caller's failed run `run` of a thread they reach, while nobody wrote in the thread since.
  fn retry(&self, caller: &<Self::Host as Host>::Caller, thread: &ThreadId, run: RunId) -> impl Future<Output = Result<()>> + Send;

  /// A page of a thread's transcript, read together with its event cursor, its runs that work or wait and, on the newest page, its
  /// newest run when that failed.
  fn page(
    &self,
    caller: &<Self::Host as Host>::Caller,
    thread: &ThreadId,
    query: MessagesQuery,
  ) -> impl Future<Output = Result<MessagePage>> + Send;

  /// The events of a thread the caller reaches after the cursor `after`, then each new one as it commits. The stream ends when the
  /// reader stops polling it, or when the caller no longer reaches the thread.
  fn events(
    &self,
    caller: &<Self::Host as Host>::Caller,
    thread: &ThreadId,
    after: i64,
  ) -> impl Future<Output = Result<impl Stream<Item = Result<ChatEvent>> + Send + 'static + use<Self>>> + Send;

  /// The runs of `space` its Activity lists, as `query` asks: those that work or wait, or each chat's latest settled run. Refuses as
  /// not found a space the caller is not a member of.
  fn activity(
    &self,
    caller: &<Self::Host as Host>::Caller,
    space: &SpaceId,
    query: &RunsQuery,
  ) -> impl Future<Output = Result<Vec<RunActivity>>> + Send;

  /// A change each time a run of `space` changes status, so a client reads its Activity again. The stream ends when the reader stops
  /// polling it. Refuses as not found a space the caller is not a member of.
  fn space_events(
    &self,
    caller: &<Self::Host as Host>::Caller,
    space: &SpaceId,
  ) -> impl Future<Output = Result<impl Stream<Item = Result<SpaceChange>> + Send + 'static + use<Self>>> + Send;

  /// Creates a group of bots of one space the caller is a member of.
  fn create_group(&self, caller: &<Self::Host as Host>::Caller, request: CreateGroup) -> impl Future<Output = Result<Chat>> + Send;

  /// Adds a bot of the group's space to a group the caller reaches; a bot already in it changes nothing.
  fn join_group(
    &self,
    caller: &<Self::Host as Host>::Caller,
    group: &ThreadId,
    request: JoinGroup,
  ) -> impl Future<Output = Result<Chat>> + Send;

  /// Deletes a group the caller reaches.
  fn delete_group(&self, caller: &<Self::Host as Host>::Caller, group: &ThreadId) -> impl Future<Output = Result<()>> + Send;

  /// Starts the own thread of a bot the host just stored in `space`, in the unit of work that stores it. With `introduce_to`, it also
  /// queues the bot's introduction to that caller when a model is set up for them; with `None`, it starts the thread and queues
  /// nothing.
  fn start_bot(
    &self,
    work: &mut <<Self::Host as Host>::Session as Session>::Work<'_>,
    introduce_to: Option<&<Self::Host as Host>::Caller>,
    bot: &Bot,
    space: &SpaceId,
  ) -> impl Future<Output = Result<()>> + Send;

  /// Ends the threads of a bot the host is about to delete. It must run before the deletion, in the unit of work that deletes the
  /// bot: it locks the bot's threads before the deletion reaches their runs, then deletes the groups the bot's leaving would leave
  /// with fewer than two bots.
  fn end_bot(
    &self,
    work: &mut <<Self::Host as Host>::Session as Session>::Work<'_>,
    bot: &BotId,
  ) -> impl Future<Output = Result<()>> + Send;

  /// Runs due runs on the runtime's workers, and relays the host's signals to the followers of threads and spaces, until the returned
  /// future is dropped. A run cut short by the drop is taken over by a worker once its lease expires.
  fn work(&self) -> impl Future<Output = ()> + Send;
}

/// The routines of a runtime: bots that repeat an instruction on a schedule. A routine's runs are queued like every other run, so
/// the runtime that owns queueing owns routines, their definition included.
pub trait Routines: Runtime {
  /// Creates a routine of a bot of a space the caller is a member of, replying in `thread`: the bot's own, or a group it is in. The
  /// caller becomes its creator, whose models and keys its runs use.
  fn create_routine(
    &self,
    caller: &<Self::Host as Host>::Caller,
    bot: &BotId,
    thread: &ThreadId,
    draft: RoutineDraft,
  ) -> impl Future<Output = Result<Routine>> + Send;

  /// Replaces what a person set on a routine the caller reaches, while it is still at `revision`. Refuses a routine that changed
  /// since as a stale revision.
  fn update_routine(
    &self,
    caller: &<Self::Host as Host>::Caller,
    routine: &RoutineId,
    revision: u64,
    draft: RoutineDraft,
  ) -> impl Future<Output = Result<Routine>> + Send;

  /// Deletes a routine the caller reaches: stops its active run, then deletes it. Its past runs keep their history.
  fn delete_routine(&self, caller: &<Self::Host as Host>::Caller, routine: &RoutineId) -> impl Future<Output = Result<()>> + Send;

  /// The routines of a bot of a space the caller is a member of, oldest first.
  fn routines(&self, caller: &<Self::Host as Host>::Caller, bot: &BotId) -> impl Future<Output = Result<Vec<Routine>>> + Send;

  /// The routine `routine`, when the caller is a member of its space.
  fn routine(&self, caller: &<Self::Host as Host>::Caller, routine: &RoutineId) -> impl Future<Output = Result<Routine>> + Send;

  /// Queues a run of a routine the caller reaches now, as `run`, leaving its next slot alone. Repeating a `run` already queued answers
  /// `false` and queues nothing.
  fn run_routine_now(
    &self,
    caller: &<Self::Host as Host>::Caller,
    routine: &RoutineId,
    run: RunId,
  ) -> impl Future<Output = Result<bool>> + Send;

  /// A page of the runs of a routine the caller reaches, newest first: at most `limit`, those before the run `before` when it is
  /// given.
  fn routine_history(
    &self,
    caller: &<Self::Host as Host>::Caller,
    routine: &RoutineId,
    before: Option<RunId>,
    limit: u32,
  ) -> impl Future<Output = Result<Vec<RoutineRun>>> + Send;
}
