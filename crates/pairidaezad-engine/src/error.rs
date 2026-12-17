use std::io::Error as IoError;

use bot_runtime::Error as RuntimeError;
use email_kit::{
  message::{MailboxParseError, MessageValidationError},
  transport::TransportError,
};
use getrandom::Error as RandomError;
use jiff::Error as TimeError;
use openidconnect::UserInfoError;
use protocol::{Organization, Routine, Space, StoredBot, ThinkingLevel};
use reqwest::Error as HttpError;
use serde_json::Error as JsonError;
use tokio_postgres::error::SqlState;
use uuid::{Error as UuidError, Uuid};
use validator::ValidationErrors;
use zip::result::ZipError;

/// Application operation failure.
#[derive(Debug, thiserror::Error)]
pub enum Error {
  /// A request breaks a rule its contract declares: a blank or too long field, a malformed identifier.
  #[error("invalid request")]
  Invalid(#[from] ValidationErrors),
  /// The identity provider no longer accepts the access token: revoked, or replaced by a refresh.
  #[error("the identity provider rejected the access token")]
  RejectedToken,
  /// The identity provider's discovery document could not be fetched or read from its issuer.
  #[error("the identity provider's discovery at {issuer} failed")]
  Discovery {
    /// The issuer asked.
    issuer: String,
    /// The request's failure.
    #[source]
    source: HttpError,
  },
  /// The identity provider's discovery document names another issuer than the configured one.
  #[error("the identity provider's discovery names another issuer than {issuer}")]
  IssuerMismatch {
    /// The configured issuer.
    issuer: String,
  },
  /// The identity provider's discovery document names no UserInfo endpoint.
  #[error("the identity provider at {issuer} has no UserInfo endpoint")]
  MissingUserInfo {
    /// The configured issuer.
    issuer: String,
  },
  /// The identity provider's UserInfo endpoint could not be asked.
  #[error("the identity provider's UserInfo request failed")]
  UserInfoRequest(#[source] HttpError),
  /// The identity provider's UserInfo answer is invalid, or belongs to another subject.
  #[error("the identity provider's UserInfo answer is invalid")]
  UserInfo(#[source] UserInfoError<HttpError>),
  /// The identity provider's profile lacks a claim a user needs.
  #[error("the identity provider's profile is missing {claim}")]
  MissingProfile {
    /// The claim.
    claim: &'static str,
  },
  /// Invalid space or parent relationship.
  #[error("invalid space or parent")]
  InvalidRelationship,
  /// The resource does not exist, or the caller cannot see it.
  #[error("not found")]
  NotFound,
  /// The caller can see the resource but their role does not allow the change.
  #[error("not allowed for this role")]
  Forbidden,
  /// An organization's default space cannot be deleted.
  #[error("default space cannot be deleted")]
  DefaultSpace,
  /// A personal organization cannot be deleted.
  #[error("personal organization cannot be deleted")]
  PersonalOrganization,
  /// A different writer renamed this organization.
  #[error("organization revision conflict")]
  OrganizationConflict(Box<Organization>),
  /// A different writer renamed this space.
  #[error("space revision conflict")]
  SpaceConflict(Box<Space>),
  /// The owner's default bot cannot be deleted.
  #[error("default bot cannot be deleted")]
  DefaultBot,
  /// A bot's own chat goes with the bot; only group chats are deleted on their own.
  #[error("a bot's own chat cannot be deleted")]
  BotThread,
  /// A stored thread has no title: its bot is missing or its definition has no name.
  #[error("thread {id} has no title")]
  UntitledThread {
    /// The thread's identifier.
    id: Uuid,
  },
  /// A different writer updated this bot.
  #[error("bot revision conflict")]
  Conflict(Box<StoredBot>),
  /// A different writer updated this routine; it carries the routine as it is now.
  #[error("routine revision conflict")]
  RoutineConflict(Box<Routine>),
  /// A routine's cron patterns or time zone cannot be read.
  #[error("invalid schedule")]
  Schedule(#[source] RuntimeError),
  /// The bot already has as many active routines as a bot may.
  #[error("a bot may have at most {max} active routines")]
  RoutineLimit {
    /// The most active routines a bot may have.
    max: usize,
  },
  /// The person already paired as many devices of this kind as a person may.
  #[error("the device limit is reached")]
  DeviceLimit {
    /// The device is a phone, not a computer.
    phone: bool,
  },
  /// The routine's creator is no longer a member of its space, so it cannot be turned on.
  #[error("the routine's creator is no longer a member of its space")]
  CreatorNotMember,
  /// The address already belongs to a member of the organization.
  #[error("They are already a member")]
  AlreadyMember,
  /// The organization holds as many open invitations as it may.
  #[error("Too many pending invitations; cancel some or wait for them to expire")]
  InvitationLimit,
  /// The invitation is unknown, expired, cancelled or used: one answer for all, so none can be told apart.
  #[error("This invitation is invalid or has expired")]
  InvitationNotFound,
  /// The invitation was sent to another address than the caller's; the answer never names it.
  #[error("Sign in with the email address this invitation was sent to")]
  InvitationEmail,
  /// An address email is sent to does not parse.
  #[error("{email:?} is not an address email can be sent to")]
  EmailRecipient {
    /// The address.
    email: String,
    /// The parse failure.
    #[source]
    source: MailboxParseError,
  },
  /// An email could not be put together from its parts.
  #[error("the email could not be put together")]
  EmailMessage(#[source] MessageValidationError),
  /// The transport did not take an email.
  #[error("the email to {email} was not sent")]
  EmailSend {
    /// The recipient.
    email: String,
    /// The transport's failure.
    #[source]
    source: Box<TransportError>,
  },
  /// An address outside the organization's allowed domains; the invitee never learns which those are.
  #[error("{}", if *.invitee { "Your email domain is not allowed to join this organization" } else { "Only email addresses on this organization's allowed domains can be invited" })]
  DomainNotAllowed {
    /// The invitee is refused, not a manager inviting.
    invitee: bool,
  },
  /// Not a plain domain, or one more than an organization may allow.
  #[error("{}", if *.too_many { "Add at most 20 allowed domains" } else { "Enter a domain such as example.com" })]
  InvalidDomain {
    /// The organization already allows as many domains as it may.
    too_many: bool,
  },
  /// The owner's role never changes, and the owner is never removed.
  #[error("The organization's owner cannot be removed or given another role")]
  OwnerUnchangeable,
  /// A space's owner deletes it instead of leaving, and is never removed from it.
  #[error("The space owner cannot leave or be removed; delete the space instead")]
  SpaceOwner,
  /// A space holds as many open invite links as it may.
  #[error("Too many open invite links; wait for some to be used or expire")]
  SpaceInviteLimit,
  /// A space's policy keeps members who don't own it from creating bots.
  #[error("Only this Space's owner can create bots here")]
  BotCreationLocked,
  /// A space's policy runs every bot on one model.
  #[error("This Space's owner chose the model for every bot")]
  ModelLocked,
  /// The model chosen for every bot is not one the deployment runs for any member.
  #[error("Choose a model everyone in this Space can use")]
  ModelNotLockable,
  /// A model choice names a provider the person has no connection to that serves it.
  #[error("Connect that model provider first")]
  ProviderNotConnected,
  /// A model choice names a connection that does not run its model.
  #[error("That model is not available for this connection")]
  ModelNotOnConnection,
  /// A computer-use model must read images.
  #[error("Choose a model that can see images")]
  ModelWithoutImages,
  /// A model choice names a thinking level its model does not take.
  #[error("Thinking level must be one of: {}", thinking_levels(.allowed))]
  ThinkingLevel {
    /// The levels it takes.
    allowed: Vec<ThinkingLevel>,
  },
  /// A model choice names a model its provider's connection does not offer.
  #[error("Unknown model for that provider")]
  UnknownModel,
  /// A space's own models were saved while the space follows the account's.
  #[error("Turn on model customization for this Space before saving.")]
  ModelCustomizationOff,
  /// A routine names a model provider without a model, or a model without a provider.
  #[error("Model provider and model id must both be set or both cleared")]
  RoutineModelHalf,
  /// A routine names a thinking level without a model.
  #[error("Pick a model for this routine first")]
  RoutineThinkingWithoutModel,
  /// A shared login names a bot that is not in its organization.
  #[error("Choose active agents in this organization")]
  SharedLoginAgents,
  /// The bots allowed to use a shared login changed since the editor read them.
  #[error("Agent access changed. Reopen Manage access and try again.")]
  SharedLoginAccessChanged,
  /// A shared login's site is not an HTTPS site on port 443 without credentials.
  #[error("Enter an HTTPS site without credentials")]
  SharedLoginOrigin,
  /// A run identifier is not a UUID.
  #[error("run identifier {id:?} is not a UUID")]
  InvalidRunId {
    /// The rejected text.
    id: String,
    /// The parse failure.
    #[source]
    source: UuidError,
  },
  /// A run identifier is a UUID of another version than 7.
  #[error("run identifier {id:?} is not a UUIDv7")]
  RunIdVersion {
    /// The rejected text.
    id: String,
  },
  /// A stored membership role this version does not know.
  #[error(transparent)]
  UnknownRole(#[from] protocol::Error),
  /// A stored message role this version does not know.
  #[error("unknown stored message role {role:?}")]
  UnknownMessageRole {
    /// The stored text.
    role: String,
  },
  /// A message identifier or cursor is not a UUIDv7.
  #[error("message identifier is not a UUIDv7")]
  InvalidMessageId(#[source] RuntimeError),
  /// Text that is no UUID was given as a bot, thread, space or person identifier, so nothing has that identifier.
  #[error("no bot, thread, space or person has that identifier")]
  UnknownId(#[source] bot_runtime::Error),
  /// A new message's identifier is more than five minutes from the server's clock.
  #[error("message identifier is too far from the server clock")]
  MessageIdClock,
  /// The identifier belongs to another message: another person's, or one of another thread.
  #[error("message identifier is taken")]
  MessageIdTaken,
  /// The message holds no question, or the question does not offer the action.
  #[error("no question offers that answer")]
  NotAsked,
  /// The question was already answered with another action.
  #[error("the question is already answered")]
  AlreadyAnswered,
  /// Another worker took over the run under a newer fence, so this worker's write was refused.
  #[error("the run's lease was lost")]
  LeaseLost,
  /// No model is set up for the sender: no bot the message reaches resolves a model on one of their connections.
  #[error("Connect a model to start a run.")]
  ModelRequired,
  /// No model adapter serves the provider a connection names.
  #[error("no model adapter serves provider {provider:?}")]
  UnsupportedProvider {
    /// The provider named.
    provider: String,
  },
  /// A connection's provider did not list its models.
  #[error("the provider did not list its models")]
  ModelListing(#[source] RuntimeError),
  /// A new connection was saved without its key.
  #[error("a new connection needs its key")]
  MissingKey,
  /// The connection is signed in to its provider and holds no key for what needs one.
  #[error("the connection holds no key")]
  NoKey,
  /// The space uses the caller's account vault, so its own vault takes no items.
  #[error("the space uses the account's vault")]
  VaultNotInUse,
  /// The vault holds as many items as a vault may.
  #[error("credential limit reached")]
  VaultFull,
  /// The item can't be saved for its site with how it authenticates, or under its name.
  #[error("invalid credential destination")]
  InvalidVaultDestination,
  /// A save would change where a saved item goes or how it authenticates.
  #[error("remove the existing credential before changing its destination")]
  VaultDestinationChanged,
  /// Another command credential is exported as the same variable.
  #[error("command variable already exported by {name}")]
  VaultVariableTaken {
    /// The other item's name.
    name: String,
  },
  /// The item can't be used as asked: a contact takes no policy, only a login asks first or fills on other sites.
  #[error("this item can't be used that way")]
  VaultUnsupportedAccess,
  /// A memory provider's settings or secrets are not what it takes.
  #[error("invalid memory provider settings")]
  InvalidMemorySettings,
  /// A memory document was saved since the revision the save was made from.
  #[error("the memory document changed")]
  MemoryConflict,
  /// The memory index can be edited, never deleted.
  #[error("the memory index cannot be deleted")]
  MemoryIndex,
  /// A provider did not start or finish a sign-in.
  #[error("the provider did not sign the person in")]
  SignIn(#[source] RuntimeError),
  /// The value pasted back from a sign-in page holds no code.
  #[error("the pasted value holds no sign-in code")]
  NoSignInCode,
  /// The value pasted back from a sign-in page names another sign-in's state.
  #[error("the pasted value belongs to another sign-in")]
  SignInState,
  /// The question waits on another person's answer.
  #[error("the question waits on another person")]
  NotYours,
  /// The run cannot be run again: it did not fail, it is not a reply to people, it was already retried, or the chat moved on.
  #[error("the run cannot be retried")]
  NotRetryable,
  /// No voice provider of that id is offered here.
  #[error("unknown voice provider")]
  UnknownVoiceProvider,
  /// The connection form is not one the provider takes: a missing key, a malformed address or model id.
  #[error("{message}")]
  VoiceSetup {
    /// What to fix, as the person reads it.
    message: String,
  },
  /// The person has no connection to the provider the operation needs.
  #[error("connect a voice provider first")]
  VoiceNotConnected,
  /// The provider takes no speech model.
  #[error("this voice provider has no speech model")]
  NoSpeechModel,
  /// Nothing to speak with: no provider connected, or no voice chosen.
  #[error("{}", if *.voice { "Pick a voice in Voice settings." } else { "Add a voice provider key in Voice settings to turn on speaking." })]
  VoiceNotConfigured {
    /// A provider is connected, but no voice is chosen.
    voice: bool,
  },
  /// The provider refused the key, or the account behind it cannot pay for speech; the person fixes it with the provider.
  #[error("{message}")]
  VoiceAccount {
    /// The provider's reason, as the person reads it.
    message: String,
    /// The provider rejected the key itself, rather than the account being out of credit.
    rejected_key: bool,
  },
  /// The provider refused a request it could not serve, such as a voice the model lacks.
  #[error("{message}")]
  VoiceRefused {
    /// The provider's reason, as the person reads it.
    message: String,
  },
  /// The provider failed on its side or did not answer in time.
  #[error("the voice service is not responding")]
  VoiceUnavailable(#[source] Option<HttpError>),
  /// The provider answered with audio or data that cannot be used.
  #[error("{message}")]
  VoiceAnswer {
    /// What was wrong with it.
    message: &'static str,
  },
  /// The server's own speech program failed.
  #[error("macOS speech failed")]
  VoiceSay(#[source] IoError),
  /// A preference names a time zone this server cannot convert dates into.
  #[error("unknown time zone {zone:?}")]
  UnknownTimeZone {
    /// The zone named.
    zone: String,
    /// Why it is unknown.
    #[source]
    source: TimeError,
  },
  /// The system's random number generator failed.
  #[error("no random bytes could be drawn")]
  Random(#[from] RandomError),
  /// An account archive is not a zip, or lacks a file its manifest names.
  #[error("the account archive cannot be read")]
  Archive(#[source] Box<ZipError>),
  /// An account archive's file could not be read or written.
  #[error("the account archive's file cannot be read or written")]
  ArchiveIo(#[source] IoError),
  /// An account archive holds a manifest or record this server cannot read.
  #[error("the account archive holds a malformed record")]
  ArchiveRecord(#[source] JsonError),
  /// An account archive is of another format or version.
  #[error("the account archive is of another format or version")]
  ArchiveFormat,
  /// A stored run failure this version does not know.
  #[error("unknown stored run value")]
  UnknownRunValue(#[source] bot_runtime::Error),
  /// A stored run status this version does not know.
  #[error("unknown stored run status {status:?}")]
  UnknownRunStatus {
    /// The stored text.
    status: String,
  },
  /// A stored run trigger this version does not know.
  #[error("unknown stored run trigger {trigger:?}")]
  UnknownRunTrigger {
    /// The stored text.
    trigger: String,
  },
  /// A connection outside the pool could not be opened.
  #[error(transparent)]
  Storage(#[from] pairidaezad_storage::Error),
  /// A sealed value could not be sealed or opened.
  #[error(transparent)]
  Cipher(#[from] pairidaeza_cipher::Error),
  /// Text could not be analyzed, or a search beacon could not be computed.
  #[error(transparent)]
  Search(#[from] pairidaeza_search::Error),
  /// No PostgreSQL connection could be checked out of the pool.
  #[error(transparent)]
  Pool(#[from] deadpool_postgres::PoolError),
  /// PostgreSQL operation or configuration failure.
  #[error(transparent)]
  Postgres(#[from] tokio_postgres::Error),
  /// Stored JSON is invalid.
  #[error(transparent)]
  Json(#[from] serde_json::Error),
  /// Revision is not representable.
  #[error(transparent)]
  Revision(#[from] std::num::TryFromIntError),
  /// Stored timestamp is outside the supported range.
  #[error(transparent)]
  Timestamp(#[from] jiff::Error),
  /// The bot runtime failed in a way that is not the engine's own failure.
  #[error("the bot runtime failed")]
  Runtime(#[source] RuntimeError),
}

/// Application operation result.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
  /// PostgreSQL refused the unit of work because another transaction changed what its snapshot read: running it again can succeed.
  pub(crate) fn is_serialization_failure(&self) -> bool {
    matches!(self, Self::Postgres(error) if error.code() == Some(&SqlState::T_R_SERIALIZATION_FAILURE))
  }
}

fn thinking_levels(levels: &[ThinkingLevel]) -> String {
  levels
    .iter()
    .map(|level| match level {
      ThinkingLevel::Off => "off",
      ThinkingLevel::Minimal => "minimal",
      ThinkingLevel::Low => "low",
      ThinkingLevel::Medium => "medium",
      ThinkingLevel::High => "high",
      ThinkingLevel::Xhigh => "xhigh",
      ThinkingLevel::Max => "max",
    })
    .collect::<Vec<_>>()
    .join(", ")
}

impl From<ZipError> for Error {
  fn from(error: ZipError) -> Self {
    Self::Archive(Box::new(error))
  }
}

impl From<RuntimeError> for Error {
  fn from(error: RuntimeError) -> Self {
    match error {
      RuntimeError::NotFound => Self::NotFound,
      RuntimeError::Forbidden => Self::Forbidden,
      RuntimeError::ModelRequired => Self::ModelRequired,
      RuntimeError::NotRetryable => Self::NotRetryable,
      RuntimeError::NotYours => Self::NotYours,
      RuntimeError::NotAsked => Self::NotAsked,
      RuntimeError::AlreadyAnswered => Self::AlreadyAnswered,
      RuntimeError::MessageIdClock => Self::MessageIdClock,
      RuntimeError::MessageIdTaken => Self::MessageIdTaken,
      RuntimeError::InvalidRelationship => Self::InvalidRelationship,
      RuntimeError::BotThread => Self::BotThread,
      RuntimeError::LeaseLost => Self::LeaseLost,
      RuntimeError::RoutineLimit { max } => Self::RoutineLimit { max },
      RuntimeError::CreatorNotMember => Self::CreatorNotMember,
      RuntimeError::UnsupportedProvider { provider } => Self::UnsupportedProvider { provider },
      RuntimeError::ModelListing { .. } => Self::ModelListing(error),
      RuntimeError::SignIn { .. } => Self::SignIn(error),
      RuntimeError::NoSignInCode => Self::NoSignInCode,
      RuntimeError::SignInState => Self::SignInState,
      RuntimeError::ScheduleEmpty
      | RuntimeError::ScheduleZone { .. }
      | RuntimeError::ScheduleSeconds { .. }
      | RuntimeError::ScheduleCron { .. }
      | RuntimeError::ScheduleNext { .. }
      | RuntimeError::ScheduleOnceMixed { .. }
      | RuntimeError::ScheduleLocal { .. }
      | RuntimeError::ScheduleOnce
      | RuntimeError::SchedulePassed => Self::Schedule(error),
      RuntimeError::IdSyntax { .. } => Self::UnknownId(error),
      RuntimeError::MessageIdSyntax { .. } | RuntimeError::MessageIdVersion { .. } => Self::InvalidMessageId(error),
      RuntimeError::Host(host) => match host.downcast::<Self>() {
        Ok(own) => *own,
        Err(other) => Self::Runtime(RuntimeError::Host(other)),
      },
      other => Self::Runtime(other),
    }
  }
}
