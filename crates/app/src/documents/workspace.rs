//! The `workspace` namespace document (chats, spaces, bots and the rest) and the answers of the bot, routine and space runs
//! endpoints, decoded from the server's JSON.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::transcript::{RunError, RunState};

/// A conversation with one bot, or a group chat of several.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Chat {
  /// The chat's identity; a bot's own chat has the bot's id.
  pub id: String,
  /// One bot, or a group chat's 2–10.
  pub bot_ids: Vec<String>,
  /// The chat's title.
  pub title: String,
  /// The latest line, as the list shows it.
  pub preview: String,
  /// When the latest line was written, as the list shows it.
  pub time: String,
  /// The space it belongs to.
  pub space_id: String,
  /// Kept at the top of the list.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub pinned: Option<bool>,
  /// Has lines the user has not read.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unread: Option<bool>,
  /// Out of the list, in Archived.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub archived: Option<bool>,
  /// The user's section, or none (the Chats group).
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub section_id: Option<String>,
  /// Wake time in ms: out of the list until then, marked woken after until opened.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub snoozed_until: Option<u64>,
  /// The message the chat was marked unread from: a divider shows before it until the chat is opened again.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unread_marker: Option<String>,
}

/// A user-named group of chats in one space's part of the sidebar.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Section {
  /// The section's identity.
  pub id: String,
  /// The space whose sidebar lists it.
  pub space_id: String,
  /// The name the user gave it.
  pub name: String,
}

/// What a person is in a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemberRole {
  /// Owns the space.
  Owner,
  /// Belongs to the space.
  Member,
}

/// A person who belongs to a space.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Member {
  /// The member's identity.
  pub id: String,
  /// Display name.
  pub name: String,
  /// Email address.
  pub email: String,
  /// What the member is in the space.
  pub role: MemberRole,
}

/// A privacy boundary with its own bots, groups and sections; shared once more than one person belongs.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Space {
  /// The space's identity.
  pub id: String,
  /// The organization it belongs to.
  pub organization_id: String,
  /// The space's name.
  pub name: String,
  /// The organization's default space, which cannot be deleted.
  pub is_default: bool,
  /// The revision its next rename carries.
  pub revision: u64,
  /// Everyone who belongs to it.
  pub members: Vec<Member>,
  /// Invite links not used yet.
  pub open_invites: u32,
}

/// What a person is in an organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OrganizationRole {
  /// Owns the organization.
  Owner,
  /// Manages the organization.
  Admin,
  /// Belongs to the organization.
  Member,
  /// Belongs to one or more of its spaces only.
  Guest,
}

/// An organization the user belongs to.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Organization {
  /// The organization's identity.
  pub id: String,
  /// The organization's name.
  pub name: String,
  /// The user's own organization, made at their first sign-in, which cannot be deleted.
  pub is_personal: bool,
  /// The revision its next rename carries.
  pub revision: u64,
  /// Everyone who belongs to it.
  pub member_count: u32,
  /// The signed-in user can rename and delete it.
  pub can_manage: bool,
  /// The signed-in user's role in it.
  pub role: OrganizationRole,
}

/// Where a skill comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkillSource {
  /// Written by the user, editable.
  User,
  /// Installed with a plugin, read-only.
  Plugin,
}

/// A SKILL.md the bots can use; plugin skills are read-only.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Skill {
  /// The skill's identity.
  pub id: String,
  /// The name from the frontmatter.
  pub name: String,
  /// The description from the frontmatter.
  pub description: String,
  /// The whole SKILL.md.
  pub content: String,
  /// Where the skill comes from.
  pub source: SkillSource,
}

/// A file a bot made.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Artifact {
  /// The artifact's identity.
  pub id: String,
  /// The file's name.
  pub name: String,
  /// What the file is.
  pub description: String,
  /// The file's media type.
  pub mime_type: String,
  /// The version shown.
  pub version: u32,
  /// How many versions exist.
  pub version_count: u32,
  /// The bot that made it.
  pub bot_id: String,
  /// When it was made, in ms.
  pub created_at: u64,
  /// The file's text, for previews (markdown, text, html).
  pub content: String,
}

/// A bot's routine as `/api/v1/bots/{id}/routines` and `/api/v1/routines/{id}` answer: an instruction the bot runs on a schedule.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Routine {
  /// The routine's identity.
  pub id: String,
  /// The bot that runs it.
  pub bot_id: String,
  /// The chat its runs reply in: the bot's own, or a group the bot is in.
  pub thread_id: String,
  /// The person who created it, whose models and keys its runs use.
  pub creator_id: String,
  /// Its name.
  pub name: String,
  /// What the bot is told to do on each run.
  pub instruction: String,
  /// When it runs: cron patterns of minute granularity.
  pub crons: Vec<String>,
  /// The IANA time zone its patterns are read in.
  pub timezone: String,
  /// Whether it runs on its schedule.
  pub active: bool,
  /// Its next slot, RFC 3339; absent while it is not active.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub next_run_at: Option<String>,
  /// Its last slot that ran, RFC 3339; absent before its first.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub last_run_at: Option<String>,
  /// How many of its runs failed the same way in a row.
  pub failures: u32,
  /// When it was paused after failing, RFC 3339; absent while it is not paused.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub paused_at: Option<String>,
  /// The revision its next write carries.
  pub revision: u64,
}

/// One run of a routine, as `/api/v1/routines/{id}/runs` answers it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoutineRun {
  /// The run's identity.
  pub id: String,
  /// Where it is now.
  pub status: RunState,
  /// Why it failed, for a failed run.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error: Option<RunError>,
  /// The slot it ran for, RFC 3339; absent for a run started by hand.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub slot_at: Option<String>,
  /// Whether it ran after its slot had passed, as after downtime.
  pub late: bool,
  /// The first message it wrote; absent before it wrote one.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub first_message_id: Option<String>,
}

/// A page a bot keeps up to date.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Page {
  /// The page's identity.
  pub id: String,
  /// The bot that keeps it.
  pub bot_id: String,
  /// The page's title.
  pub title: String,
  /// When it changed last, as the user reads it.
  pub updated: String,
  /// The page's text.
  pub markdown: String,
}

/// What started a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunTrigger {
  /// A person's message.
  User,
  /// A routine's schedule, or a person running it now.
  Routine,
  /// Messages that waited for the run before it to end.
  Resume,
  /// A person's reaction to a message.
  Reaction,
  /// The bot's creation, which introduces it.
  Created,
}

/// A run as `/api/v1/spaces/{id}/runs` lists it for Activity.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunActivity {
  /// The run's identity.
  pub run_id: String,
  /// The bot running it.
  pub bot_id: String,
  /// The bot's name.
  pub bot_name: String,
  /// The group chat it runs in; absent in the bot's own chat.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub group_id: Option<String>,
  /// The group chat's name; absent in the bot's own chat.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub group_name: Option<String>,
  /// The chat it runs in.
  pub thread_id: String,
  /// Where it is now.
  pub status: RunState,
  /// What started it.
  pub trigger: RunTrigger,
  /// What it was asked, on one line; empty for a bot's introduction.
  pub prompt_snippet: String,
  /// When it last changed, RFC 3339: when it settled, for a settled run.
  pub updated_at: String,
}

/// How the app is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
  /// Follows the system.
  System,
  /// Light.
  Light,
  /// Dark.
  Dark,
}

/// How a new bot looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreferredBotStyle {
  /// The original bots.
  Original,
  /// The Pairidaeza bots.
  Pairidaeza,
}

/// The account's preferences beyond appearance: one record so Settings reads and writes them alike.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
  /// How bots look.
  pub bot_style: PreferredBotStyle,
  /// The interface language.
  pub language: String,
  /// The time zone dates show in.
  pub timezone: String,
  /// Enter sends a message; Shift+Enter breaks the line.
  pub send_with_enter: bool,
  /// The composer offers a model picker.
  pub composer_model_picker: bool,
  /// Desktop only: a sound for alerts that need attention.
  pub notification_sounds: bool,
  /// Replies appear as they are written.
  pub stream_replies: bool,
  /// Chats show what tools the bots use.
  pub show_tool_activity: bool,
  /// Chats load images from the web.
  pub load_web_images: bool,
  /// Bots may use the computer.
  pub let_bots_use_computer: bool,
  /// The app updates itself.
  pub auto_update: bool,
}

/// The computer a bot works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BotComputerMode {
  /// The team's shared computer.
  Team,
  /// A computer of its own.
  Dedicated,
}

/// The avatar collection a bot's picture comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BotAvatarSet {
  /// The organic collection.
  Organic,
  /// The Pairidaeza collection.
  Pairidaeza,
}

/// How much a bot's model reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BotThinkingLevel {
  /// No reasoning.
  Off,
  /// Minimal.
  Minimal,
  /// Low.
  Low,
  /// Medium.
  Medium,
  /// High.
  High,
  /// Extra high.
  Xhigh,
  /// Maximum.
  Max,
}

/// Whether a bot's memory is its own or shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BotMemoryScope {
  /// Its own.
  Isolated,
  /// Shared with the others.
  Shared,
}

/// Where a bot's replies go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BotReplyMode {
  /// In the chat.
  Chat,
  /// As separate messages.
  Messages,
}

/// The model a bot uses.
#[derive(Debug, Clone, PartialEq, Eq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BotModel {
  /// The provider's identifier.
  pub provider: String,
  /// The provider's model identifier.
  pub id: String,
}

/// A bot as its endpoints and the workspace document hold it: its identity, its revision and its definition.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bot {
  /// The bot's identity.
  pub id: String,
  /// The space it belongs to.
  pub space_id: String,
  /// The revision its next write carries.
  pub revision: u64,
  /// When it was created.
  pub created_at: String,
  /// When it was last changed.
  pub updated_at: String,
  /// The bot that created it.
  pub parent_bot_id: Option<String>,
  /// The owner's default bot: editable, never deletable.
  pub is_default: bool,
  /// Display name.
  pub name: String,
  /// What the bot is for.
  pub description: String,
  /// The prompt the bot works from.
  pub instructions: String,
  /// Its colour or picture.
  pub color: String,
  /// The avatar collection, if one is chosen.
  pub avatar_set: Option<BotAvatarSet>,
  /// Notify when work finishes.
  pub notify_on_finish: bool,
  /// The computer it works on.
  pub computer_mode: BotComputerMode,
  /// Its model, or the account's default.
  pub model: Option<BotModel>,
  /// How much it reasons, if chosen.
  pub thinking_level: Option<BotThinkingLevel>,
  /// Whether its memory is its own, if chosen.
  pub memory_scope: Option<BotMemoryScope>,
  /// Its voice, if chosen.
  pub voice_id: Option<String>,
  /// Speak replies aloud.
  pub auto_speak: bool,
  /// Join team chat unprompted.
  pub team_chat_ambient_enabled: bool,
  /// The rules it follows in team chat.
  pub team_chat_rules: String,
  /// Talk to bots in other spaces.
  pub cross_space_communication: bool,
  /// Check in daily.
  pub daily_check_ins: bool,
  /// Manage the other bots.
  pub fleet_management: bool,
  /// Where its replies go.
  pub reply_mode: BotReplyMode,
  /// The built-in tools it may not use.
  pub disabled_builtin_tools: Vec<String>,
}

/// The workspace namespace's state.
///
/// The server's document also carries what other namespaces and the session own (`account`, left-over fixture keys); only the
/// fields below are read.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceState {
  /// Every bot, as `/api/v1/bots` holds it; bots are written through their own endpoints.
  pub bots: Vec<Bot>,
  /// Every chat, in the sidebar's order.
  pub chats: Vec<Chat>,
  /// Every page.
  pub pages: Vec<Page>,
  /// Every section.
  pub sections: Vec<Section>,
  /// Every space.
  pub spaces: Vec<Space>,
  /// Every organization.
  pub organizations: Vec<Organization>,
  /// Every skill.
  pub skills: Vec<Skill>,
  /// Every artifact.
  pub artifacts: Vec<Artifact>,
  /// The account's preferences.
  pub preferences: Preferences,
  /// How the app is coloured.
  pub appearance: Appearance,
}

/// The workspace namespace's state at a revision.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceDocument {
  /// The revision of the state.
  pub revision: u64,
  /// The state.
  pub state: WorkspaceState,
}

/// Decodes the workspace namespace's document from the server's JSON.
#[module]
pub struct WorkspaceDecoder;

#[module]
impl WorkspaceDecoder {
  /// Decodes `text` as a workspace document.
  pub fn decode(text: String) -> Result<WorkspaceDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

/// Decodes what the bot and routine endpoints answer with.
#[module]
pub struct BotDecoder;

#[module]
impl BotDecoder {
  /// Decodes `text` as one bot (`/api/v1/bots/{id}`, a created bot).
  pub fn bot(text: String) -> Result<Bot, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Decodes `text` as the list of bots (`/api/v1/bots`).
  pub fn bots(text: String) -> Result<Vec<Bot>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Decodes `text` as one routine (`/api/v1/routines/{id}`, a created or saved routine, the routine a stale save met).
  pub fn routine(text: String) -> Result<Routine, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Decodes `text` as a bot's routines (`/api/v1/bots/{id}/routines`).
  pub fn routines(text: String) -> Result<Vec<Routine>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Decodes `text` as a page of a routine's runs, newest first (`/api/v1/routines/{id}/runs`).
  pub fn routine_runs(text: String) -> Result<Vec<RoutineRun>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

/// Decodes what the space runs endpoint answers with.
#[module]
pub struct ActivityDecoder;

#[module]
impl ActivityDecoder {
  /// Decodes `text` as a space's runs (`/api/v1/spaces/{id}/runs`).
  pub fn runs(text: String) -> Result<Vec<RunActivity>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

/// Decodes what the chat and section endpoints answer with.
#[module]
pub struct ChatDecoder;

#[module]
impl ChatDecoder {
  /// Decodes `text` as one chat (`/api/v1/groups`, a group joined).
  pub fn chat(text: String) -> Result<Chat, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Decodes `text` as the list of chats (`/api/v1/chats`).
  pub fn chats(text: String) -> Result<Vec<Chat>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Decodes `text` as one section (a created or renamed one).
  pub fn section(text: String) -> Result<Section, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Decodes `text` as the list of sections (`/api/v1/sections`).
  pub fn sections(text: String) -> Result<Vec<Section>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

/// A space member as the organization and space endpoints answer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MemberAnswer {
  id: String,
  name: String,
  email: String,
  #[serde(rename = "picture")]
  _picture: Option<String>,
  role: MemberRole,
}

/// A space as the organization and space endpoints answer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SpaceAnswer {
  id: String,
  organization_id: String,
  name: String,
  is_default: bool,
  revision: u64,
  #[serde(rename = "role")]
  _role: MemberRole,
  members: Vec<MemberAnswer>,
}

/// An organization as the organization endpoints answer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OrganizationAnswer {
  id: String,
  name: String,
  is_personal: bool,
  revision: u64,
  member_count: u32,
  role: OrganizationRole,
  spaces: Vec<SpaceAnswer>,
}

impl From<SpaceAnswer> for Space {
  fn from(space: SpaceAnswer) -> Self {
    Self {
      id: space.id,
      organization_id: space.organization_id,
      name: space.name,
      is_default: space.is_default,
      revision: space.revision,
      members: space
        .members
        .into_iter()
        .map(|member| Member {
          id: member.id,
          name: member.name,
          email: member.email,
          role: member.role,
        })
        .collect(),
      // Invites are not stored yet: the bootstrap's workspace document answers 0 too.
      open_invites: 0,
    }
  }
}

impl From<OrganizationAnswer> for Organization {
  fn from(organization: OrganizationAnswer) -> Self {
    Self {
      id: organization.id,
      name: organization.name,
      is_personal: organization.is_personal,
      revision: organization.revision,
      member_count: organization.member_count,
      can_manage: matches!(organization.role, OrganizationRole::Owner | OrganizationRole::Admin),
      role: organization.role,
    }
  }
}

/// Decodes what the organization and space endpoints answer with.
#[module]
pub struct TenancyDecoder;

#[module]
impl TenancyDecoder {
  /// Decodes `text` as one organization (a created or renamed one).
  pub fn organization(text: String) -> Result<Organization, String> {
    serde_json::from_str::<OrganizationAnswer>(&text)
      .map(Organization::from)
      .map_err(|e| e.to_string())
  }

  /// Decodes the organizations returned by `/api/v1/orgs`.
  pub fn organizations(text: String) -> Result<Vec<Organization>, String> {
    serde_json::from_str::<Vec<OrganizationAnswer>>(&text)
      .map(|organizations| organizations.into_iter().map(Organization::from).collect())
      .map_err(|e| e.to_string())
  }

  /// Decodes the spaces nested in the organizations returned by `/api/v1/orgs`.
  pub fn spaces(text: String) -> Result<Vec<Space>, String> {
    serde_json::from_str::<Vec<OrganizationAnswer>>(&text)
      .map(|organizations| {
        organizations
          .into_iter()
          .flat_map(|organization| organization.spaces)
          .map(Space::from)
          .collect()
      })
      .map_err(|e| e.to_string())
  }

  /// Decodes `text` as one space (a created or renamed one).
  pub fn space(text: String) -> Result<Space, String> {
    serde_json::from_str::<SpaceAnswer>(&text)
      .map(Space::from)
      .map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use serde_json::{Value, json};

  use super::*;

  const FIXTURE: &str = include_str!("../../../pairidaezad/fixtures/workspace.json");

  fn bot_json(id: &str) -> Value {
    json!({
      "id": id, "spaceId": "personal", "parentBotId": null, "isDefault": false, "revision": 3,
      "createdAt": "2026-01-01T00:00:00Z", "updatedAt": "2026-01-02T00:00:00Z",
      "name": "Chief of Staff", "description": "", "instructions": "Keep my week on track.", "color": "#F2622A",
      "avatarSet": "organic", "notifyOnFinish": true, "computerMode": "dedicated",
      "model": { "provider": "anthropic", "id": "sonnet" }, "thinkingLevel": "xhigh", "memoryScope": null,
      "voiceId": null, "autoSpeak": false, "teamChatAmbientEnabled": false, "teamChatRules": "",
      "crossSpaceCommunication": true, "dailyCheckIns": true, "fleetManagement": true,
      "replyMode": "messages", "disabledBuiltinTools": ["browser"]
    })
  }

  /// A chat as the API serves it, with the optional fields it has set.
  fn chat_json(id: &str) -> Value {
    json!({
      "id": id, "botIds": [id], "title": "Chief of Staff", "preview": "", "time": "", "spaceId": "personal",
      "pinned": true, "unread": true, "archived": false, "sectionId": "ops", "snoozedUntil": 1800000000000_u64,
      "unreadMarker": "message-1"
    })
  }

  /// The fixture as the server serves it: its own bots and `account` replace the fixture's, and the keys of other namespaces go.
  fn served() -> Value {
    let mut state: Value = serde_json::from_str(FIXTURE).unwrap();
    let object = state.as_object_mut().unwrap();
    object.remove("approvalMode");
    object.remove("defaultModel");
    object.remove("account");
    object.insert("bots".into(), json!([bot_json("chief"), bot_json("inbox")]));
    object.insert("chats".into(), json!([chat_json("chief"), chat_json("inbox")]));
    object.insert(
      "sections".into(),
      json!([{ "id": "ops", "spaceId": "personal", "name": "Operations" }]),
    );
    state
  }

  #[test]
  fn fixture_state_round_trips_without_losing_a_field() {
    let state = served();
    let decoded: WorkspaceState = serde_json::from_value(state.clone()).unwrap();
    assert_eq!(serde_json::to_value(&decoded).unwrap(), state);
  }

  #[test]
  fn document_decodes_through_the_module() {
    let document = WorkspaceDocument {
      revision: 4,
      state: serde_json::from_value(served()).unwrap(),
    };
    let text = serde_json::to_string(&document).unwrap();
    assert_eq!(WorkspaceDecoder::decode(text).unwrap(), document);
  }

  #[test]
  fn document_ignores_the_session_account_the_server_adds() {
    let mut state = served();
    state["account"] = json!({ "name": "Alex", "email": "alex@example.com" });
    let text = json!({ "revision": 1, "state": state }).to_string();
    WorkspaceDecoder::decode(text).unwrap();
  }

  #[test]
  fn bot_endpoints_decode_one_bot_and_a_list() {
    let one = BotDecoder::bot(bot_json("chief").to_string()).unwrap();
    assert_eq!(one.computer_mode, BotComputerMode::Dedicated);
    assert_eq!(one.thinking_level, Some(BotThinkingLevel::Xhigh));
    assert_eq!(one.memory_scope, None);
    let all = BotDecoder::bots(json!([bot_json("chief"), bot_json("inbox")]).to_string()).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0], one);
  }

  #[test]
  fn a_bot_answer_with_an_unknown_choice_is_refused() {
    let mut bot = bot_json("chief");
    bot["computerMode"] = json!("shared");
    BotDecoder::bot(bot.to_string()).unwrap_err();
    let mut bot = bot_json("chief");
    bot["extra"] = json!(1);
    BotDecoder::bot(bot.to_string()).unwrap_err();
  }

  #[test]
  fn a_paused_routine_decodes_without_the_slots_the_api_leaves_out() {
    let wire = json!({
      "id": "r", "botId": "b", "threadId": "b", "creatorId": "u", "name": "Digest", "instruction": "Sum up the day.",
      "crons": ["0 9 * * 1-5"], "timezone": "Europe/Berlin", "active": false, "failures": 0, "revision": 2
    });
    let routines = BotDecoder::routines(json!([wire]).to_string()).unwrap();
    assert_eq!(routines[0].next_run_at, None);
  }

  #[test]
  fn a_routine_history_page_decodes_a_failed_run_with_its_reason() {
    let page = json!([
      { "id": "r2", "status": "completed", "late": false, "firstMessageId": "m1" },
      { "id": "r1", "status": "failed", "slotAt": "2026-12-12T08:00:00Z", "late": true,
        "error": { "summary": "The provider rejected the key.", "kind": "auth", "recovery": "connection", "retryable": false } }
    ]);
    let runs = BotDecoder::routine_runs(page.to_string()).unwrap();
    assert_eq!(
      runs[1].error.as_ref().map(|e| e.summary.as_str()),
      Some("The provider rejected the key.")
    );
  }

  #[test]
  fn chat_endpoints_decode_a_chat_a_list_and_a_section() {
    let wire = json!({
      "id": "c", "botIds": ["c"], "title": "C", "preview": "", "time": "", "spaceId": "p",
      "pinned": false, "unread": false, "archived": false, "sectionId": null, "snoozedUntil": null, "unreadMarker": null
    });
    let chat = ChatDecoder::chat(wire.to_string()).unwrap();
    assert_eq!(
      (
        chat.pinned,
        chat.section_id.as_deref(),
        chat.snoozed_until,
        chat.unread_marker.as_deref()
      ),
      (Some(false), None, None, None)
    );
    let full = ChatDecoder::chat(chat_json("chief").to_string()).unwrap();
    assert_eq!(
      (full.snoozed_until, full.unread_marker.as_deref()),
      (Some(1_800_000_000_000), Some("message-1"))
    );
    assert_eq!(ChatDecoder::chats(json!([wire, chat_json("chief")]).to_string()).unwrap().len(), 2);
    let section = ChatDecoder::section(json!({ "id": "s", "spaceId": "p", "name": "Ops" }).to_string()).unwrap();
    assert_eq!(section.name, "Ops");
    let mut extra = chat_json("chief");
    extra["extra"] = json!(1);
    ChatDecoder::chat(extra.to_string()).unwrap_err();
  }
}
