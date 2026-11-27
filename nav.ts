// Navigation and surface state: one stack records what is open on every width; the wide layout derives from it.
import { batch, computed, effect, LayoutAnimation, reduceMotion, type Signal, signal, Storage, untracked, windowSize } from "nsh";
import { createNavStack } from "nsh/base";
import { sessionUser } from "./auth";
import { onConfirmed } from "./ops";
import {
  type Bot,
  botById,
  botsOfChat,
  type Chat,
  chatById,
  listedChats,
  markOpened,
  type Routine,
  routineById,
  type Space,
  setChatArchived,
  setCurrentSpace,
  snoozeChat,
} from "./store";

export type PanelTab = "settings" | "routines" | "pages" | "computer";

export type Route =
  | { name: "chats" }
  | { name: "chat"; id: string }
  | { name: "bot"; id: string }
  | { name: "new-group" }
  | { name: "artifacts" };

/** A route the panel shows on wide windows and a page shows on phones. */
export type PanelRoute = Extract<Route, { name: "bot" | "new-group" }>;

export const nav = createNavStack<Route>([{ name: "chats" }]);

/** Wide windows show the sidebar, the chat and the panel side by side. */
export const wide = computed(() => windowSize().width >= 768);

const topOf = (routes: readonly Route[]): Route | undefined => routes[routes.length - 1];
const isPanel = (route: Route | undefined): route is PanelRoute => route?.name === "bot" || route?.name === "new-group";
const withoutPanel = (routes: readonly Route[]) => (isPanel(topOf(routes)) ? routes.slice(0, -1) : routes);
function lastChatId(routes: readonly Route[]): string | null {
  for (let i = routes.length - 1; i >= 0; i -= 1) {
    const route = routes[i];
    if (route?.name === "chat") return route.id;
  }
  return null;
}
const sameRoute = (a: Route | undefined, b: Route | undefined) => JSON.stringify(a) === JSON.stringify(b);

/** The stack's routes that still exist: the first route naming a deleted chat or bot, and every route above it, are left out. */
const liveRoutes = computed((): readonly Route[] => {
  const routes = nav.routes();
  const stale = routes.findIndex((r) => (r.name === "chat" && !chatById(r.id)) || (r.name === "bot" && !botById(r.id)));
  return stale === -1 ? routes : routes.slice(0, stale);
});

/** Moves the stack to `next`: no change is no write; one route more or less on top is a push or a pop, so phones animate it; anything else replaces the stack. */
function go(next: readonly Route[]) {
  const now = nav.routes();
  const last = topOf(next);
  if (next.length === now.length && next.every((route, i) => sameRoute(route, now[i]))) return;
  if (last && next.length === now.length + 1 && now.every((route, i) => sameRoute(route, next[i]))) nav.push(last);
  else if (next.length === now.length - 1 && next.every((route, i) => sameRoute(route, now[i]))) nav.pop();
  else nav.setRoutes([...next]);
}

/** The chat the wide layout shows: the last chat route that still exists, or the first listed chat when there is none. */
export const openChatId = computed((): string | null => lastChatId(liveRoutes()) ?? listedChats()[0]?.id ?? null);

/** What the wide layout's chat column shows. */
export const mainView = computed((): "chat" | "artifacts" =>
  topOf(withoutPanel(liveRoutes()))?.name === "artifacts" ? "artifacts" : "chat",
);

/** The open panel: the top route when it is bot details of a bot that exists, or New group; else null. */
export const panel = computed((): PanelRoute | null => {
  const top = topOf(liveRoutes());
  return isPanel(top) ? top : null;
});

/** The tab the bot details show. */
export const panelTab = signal<PanelTab>("settings");
/** The routine open in the panel's Routines tab, or null for the list. */
export const panelRoutineId = signal<string | null>(null);
/** The page open in the panel's Pages tab, or null for the list. */
export const panelPageId = signal<string | null>(null);

/** Animates the next layout change on wide windows: 200 ms for the sidebar folding, 150 ms for the panel. */
export function glide(ms: 150 | 200) {
  if (wide() && !reduceMotion()) LayoutAnimation.configureNext({ duration: ms, update: { type: "easeOut" } });
}

/** Reads a saved JSON value: one that is not JSON, or not the shape `isValid` accepts, is logged and dropped (null). */
function parseSaved<T>(key: string, saved: string, isValid: (value: unknown) => value is T): T | null {
  try {
    const parsed: unknown = JSON.parse(saved);
    if (isValid(parsed)) return parsed;
    console.error(`Ignoring saved ${key}: unexpected shape`);
  } catch (error) {
    console.error(`Ignoring saved ${key}: not JSON`, error);
  }
  return null;
}

/** A signal kept in the app's storage across launches (JSON); writes start once the saved value has loaded.
 * Saved data `isValid` rejects is logged and the initial value stays; storage that cannot be read is logged and nothing is written. */
export function persisted<T>(key: string, initial: T, isValid: (value: unknown) => value is T): Signal<T> {
  const value = signal<T>(initial);
  const loaded = signal(false);
  Storage.getItem(key)
    .then((saved) => {
      const kept = saved === null ? null : parseSaved(key, saved, isValid);
      if (kept !== null) value.set(kept);
      loaded.set(true);
    })
    .catch((error: unknown) => console.error(`Cannot read saved ${key}`, error));
  effect(() => {
    const v = value();
    if (loaded()) void Storage.setItem(key, JSON.stringify(v));
  });
  return value;
}

/** The signed-in user's id; null while signed out. */
const userId = computed(() => sessionUser()?.id ?? null);

/** A signal kept per signed-in user across launches (JSON under `<key>:<user id>`); it reloads when the user changes and keeps nothing while signed out.
 * Saved data `isValid` rejects, or storage that cannot be read, is logged and the initial value stays. */
export function persistedPerUser<T>(key: string, initial: T, isValid: (value: unknown) => value is T): Signal<T> {
  const value = signal<T>(initial);
  const loadedKey = signal<string | null>(null);
  effect(() => {
    const user = userId();
    const userKey = user ? `${key}:${user}` : null;
    untracked(() => {
      loadedKey.set(null);
      value.set(initial);
    });
    if (!userKey) return;
    Storage.getItem(userKey)
      .then((saved) => {
        if (userId() !== user) return;
        const kept = saved === null ? null : parseSaved(userKey, saved, isValid);
        if (kept !== null) value.set(kept);
        loadedKey.set(userKey);
      })
      .catch((error: unknown) => console.error(`Cannot read saved ${userKey}`, error));
  });
  effect(() => {
    const v = value();
    const k = loadedKey();
    if (k) void Storage.setItem(k, JSON.stringify(v));
  });
  return value;
}

export type SidebarDensity = "comfortable" | "compact";
/** Row size in the sidebar: comfortable shows previews and times, compact shows a status line only. */
export const sidebarDensity = persisted<SidebarDensity>(
  "pairidaeza.sidebarDensity",
  "comfortable",
  (v): v is SidebarDensity => v === "comfortable" || v === "compact",
);
/** The sidebar folded to the 72pt rail on wide windows: the user's choice, kept per user. */
export const sidebarCollapsed = persistedPerUser("pairidaeza.sidebarCollapsed", false, (v): v is boolean => typeof v === "boolean");
/** While the sidebar's edge is dragged: whether it shows as the rail, as `Workspace` reports it; null otherwise. */
export const sidebarPreview = signal<boolean | null>(null);
/** The sidebar shows as the rail: dragged there, or folded. Phones never show the rail. */
export const sidebarRail = computed(() => wide() && (sidebarPreview() ?? sidebarCollapsed()));

const PANEL_TABS: readonly PanelTab[] = ["settings", "routines", "pages", "computer"];
type KeptPanel = { botId: string; tab: PanelTab; routineId: string | null };
const isKeptPanel = (v: unknown): v is KeptPanel =>
  typeof v === "object" &&
  v !== null &&
  "botId" in v &&
  typeof v.botId === "string" &&
  "tab" in v &&
  PANEL_TABS.some((tab) => tab === v.tab) &&
  "routineId" in v &&
  (v.routineId === null || typeof v.routineId === "string");
const isKeptPanels = (v: unknown): v is Record<string, KeptPanel> =>
  typeof v === "object" && v !== null && !Array.isArray(v) && Object.values(v).every(isKeptPanel);
const sameKept = (a: KeptPanel | undefined, b: KeptPanel | undefined) =>
  a?.botId === b?.botId && a?.tab === b?.tab && a?.routineId === b?.routineId;

/** The panel each chat was last shown with, kept per user; a chat with no panel, and New group, have no entry. */
const chatPanels = persistedPerUser<Record<string, KeptPanel>>("pairidaeza.chatPanels", {}, isKeptPanels);

// The open chat's panel is written when it differs from the kept one, and read only when a chat opens.
effect(() => {
  const routes = liveRoutes();
  const chatId = lastChatId(routes);
  const top = topOf(routes);
  if (!chatId || top?.name === "new-group") return;
  const kept = top?.name === "bot" ? { botId: top.id, tab: panelTab(), routineId: panelRoutineId() } : undefined;
  untracked(() => {
    const { [chatId]: before, ...others } = chatPanels();
    if (sameKept(before, kept)) return;
    chatPanels.set(kept ? { ...others, [chatId]: kept } : others);
  });
});

/** Sets up the panel a chat reopens with and returns its route: bot details on Settings, or on the routine left open while it exists. */
function restorePanel(chatId: string): PanelRoute | null {
  const kept = chatPanels()[chatId];
  if (!kept || !botsOfChat(chatId).some((b) => b.id === kept.botId)) return null;
  const routine = kept.tab === "routines" && kept.routineId && routineById(kept.routineId) ? kept.routineId : null;
  panelTab.set(routine ? "routines" : "settings");
  panelRoutineId.set(routine);
  panelPageId.set(null);
  return { name: "bot", id: kept.botId };
}

// One rule for every deletion (a chat, a bot, a space, from any device): the stack keeps the routes that still exist, and a kept panel of a chat that no longer exists goes.
effect(() => {
  const live = liveRoutes();
  const kept = chatPanels();
  const keptLive = Object.entries(kept).filter(([id]) => chatById(id));
  untracked(() => {
    if (live.length !== nav.routes().length) nav.setRoutes([...live]);
    if (keptLive.length !== Object.keys(kept).length) chatPanels.set(Object.fromEntries(keptLive));
  });
});

/** Opens a chat on every width: the stack becomes the chat, with the panel it was last shown with, over the list. Opening it reads it. */
export function openChat(id: string) {
  const current = lastChatId(nav.routes());
  const shown = panel();
  batch(() => {
    const next = current === id && shown ? shown : wide() ? restorePanel(id) : null;
    if (Boolean(next) !== Boolean(shown)) glide(150);
    go([{ name: "chats" }, { name: "chat", id }, ...(next ? [next] : [])]);
  });
  markOpened(id);
}

/** Leaves a chat the user archived or snoozed: its route goes, with everything above it. */
function closeChat(id: string) {
  const routes = nav.routes();
  const at = routes.findIndex((r) => r.name === "chat" && r.id === id);
  if (at !== -1) go(routes.slice(0, at));
}

/** Archives a chat and leaves it. The route cannot be derived from "archived or snoozed": the Archived and Snoozed shelves open such chats on purpose. */
export function archiveChat(id: string) {
  void setChatArchived(id, true);
  closeChat(id);
}

/** Snoozes a chat until `until` and leaves it. */
export function snoozeAndLeave(id: string, until: number) {
  void snoozeChat(id, until);
  closeChat(id);
}

/** The Artifacts page: in the chat column on wide windows, a page on phones. An open panel closes. */
export function openArtifacts() {
  const base = withoutPanel(nav.routes());
  go(topOf(base)?.name === "artifacts" ? base : [...base, { name: "artifacts" }]);
}

/** Leaves Artifacts, back to what is under it. */
export function closeArtifacts() {
  const routes = nav.routes();
  if (topOf(routes)?.name === "artifacts") go(routes.slice(0, -1));
}

/** Shows a bot's details in the panel (a page on phones): in the open chat when the bot is in it, else in the bot's own chat. */
export function openBotDetails(botId: string, tab: PanelTab = "settings", pageId: string | null = null) {
  const current = openChatId();
  const chatId = current && botsOfChat(current).some((b) => b.id === botId) ? current : botId;
  batch(() => {
    if (!panel()) glide(150);
    panelTab.set(tab);
    panelRoutineId.set(null);
    panelPageId.set(pageId);
    go([{ name: "chats" }, { name: "chat", id: chatId }, { name: "bot", id: botId }]);
  });
  if (chatId !== current) markOpened(chatId);
}

/** The New group form: in the panel on wide windows, a page on phones. It replaces bot details. */
export function openNewGroup() {
  if (!panel()) glide(150);
  go([...withoutPanel(nav.routes()), { name: "new-group" }]);
}

/** Closes the panel: bot details or New group (on phones, their page). */
export function closePanel() {
  const routes = nav.routes();
  if (!isPanel(topOf(routes))) return;
  glide(150);
  go(routes.slice(0, -1));
}

export type SettingsSection =
  | "general"
  | "organization"
  | "models"
  | "voice"
  | "approvals"
  | "vault"
  | "memory"
  | "usage"
  | "computer"
  | "updates";
export type SettingsRoute = { name: "root" } | { name: SettingsSection };

/** Settings takes over the window with its own stack: on phones a list of sections, each pushed as a page;
 * on wide windows the sections beside the one shown, which is the stack's top (General at the root). */
export const settingsNav = createNavStack<SettingsRoute>([{ name: "root" }]);

export type Overlay = "settings" | "integrations" | "skills";
/** The full-screen overlay: one at a time, so opening one replaces another. */
export const overlay = signal<Overlay | null>(null);

/** Opens settings at its list (General beside it on wide windows), or straight at one section. */
export function openSettings(section?: SettingsSection) {
  settingsNav.setRoutes(section ? [{ name: "root" }, { name: section }] : [{ name: "root" }]);
  overlay.set("settings");
}

export const searchOpen = signal(false);
export const newBotOpen = signal(false);
export const newSpaceOpen = signal(false);
/** The space whose settings are open, or null. */
export const spaceSettingsId = signal<string | null>(null);
export const inviteOpen = signal(false);
export const mobileAppOpen = signal(false);

/** The section being named: a new one (`id` null, `chatId` moved into it) or a rename; null while closed. */
export const sectionDialog = signal<{ id: string | null; chatId?: string } | null>(null);
/** The name typed in that dialog. */
export const sectionName = signal("");

export function nameSection(edit: { id: string | null; chatId?: string }, name = "") {
  sectionName.set(name);
  sectionDialog.set(edit);
}

// What follows a confirmed operation is declared once per kind, never scripted in a handler.
onConfirmed<Bot>("nav", "bot.create", (bot) => {
  newBotOpen.set(false);
  if (overlay() === "integrations") overlay.set(null);
  openChat(bot.id);
});
// openChat replaces the stack, so the New group panel closes with it.
onConfirmed<Chat>("nav", "group.create", (group) => openChat(group.id));
onConfirmed<Space>("nav", "space.create", (space) =>
  batch(() => {
    setCurrentSpace(space.id);
    newSpaceOpen.set(false);
  }),
);
for (const kind of ["section.create", "section.rename"]) onConfirmed("nav", kind, () => sectionDialog.set(null));
for (const kind of ["space.leave", "space.delete"]) onConfirmed("nav", kind, () => spaceSettingsId.set(null));
onConfirmed<Routine>("nav", "routine.add", (routine) => panelRoutineId.set(routine.id));
