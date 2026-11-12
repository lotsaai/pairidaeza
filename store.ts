// Workspace state: one replica (api.ts) holds the confirmed document and the pending operations; every write is an operation
// dispatched through it. Each function returns a promise that settles once the server answered.
import { cleanup, effect, setColorScheme, signal } from "nsh";
import { defineNamespace, send } from "./api";
import { type User, sessionUser, signOutSession } from "./auth";
import { type Bot, type BotDefinition, definition, newDefinition, parseBot, parseBots } from "./bots";
import { newId } from "./id";
import { failedOp, onConfirmed, operations, pendingOp, reject, track } from "./ops";

export type { Bot, BotDefinition, ComputerMode } from "./bots";

export interface Chat {
  id: string;
  /** One bot, or a group chat's 2–10. */
  botIds: string[];
  title: string;
  preview: string;
  time: string;
  /** The space it belongs to. */
  spaceId: string;
  pinned?: boolean;
  unread?: boolean;
  archived?: boolean;
  /** The user's section, or none (the Chats group). */
  sectionId?: string | null;
  /** Wake time in ms: out of the list until then, marked woken after until opened. */
  snoozedUntil?: number | null;
}

/** A user-named group of chats in one space's part of the sidebar. */
export interface Section {
  id: string;
  spaceId: string;
  name: string;
}

export interface Member {
  id: string;
  name: string;
  email: string;
  role: "owner" | "member";
}

/** A privacy boundary with its own bots, groups and sections; shared once more than one person belongs. */
export interface Space {
  id: string;
  name: string;
  isDefault: boolean;
  members: Member[];
  /** Invite links not used yet. */
  openInvites: number;
}

export interface Organization {
  id: string;
  name: string;
  /** Everyone who belongs to it. */
  memberCount: number;
  /** The signed-in user can rename and delete it (rakazo's `canManage`). */
  canManage: boolean;
  /** The signed-in user's role in it. */
  role: "owner" | "admin" | "member";
}

/** A SKILL.md the bots can use; plugin skills are read-only. */
export interface Skill {
  id: string;
  name: string;
  description: string;
  content: string;
  source: "user" | "plugin";
}

/** A file a bot made. */
export interface Artifact {
  id: string;
  name: string;
  description: string;
  mimeType: string;
  version: number;
  versionCount: number;
  botId: string;
  /** ms */
  createdAt: number;
  /** The file's text, for previews (markdown, text, html). */
  content: string;
}

/** Group chats hold this many bots. */
export const GROUP_MEMBER_MIN = 2;
export const GROUP_MEMBER_MAX = 10;
export const GROUP_NAME_MAX_LENGTH = 80;
export const SPACE_NAME_MAX_LENGTH = 60;

export interface Routine {
  id: string;
  botId: string;
  name: string;
  instruction: string;
  schedule: string;
  active: boolean;
  runs: string[];
}

export interface Page {
  id: string;
  botId: string;
  title: string;
  updated: string;
  markdown: string;
}

export type RunStatus = "queued" | "running" | "waiting_input" | "waiting_takeover" | "completed" | "failed" | "cancelled";

/** One piece of a bot's work, as Activity lists it. */
export interface Run {
  id: string;
  chatId: string;
  botId: string;
  status: RunStatus;
  summary: string;
  time: string;
  /** Last change, ms: dates filter on it, and queued or waiting work this old counts as stuck. */
  at: number;
}

export type Appearance = "system" | "light" | "dark";

/** The message a reply quotes. */
export interface Reply {
  author: string;
  text: string;
}

/** An answer a bot's card offers. */
export interface AskAction {
  id: string;
  label: string;
}

/** A question with lettered options, an approval to run something, or a proposed change to a bot's instructions. */
export type AskVariant = "options" | "approval" | "instructions";

export type Message = (
  | { id: string; kind: "date"; label: string }
  | { id: string; kind: "user"; text: string; reply?: Reply }
  | { id: string; kind: "bot"; botId: string; markdown: string }
  | { id: string; kind: "tool"; botId: string; label: string }
  | {
      id: string;
      kind: "ask";
      botId: string;
      variant: AskVariant;
      text: string;
      /** The action's details, or the proposed instructions. */
      detail?: string;
      actions: AskAction[];
      /** The chosen action's id, once answered. */
      answer?: string;
    }
) & {
  /** Emoji people reacted with, and how many each. */
  reactions?: Record<string, number>;
};

/** Body colors a new bot can take. */
export const botColors = ["#3EC5A8", "#F5A03C", "#6A6BF5", "#9B5CF6", "#3B82F6", "#F2622A", "#D9508A"];

/** The account's preferences beyond appearance: one record so Settings reads and writes them alike. */
export interface Preferences {
  botStyle: "original" | "pairidaeza";
  language: string;
  timezone: string;
  sendWithEnter: boolean;
  composerModelPicker: boolean;
  /** Desktop only: a sound for alerts that need attention. */
  notificationSounds: boolean;
  streamReplies: boolean;
  showToolActivity: boolean;
  loadWebImages: boolean;
  letBotsUseComputer: boolean;
  autoUpdate: boolean;
}

type WorkspaceState = {
  chats: Chat[];
  routines: Routine[];
  pages: Page[];
  sections: Section[];
  spaces: Space[];
  organizations: Organization[];
  activeOrganizationId: string;
  runs: Run[];
  skills: Skill[];
  artifacts: Artifact[];
  preferences: Preferences;
  appearance: Appearance;
  messages: Record<string, Message[]>;
  /** The message each chat was marked unread from: a divider shows before it until the chat is opened again. */
  unreadMarkers: Record<string, string>;
};

const workspace = defineNamespace<WorkspaceState>("workspace", {
  chats: [],
  routines: [],
  pages: [],
  sections: [],
  spaces: [],
  organizations: [],
  activeOrganizationId: "",
  runs: [],
  skills: [],
  artifacts: [],
  preferences: {
    botStyle: "original",
    language: "",
    timezone: "",
    sendWithEnter: false,
    streamReplies: false,
    composerModelPicker: false,
    notificationSounds: false,
    showToolActivity: false,
    loadWebImages: false,
    letBotsUseComputer: false,
    autoUpdate: false,
  },
  appearance: "system",
  messages: {},
  unreadMarkers: {},
});

/** Where one bot's writes stand: the revision its next PUT carries, whether edits wait to be sent, the loop sending them, a lost race. */
interface BotWrite {
  revision: number;
  pending: boolean;
  /** The loop is running. */
  busy: boolean;
  /** The running loop, or the last one. */
  flush: Promise<void>;
  conflict: boolean;
}
const botWrites = new Map<string, BotWrite>();

// Bot identity and definition are written through /api/v1/bots and only read through bootstrap.
const bots = workspace.hydrated<Bot[]>("bots", [], (value) => {
  const loaded = parseBots(value);
  botWrites.clear();
  return loaded;
});
const chats = workspace.field("chats");
const routines = workspace.field("routines");
const pages = workspace.field("pages");
const sections = workspace.field("sections");
const spaces = workspace.field("spaces");
const organizations = workspace.field("organizations");
const activeOrganizationId = workspace.field("activeOrganizationId");
const runs = workspace.field("runs");
const skills = workspace.field("skills");
const artifacts = workspace.field("artifacts");
const preferences = workspace.field("preferences");
const appearance = workspace.field("appearance");
const messages = workspace.field("messages");
const unreadMarkers = workspace.field("unreadMarkers");

/** A record without `key`; the same record when it has none. */
function without<V>(record: Record<string, V>, key: string): Record<string, V> {
  if (!(key in record)) return record;
  const { [key]: _gone, ...rest } = record;
  return rest;
}

/** The longest delay `setTimeout` takes. */
const MAX_TIMEOUT = 2147483647;

/** Now, as of the last wake: what snoozed and woken read. */
const clock = signal(Date.now());

// The snooze wake timer: one effect sets the clock when the next snooze ends, so the list redraws when a chat wakes.
effect(() => {
  const now = clock();
  const next = Math.min(...chats().flatMap((c) => (c.snoozedUntil != null && c.snoozedUntil > now ? [c.snoozedUntil] : [])));
  if (!Number.isFinite(next)) return;
  const delay = Math.max(0, next - Date.now());
  // A wait longer than a timer takes wakes the effect early, with the clock at the time it is.
  const id = setTimeout(() => clock.set(delay > MAX_TIMEOUT ? Date.now() : Math.max(Date.now(), next)), Math.min(MAX_TIMEOUT, delay));
  cleanup(() => clearTimeout(id));
});

export const currentPreferences = () => preferences();
export function setPreference<K extends keyof Preferences>(key: K, value: Preferences[K]): Promise<void> {
  // Letting bots use the computer grants access: it waits for the server. The other preferences are reversible.
  const grants = key === "letBotsUseComputer";
  return workspace.run({
    kind: "preference.set",
    target: key,
    mode: grants ? "pessimistic" : "optimistic",
    fields: ["preferences"],
    coalesce: grants ? undefined : `preference.set:${key}`,
    apply: (s) => (s.preferences[key] === value ? s : { ...s, preferences: { ...s.preferences, [key]: value } }),
  });
}

export const appVersion = "0.8.0";

export const unreadMarker = (chatId: string) => unreadMarkers()[chatId];

/** Chats not archived (tracked where read). */
export const allChats = () => chats().filter((c) => !c.archived);
export const archivedChats = () => chats().filter((c) => c.archived);

/** Snoozed into the future (tracked where read). */
export const isSnoozed = (chat: Chat) => chat.snoozedUntil != null && chat.snoozedUntil > clock();
/** Back from a snooze, until opened (tracked where read). */
export const hasWoken = (chat: Chat) => chat.snoozedUntil != null && chat.snoozedUntil <= clock();

/** Chats the sidebar lists: not archived, not snoozed (tracked where read). */
export const listedChats = () => allChats().filter((c) => !isSnoozed(c));
export const snoozedChats = () => allChats().filter(isSnoozed);

export const allSections = () => sections();

/** Every run, newest first (tracked where read). */
export const allRuns = () => runs();

/** A chat's newest run, or undefined (tracked where read). */
export const latestRun = (chatId: string) => runs().find((r) => r.chatId === chatId);

export const currentAccount = () => {
  const user = sessionUser();
  return { name: user?.name ?? "", email: user?.email ?? "" };
};
export const currentAppearance = () => appearance();

// The colour scheme follows the appearance, whoever changed it (this device, another one, a refresh).
effect(() => setColorScheme(currentAppearance()));

export const setAppearance = (value: Appearance): Promise<void> =>
  workspace.run({
    kind: "appearance.set",
    mode: "optimistic",
    fields: ["appearance"],
    coalesce: "appearance.set",
    apply: (s) => (s.appearance === value ? s : { ...s, appearance: value }),
  });

/** A chat with `patch` applied. */
const patchChat = (id: string, patch: Partial<Chat>) => (s: WorkspaceState) => ({
  ...s,
  chats: s.chats.map((c) => (c.id === id ? { ...c, ...patch } : c)),
});

/** An optimistic change to one chat; the latest change of one kind to one chat wins. */
const setChat = (kind: string, id: string, patch: Partial<Chat>): Promise<void> =>
  workspace.run({ kind, target: id, mode: "optimistic", fields: ["chats"], coalesce: `${kind}:${id}`, apply: patchChat(id, patch) });

export const setChatPinned = (id: string, pinned: boolean) => setChat("chat.pin", id, { pinned });
export const setChatUnread = (id: string, unread: boolean) => setChat("chat.unread", id, { unread });
export const setChatArchived = (id: string, archived: boolean) => setChat("chat.archive", id, { archived, pinned: false });
export const setChatSection = (id: string, sectionId: string | null) => setChat("chat.section", id, { sectionId, pinned: false });

/** Opening a chat reads it and ends a finished snooze. */
export function markOpened(id: string): Promise<void> {
  const chat = chatById(id);
  // Nothing changes: no write, so the sidebar does not regroup.
  if (!chat || (!chat.unread && !hasWoken(chat) && unreadMarkers()[id] === undefined)) return Promise.resolve();
  const now = Date.now();
  return workspace.run({
    kind: "chat.open",
    target: id,
    mode: "optimistic",
    fields: ["chats", "unreadMarkers"],
    apply: (s) => ({
      ...s,
      chats: s.chats.map((c) =>
        c.id === id ? { ...c, unread: false, snoozedUntil: c.snoozedUntil != null && c.snoozedUntil <= now ? null : c.snoozedUntil } : c,
      ),
      unreadMarkers: without(s.unreadMarkers, id),
    }),
  });
}

/** Marks a chat unread from one message on: the sidebar shows it unread and a divider shows before the message. */
export const markMessageUnread = (chatId: string, messageId: string): Promise<void> =>
  workspace.run({
    kind: "message.markUnread",
    target: messageId,
    mode: "optimistic",
    fields: ["chats", "unreadMarkers"],
    apply: (s) => ({ ...patchChat(chatId, { unread: true })(s), unreadMarkers: { ...s.unreadMarkers, [chatId]: messageId } }),
  });

/** Snoozes a chat until `until` (ms), or wakes it with null; the list redraws when it wakes. */
export const snoozeChat = (id: string, until: number | null) => setChat("chat.snooze", id, { snoozedUntil: until, pinned: false });

/** Adds a section at the end of a space's sections (and moves `chatId` into it); resolves with it once saved. */
export function createSection(name: string, options: { spaceId?: string; chatId?: string } = {}): Promise<Section> {
  const section: Section = { id: newId(), spaceId: options.spaceId ?? currentSpaceId(), name: name.trim() };
  const { chatId } = options;
  return workspace.run({
    kind: "section.create",
    target: section.spaceId,
    mode: "pessimistic",
    fields: ["sections", "chats"],
    result: section,
    apply: (s) => {
      const added = s.sections.some((x) => x.id === section.id) ? s : { ...s, sections: [...s.sections, section] };
      return chatId ? patchChat(chatId, { sectionId: section.id, pinned: false })(added) : added;
    },
  });
}

/** Moves `sourceId` to `targetId`'s place in the order (array order is the sidebar order). */
export const reorderChat = (sourceId: string, targetId: string): Promise<void> =>
  workspace.run({
    kind: "chat.reorder",
    target: sourceId,
    mode: "optimistic",
    fields: ["chats"],
    apply: (s) => {
      const from = s.chats.findIndex((c) => c.id === sourceId);
      const to = s.chats.findIndex((c) => c.id === targetId);
      if (from < 0 || to < 0 || from === to) return s;
      const next = [...s.chats];
      const [moved] = next.splice(from, 1);
      next.splice(to, 0, moved);
      return { ...s, chats: next };
    },
  });

// Spaces

/** The space new bots, groups and sections go into: the one the user chose, while it exists. */
const currentSpace = signal("personal");
export const currentSpaceId = () => (spaceById(currentSpace()) ? currentSpace() : "personal");
export const allSpaces = () => spaces();
export const spaceById = (id: string) => spaces().find((s) => s.id === id);
/** More than one person belongs. */
export const isShared = (space: Space) => space.members.length > 1;
export const setCurrentSpace = (id: string) => currentSpace.set(id);
/** Bots whose own chat is in `spaceId`, not archived (tracked where read). */
export const botsInSpace = (spaceId: string) =>
  bots().filter((b) => chats().some((c) => c.id === b.id && c.spaceId === spaceId && !c.archived));

/** Creates a private space with only the user in it; resolves with it once saved. */
export function createSpace(name: string): Promise<Space> {
  const space: Space = {
    id: newId(),
    name: name.trim(),
    isDefault: false,
    members: [{ id: sessionUser()?.id ?? "", ...currentAccount(), role: "owner" }],
    openInvites: 0,
  };
  return workspace.run({
    kind: "space.create",
    mode: "pessimistic",
    fields: ["spaces"],
    result: space,
    apply: (s) => (s.spaces.some((x) => x.id === space.id) ? s : { ...s, spaces: [...s.spaces, space] }),
  });
}

export const renameSpace = (id: string, name: string): Promise<void> =>
  workspace.run({
    kind: "space.rename",
    target: id,
    mode: "optimistic",
    fields: ["spaces"],
    coalesce: `space.rename:${id}`,
    apply: (s) => ({ ...s, spaces: s.spaces.map((x) => (x.id === id ? { ...x, name: name.trim() } : x)) }),
  });

/** Deletes a space and everything in it; the default space can't be deleted. */
export function deleteSpace(id: string): Promise<void> {
  if (spaceById(id)?.isDefault) return Promise.resolve();
  return workspace.run({
    kind: "space.delete",
    target: id,
    mode: "pessimistic",
    fields: ["spaces", "sections", "chats", "runs"],
    apply: (s) => {
      const gone = new Set(s.chats.filter((c) => c.spaceId === id).map((c) => c.id));
      return {
        ...s,
        spaces: s.spaces.filter((x) => x.id !== id),
        sections: s.sections.filter((x) => x.spaceId !== id),
        chats: s.chats.filter((c) => !gone.has(c.id)),
        runs: s.runs.filter((r) => !gone.has(r.chatId)),
      };
    },
  });
}

/** A new invite link to a space (a placeholder URL: no backend yet); resolves with the link once saved. */
export const createInvite = (spaceId: string): Promise<string> =>
  workspace.run({
    kind: "space.invite",
    target: spaceId,
    mode: "pessimistic",
    fields: ["spaces"],
    result: `https://pairidaeza.example/invite/${spaceId}-${newId()}`,
    apply: (s) => ({ ...s, spaces: s.spaces.map((x) => (x.id === spaceId ? { ...x, openInvites: x.openInvites + 1 } : x)) }),
  });

export const cancelInvites = (spaceId: string): Promise<void> =>
  workspace.run({
    kind: "space.cancelInvites",
    target: spaceId,
    mode: "pessimistic",
    fields: ["spaces"],
    apply: (s) => ({ ...s, spaces: s.spaces.map((x) => (x.id === spaceId ? { ...x, openInvites: 0 } : x)) }),
  });

export const removeMember = (spaceId: string, memberId: string): Promise<void> =>
  workspace.run({
    kind: "space.removeMember",
    target: `${spaceId}:${memberId}`,
    mode: "pessimistic",
    fields: ["spaces"],
    apply: (s) => ({
      ...s,
      spaces: s.spaces.map((x) => (x.id === spaceId ? { ...x, members: x.members.filter((m) => m.id !== memberId) } : x)),
    }),
  });

/** The user leaves a space: it leaves their sidebar. */
export const leaveSpace = (spaceId: string): Promise<void> =>
  workspace.run({
    kind: "space.leave",
    target: spaceId,
    mode: "pessimistic",
    fields: ["spaces", "chats"],
    apply: (s) => {
      const gone = new Set(s.chats.filter((c) => c.spaceId === spaceId).map((c) => c.id));
      return { ...s, spaces: s.spaces.filter((x) => x.id !== spaceId), chats: s.chats.filter((c) => !gone.has(c.id)) };
    },
  });

// Group chats

/** Creates a group chat of 2–10 bots at the top of the list; resolves with it once saved. */
export function createGroup(name: string, botIds: string[]): Promise<Chat> {
  const chat: Chat = {
    id: newId(),
    botIds: [...new Set(botIds)].slice(0, GROUP_MEMBER_MAX),
    title: name.trim(),
    preview: "",
    time: "Now",
    spaceId: currentSpaceId(),
  };
  return workspace.run({
    kind: "group.create",
    target: chat.spaceId,
    mode: "pessimistic",
    fields: ["chats"],
    result: chat,
    apply: (s) => (s.chats.some((c) => c.id === chat.id) ? s : { ...s, chats: [chat, ...s.chats] }),
  });
}

/** Adds a bot to a group chat, up to the limit; a bot already in it changes nothing. */
export const joinGroup = (groupId: string, botId: string): Promise<void> =>
  workspace.run({
    kind: "group.join",
    target: groupId,
    mode: "pessimistic",
    fields: ["chats"],
    apply: (s) => ({
      ...s,
      chats: s.chats.map((c) =>
        c.id === groupId && !c.botIds.includes(botId) && c.botIds.length < GROUP_MEMBER_MAX ? { ...c, botIds: [...c.botIds, botId] } : c,
      ),
    }),
  });

// Skills

export const allSkills = () => skills();

const NEW_SKILL_TEMPLATE =
  "---\nname: new-skill\ndescription: What this skill does and when to use it.\n---\n\n# New skill\n\nSteps the bot follows.\n";

/** A SKILL.md frontmatter field, or "". */
function frontmatter(content: string, field: string) {
  return content.match(new RegExp(`^${field}:\\s*(.+)$`, "m"))?.[1].trim() ?? "";
}

/** Adds a skill from the template; resolves with it once saved. */
export function createSkill(): Promise<Skill> {
  const skill: Skill = {
    id: newId(),
    name: "new-skill",
    description: frontmatter(NEW_SKILL_TEMPLATE, "description"),
    content: NEW_SKILL_TEMPLATE,
    source: "user",
  };
  return workspace.run({
    kind: "skill.create",
    mode: "pessimistic",
    fields: ["skills"],
    result: skill,
    apply: (s) => (s.skills.some((k) => k.id === skill.id) ? s : { ...s, skills: [...s.skills, skill] }),
  });
}

/** Saves a user skill's SKILL.md; its name and description come from the frontmatter. */
export const saveSkill = (id: string, content: string): Promise<void> =>
  workspace.run({
    kind: "skill.save",
    target: id,
    mode: "pessimistic",
    fields: ["skills"],
    apply: (s) => ({
      ...s,
      skills: s.skills.map((k) =>
        k.id === id && k.source === "user"
          ? { ...k, content, name: frontmatter(content, "name") || k.name, description: frontmatter(content, "description") }
          : k,
      ),
    }),
  });

export const deleteSkill = (id: string): Promise<void> =>
  workspace.run({
    kind: "skill.delete",
    target: id,
    mode: "pessimistic",
    fields: ["skills"],
    apply: (s) => ({ ...s, skills: s.skills.filter((k) => k.id !== id || k.source !== "user") }),
  });

// Artifacts

/** Newest first (tracked where read). */
export const allArtifacts = () => [...artifacts()].sort((a, b) => b.createdAt - a.createdAt);
export const artifactById = (id: string) => artifacts().find((a) => a.id === id);
export const deleteArtifact = (id: string): Promise<void> =>
  workspace.run({
    kind: "artifact.delete",
    target: id,
    mode: "pessimistic",
    fields: ["artifacts"],
    apply: (s) => ({ ...s, artifacts: s.artifacts.filter((a) => a.id !== id) }),
  });

// Account

export const allOrganizations = () => organizations();
export const activeOrganization = () => activeOrganizationId();
export const switchOrganization = (id: string): Promise<void> =>
  workspace.run({
    kind: "organization.switch",
    target: id,
    mode: "optimistic",
    fields: ["activeOrganizationId"],
    coalesce: "organization.switch",
    apply: (s) => (s.activeOrganizationId === id ? s : { ...s, activeOrganizationId: id }),
  });
export const renameOrganization = (id: string, name: string): Promise<void> =>
  workspace.run({
    kind: "organization.rename",
    target: id,
    mode: "optimistic",
    fields: ["organizations"],
    coalesce: `organization.rename:${id}`,
    apply: (s) => ({ ...s, organizations: s.organizations.map((o) => (o.id === id ? { ...o, name: name.trim() } : o)) }),
  });
/** Deletes an organization other than the last; the active one moves to the first left. */
export function deleteOrganization(id: string): Promise<void> {
  if (organizations().length < 2) return Promise.resolve();
  return workspace.run({
    kind: "organization.delete",
    target: id,
    mode: "pessimistic",
    fields: ["organizations", "activeOrganizationId"],
    apply: (s) => {
      const left = s.organizations.filter((o) => o.id !== id);
      return {
        ...s,
        organizations: left,
        activeOrganizationId: s.activeOrganizationId === id ? (left[0]?.id ?? "") : s.activeOrganizationId,
      };
    },
  });
}

/** The user's invite link: a friend who signs up with it gets a longer trial (placeholder URL). */
export const referral = { url: "https://pairidaeza.example/sign-up?ref=ALEX42", trialWeeks: 2 };
export const mobileAppUrls = {
  ios: "https://apps.apple.com/app/pairidaeza/id0000000000",
  android: "https://play.google.com/store/apps/details?id=com.example.pairidaeza",
};
export const docsUrl = "https://pairidaeza.example/docs";

/** Ends the session; it is in the ledger as `session.signOut` while it runs, and fails there when it cannot. */
export const signOut = (): Promise<void> => track({ kind: "session.signOut" }, signOutSession);

export const renameSection = (id: string, name: string): Promise<void> =>
  workspace.run({
    kind: "section.rename",
    target: id,
    mode: "pessimistic",
    fields: ["sections"],
    apply: (s) => ({ ...s, sections: s.sections.map((x) => (x.id === id ? { ...x, name: name.trim() } : x)) }),
  });

/** Removes a section; its chats return to Chats. */
export const deleteSection = (id: string): Promise<void> =>
  workspace.run({
    kind: "section.delete",
    target: id,
    mode: "pessimistic",
    fields: ["sections", "chats"],
    apply: (s) => ({
      ...s,
      sections: s.sections.filter((x) => x.id !== id),
      chats: s.chats.map((c) => (c.sectionId === id ? { ...c, sectionId: null } : c)),
    }),
  });

/** Empties a chat's transcript; the bot and its settings stay. */
export const clearHistory = (id: string): Promise<void> =>
  workspace.run({
    kind: "chat.clearHistory",
    target: id,
    mode: "pessimistic",
    fields: ["messages", "chats"],
    apply: (s) => ({ ...patchChat(id, { preview: "" })(s), messages: { ...s.messages, [id]: [] } }),
  });

/** Deletes a group chat; a bot's own chat goes with its bot (`deleteBot`). */
export const deleteChat = (id: string): Promise<void> =>
  workspace.run({
    kind: "chat.delete",
    target: id,
    mode: "pessimistic",
    fields: ["chats", "runs"],
    apply: (s) => ({
      ...s,
      chats: s.chats.filter((c) => c.id !== id),
      runs: s.runs.filter((r) => r.chatId !== id),
    }),
  });

/** One chat, or undefined (tracked where read). */
export const chatById = (id: string) => chats().find((chat) => chat.id === id);

/** One bot, or undefined (tracked where read). */
export const botById = (id: string) => bots().find((b) => b.id === id);

/** A chat's bots, in the chat's order (tracked where read). */
export const botsOfChat = (chatId: string) =>
  (chatById(chatId)?.botIds ?? []).map((id) => botById(id)).filter((b): b is Bot => b !== undefined);

/** A chat's transcript, oldest first (tracked where read). */
export const messagesFor = (chatId: string) => messages()[chatId] ?? [];

/** A bot's routines (tracked where read). */
export const routinesOf = (botId: string) => routines().filter((r) => r.botId === botId);

/** One routine, or undefined (tracked where read). */
export const routineById = (id: string) => routines().find((r) => r.id === id);

/** A bot's pages (tracked where read). */
export const pagesOf = (botId: string) => pages().filter((p) => p.botId === botId);

/** Every bot (tracked where read). */
export const allBots = () => bots();

/** Every page (tracked where read). */
export const allPages = () => pages();

/** Creates a bot on its own endpoint, then its chat with the first greeting; resolves with the bot once both are saved. */
export function createBot(spec: { name: string; color: string; instructions?: string }): Promise<Bot> {
  const name = spec.name.trim();
  const spaceId = currentSpaceId();
  const owner = sessionUser();
  if (!owner) return reject({ kind: "bot.create" }, "signed-out");
  return track({ kind: "bot.create" }, async () => {
    const response = await send("/api/v1/bots", "POST", {
      spaceId,
      definition: newDefinition(name, spec.color, spec.instructions ?? ""),
    });
    if (!response.ok) throw new Error(`Creating bot failed (HTTP ${response.status})`);
    const created = parseBot(await response.json());
    if (sessionUser() !== owner) throw new Error("Session changed while creating bot. Reload the workspace.");
    bots.update((all) => (all.some((b) => b.id === created.id) ? all : [...all, created]));
    const chat: Chat = { id: created.id, botIds: [created.id], title: created.name, preview: "New bot", time: "Now", spaceId };
    const greeting: Message = {
      id: newId(),
      kind: "bot",
      botId: created.id,
      markdown: `hi, I'm ${created.name}. tell me what you'd like me to take on.`,
    };
    await workspace.run({
      kind: "bot.chat",
      target: created.id,
      mode: "pessimistic",
      fields: ["chats", "messages"],
      apply: (s) =>
        s.chats.some((c) => c.id === chat.id)
          ? s
          : { ...s, chats: [chat, ...s.chats], messages: { ...s.messages, [created.id]: [greeting] } },
    });
    return created;
  });
}

/** Writes one bot's edits to its endpoint: one PUT in flight, the edits made meanwhile ride the next one. */
async function drainBot(id: string, write: BotWrite): Promise<void> {
  const owner = sessionUser();
  try {
    await writeBot(id, write, owner);
  } finally {
    write.busy = false;
  }
}

function startBotWrite(id: string, write: BotWrite): Promise<void> {
  if (!write.busy) {
    write.busy = true;
    write.flush = drainBot(id, write);
  }
  return write.flush;
}

async function writeBot(id: string, write: BotWrite, owner: User | null): Promise<void> {
  while (owner && sessionUser() === owner && botWrites.get(id) === write && write.pending && !write.conflict) {
    const current = botById(id);
    if (!current) return;
    write.pending = false;
    let outcome: "saved" | "conflict" | "stale";
    try {
      outcome = await track({ kind: "bot.update", target: id, retry: () => startBotWrite(id, write) }, async () => {
        const response = await send(`/api/v1/bots/${encodeURIComponent(id)}`, "PUT", {
          revision: write.revision,
          definition: definition(current),
        });
        if (sessionUser() !== owner || botWrites.get(id) !== write) return "stale";
        if (response.status === 409) return "conflict";
        if (!response.ok) throw new Error(`Saving bot failed (HTTP ${response.status})`);
        const saved = parseBot(await response.json());
        if (sessionUser() !== owner || botWrites.get(id) !== write) return "stale";
        write.revision = saved.revision;
        bots.update((all) =>
          all.map((b) => (b.id === id ? (write.pending ? { ...b, revision: saved.revision, updatedAt: saved.updatedAt } : saved) : b)),
        );
        return "saved";
      });
    } catch (error) {
      // The edits stay on screen and unsaved; the next edit sends them again.
      write.pending = true;
      throw error;
    }
    if (outcome === "stale") return;
    if (outcome === "conflict") {
      // The server holds another version: the edits stay on screen until a reload shows it.
      write.pending = true;
      write.conflict = true;
      await reject({ kind: "bot.update", target: id }, "conflict");
    }
  }
}

/** Changes a bot's definition: it shows at once and is saved to the bot's endpoint; a renamed bot renames its own chat too. */
export function updateBot(id: string, patch: Partial<BotDefinition>): Promise<void> {
  const current = botById(id);
  if (!current) return Promise.resolve();
  let write = botWrites.get(id);
  if (!write) {
    write = { revision: current.revision, pending: false, busy: false, flush: Promise.resolve(), conflict: false };
    botWrites.set(id, write);
  }
  const target = write;
  target.pending = true;
  bots.update((all) => all.map((b) => (b.id === id ? { ...b, ...patch } : b)));
  const saved: Promise<unknown>[] = [startBotWrite(id, target)];
  const title = patch.name;
  if (title) {
    saved.push(
      workspace.run({
        kind: "bot.chat.rename",
        target: id,
        mode: "optimistic",
        fields: ["chats"],
        coalesce: `bot.update:${id}:name`,
        apply: (s) => ({ ...s, chats: s.chats.map((c) => (c.id === id ? { ...c, title } : c)) }),
      }),
    );
  }
  const done = Promise.all(saved).then(() => {});
  done.catch(() => {});
  return done;
}

/** Deletes a bot on its endpoint, then what belongs to it: its own chat, messages, runs, routines, pages and files. Groups lose it;
 * one left under two bots goes. Bots it created stay. The default bot cannot be deleted. */
export function deleteBot(id: string): Promise<void> {
  const bot = botById(id);
  if (!bot || bot.isDefault) return reject({ kind: "bot.delete", target: id }, "rejected");
  const owner = sessionUser();
  if (!owner) return reject({ kind: "bot.delete", target: id }, "signed-out");
  return track({ kind: "bot.delete", target: id }, async () => {
    const response = await send(`/api/v1/bots/${encodeURIComponent(id)}`, "DELETE");
    if (!response.ok && response.status !== 404) throw new Error(`Deleting bot failed (HTTP ${response.status})`);
    if (sessionUser() !== owner) throw new Error("Session changed while deleting bot. Reload the workspace.");
    botWrites.delete(id);
    bots.update((all) => all.filter((b) => b.id !== id));
    await workspace.run({
      kind: "bot.delete.cleanup",
      target: id,
      mode: "pessimistic",
      fields: ["chats", "messages", "runs", "routines", "pages", "artifacts"],
      apply: (s) => {
        const kept = s.chats.flatMap((c) => {
          if (c.id === id) return [];
          if (!c.botIds.includes(id)) return [c];
          const botIds = c.botIds.filter((b) => b !== id);
          return botIds.length >= GROUP_MEMBER_MIN ? [{ ...c, botIds }] : [];
        });
        const gone = new Set(s.chats.filter((c) => !kept.some((k) => k.id === c.id)).map((c) => c.id));
        return {
          ...s,
          chats: kept,
          messages: Object.fromEntries(Object.entries(s.messages).filter(([chatId]) => !gone.has(chatId))),
          runs: s.runs.filter((r) => r.botId !== id && !gone.has(r.chatId)),
          routines: s.routines.filter((r) => r.botId !== id),
          pages: s.pages.filter((p) => p.botId !== id),
          artifacts: s.artifacts.filter((a) => a.botId !== id),
        };
      },
    });
  });
}

/** Changes a routine. The latest change of the same fields wins. */
export const updateRoutine = (id: string, patch: Partial<Omit<Routine, "id" | "botId">>): Promise<void> =>
  workspace.run({
    kind: "routine.update",
    target: id,
    mode: "optimistic",
    fields: ["routines"],
    coalesce: `routine.update:${id}:${Object.keys(patch).sort().join(",")}`,
    apply: (s) => ({ ...s, routines: s.routines.map((r) => (r.id === id ? { ...r, ...patch } : r)) }),
  });

/** Adds a paused routine to a bot; resolves with it once saved. */
export function addRoutine(botId: string): Promise<Routine> {
  const routine: Routine = {
    id: newId(),
    botId,
    name: "New routine",
    instruction: "",
    schedule: "Weekdays at 9:00 AM",
    active: false,
    runs: [],
  };
  return workspace.run({
    kind: "routine.add",
    target: botId,
    mode: "pessimistic",
    fields: ["routines"],
    result: routine,
    apply: (s) => (s.routines.some((r) => r.id === routine.id) ? s : { ...s, routines: [...s.routines, routine] }),
  });
}

/** Removes a routine. */
export const removeRoutine = (id: string): Promise<void> =>
  workspace.run({
    kind: "routine.remove",
    target: id,
    mode: "pessimistic",
    fields: ["routines"],
    apply: (s) => ({ ...s, routines: s.routines.filter((r) => r.id !== id) }),
  });

/** Runs a routine now: the run is logged and its bot reports in its chat. */
export function runRoutine(id: string): Promise<void> {
  if (!routineById(id)) return Promise.resolve();
  const reportId = newId();
  return workspace.run({
    kind: "routine.run",
    target: id,
    mode: "pessimistic",
    fields: ["routines", "messages"],
    apply: (s) => {
      const routine = s.routines.find((r) => r.id === id);
      if (!routine) return s;
      const report: Message = {
        id: reportId,
        kind: "bot",
        botId: routine.botId,
        markdown: `ran **${routine.name}**. results are in the thread notes.`,
      };
      return {
        ...s,
        routines: s.routines.map((r) => (r.id === id ? { ...r, runs: ["Just now", ...r.runs] } : r)),
        messages: { ...s.messages, [routine.botId]: [...(s.messages[routine.botId] ?? []), report] },
      };
    },
  });
}

/** What a `message.send` record keeps, so a failed message stays on screen with its text. */
interface SendPayload {
  chatId: string;
  message: Message;
}

/**
 * Sends a message, quoting `reply` when given; resolves with it once saved. It shows at once ("sending" until then) and a failed
 * one stays in `transcriptOf` with Retry. A blank message sends nothing and resolves with nothing.
 */
export function sendMessage(chatId: string, text: string, reply?: Reply): Promise<Message | undefined> {
  const trimmed = text.trim();
  if (!trimmed || !chatById(chatId)) return Promise.resolve(undefined);
  const message: Message = { id: newId(), kind: "user", text: trimmed, reply };
  const payload: SendPayload = { chatId, message };
  return workspace.run<Message | undefined>({
    kind: "message.send",
    target: message.id,
    mode: "optimistic",
    retryable: true,
    fields: ["messages"],
    result: message,
    payload,
    // Appends when absent, so a retry after a lost answer adds nothing twice.
    apply: (s) =>
      s.messages[chatId]?.some((m) => m.id === message.id)
        ? s
        : { ...s, messages: { ...s.messages, [chatId]: [...(s.messages[chatId] ?? []), message] } },
  });
}

/** Where a message is: on its way, saved, or not sent (tracked where read). */
export const deliveryOf = (messageId: string): "sending" | "sent" | "failed" =>
  pendingOp({ kind: "message.send", target: messageId })
    ? "sending"
    : failedOp({ kind: "message.send", target: messageId })
      ? "failed"
      : "sent";

/** A chat's transcript with the messages that were not sent after it: the only place a rolled-back operation stays on screen (tracked where read). */
export const transcriptOf = (chatId: string): Message[] => {
  const unsent = operations().flatMap((r) =>
    r.kind === "message.send" && r.status === "failed" && (r.payload as SendPayload).chatId === chatId
      ? [(r.payload as SendPayload).message]
      : [],
  );
  return unsent.length > 0 ? [...messagesFor(chatId), ...unsent] : messagesFor(chatId);
};

// The fake responder stands in for the server writing a bot's reply: it answers a confirmed message after a moment, through the same path.
onConfirmed<Message>("store", "message.send", (message, record) => {
  const { chatId } = record.payload as SendPayload;
  setTimeout(() => {
    const botId = chatById(chatId)?.botIds[0];
    if (!botId) return;
    const reply: Message = { id: newId(), kind: "bot", botId, markdown: "on it. I'll report back here when it's done." };
    void workspace.run({
      kind: "message.reply",
      target: message.id,
      mode: "pessimistic",
      fields: ["messages"],
      apply: (s) =>
        s.messages[chatId]?.some((m) => m.id === reply.id)
          ? s
          : { ...s, messages: { ...s.messages, [chatId]: [...(s.messages[chatId] ?? []), reply] } },
    });
  }, 600);
});

/** Answers a pending card; answered cards stay as they are. An applied instructions card changes its bot's instructions (`instructions` when the user edited them first). */
export function answerAsk(chatId: string, messageId: string, answer: string, instructions?: string): Promise<void> {
  const card = messagesFor(chatId).find((m) => m.id === messageId);
  if (card?.kind !== "ask" || card.answer !== undefined) return Promise.resolve();
  const answered = workspace.run({
    kind: "ask.answer",
    // Which answer is on its way: the card spins that button and disables the others.
    payload: { answer },
    target: messageId,
    mode: "pessimistic",
    fields: ["messages"],
    apply: (s) => {
      const open = s.messages[chatId]?.find((m) => m.id === messageId);
      if (open?.kind !== "ask" || open.answer !== undefined) return s;
      return { ...s, messages: { ...s.messages, [chatId]: s.messages[chatId].map((m) => (m.id === messageId ? { ...m, answer } : m)) } };
    },
  });
  // An applied instructions card changes its bot's instructions through the bot's own endpoint, once the answer is saved.
  if (card.variant !== "instructions" || answer !== "allow") return answered;
  return answered.then(() => updateBot(card.botId, { instructions: instructions ?? card.detail ?? "" }));
}

/** Adds one reaction to a message. */
export const reactToMessage = (chatId: string, messageId: string, emoji: string): Promise<void> =>
  workspace.run({
    kind: "message.react",
    target: messageId,
    mode: "optimistic",
    fields: ["messages"],
    apply: (s) => ({
      ...s,
      messages: {
        ...s.messages,
        [chatId]: (s.messages[chatId] ?? []).map((m) =>
          m.id === messageId ? { ...m, reactions: { ...m.reactions, [emoji]: (m.reactions?.[emoji] ?? 0) + 1 } } : m,
        ),
      },
    }),
  });
