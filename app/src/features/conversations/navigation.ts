// Where the user is among chats: opening and leaving them, bot details and New group in the panel, and the panel each chat keeps.
import { batch, computed, effect, signal, untracked } from "nsh";
import { Kept, type KeptPanel } from "pairidaeza/native";
import { glide, go, lastRoute, leave, liveRoutes, nav, openPanel, panel, topOf, type Route, wide } from "../shell";
import { persistedPerUser } from "../../lib/persisted";
import { onConfirmed } from "../../lib/ops";
import type { Bot } from "../bots";
import { panelPageId, panelRoutineId, type PanelTab, panelTab } from "../bots";
import { routineById } from "../bots";
import { botsOfChat, type Chat, chatById, listedChats, markOpened, setChatArchived, snoozeChat } from "./state";

declare module "../shell/nav" {
  interface Routes {
    chat: { name: "chat"; id: string };
    /** A bot's details, in the panel beside the chat. */
    bot: { name: "bot"; id: string };
    "new-group": { name: "new-group" };
  }
}

/** The chat the wide layout shows: the last chat route that still exists, or the first listed chat when there is none. */
export const openChatId = computed((): string | null => lastRoute(liveRoutes(), "chat")?.id ?? listedChats()[0]?.id ?? null);

const sameKept = (a: KeptPanel | undefined, b: KeptPanel | undefined) =>
  a?.botId === b?.botId && a?.tab === b?.tab && a?.routineId === b?.routineId;

/** The panel each chat was last shown with, kept per user; a chat with no panel, and New group, have no entry. */
const chatPanels = persistedPerUser<Record<string, KeptPanel>>("pairidaeza.chatPanels", {}, (text) => Kept.chatPanels(text));

// The open chat's panel is written when it differs from the kept one, and read only when a chat opens.
effect(() => {
  const routes = liveRoutes();
  const chatId = lastRoute(routes, "chat")?.id;
  const top = topOf(routes);
  if (!chatId || top?.name === "new-group") return;
  const kept = top?.name === "bot" ? { botId: top.id, tab: panelTab(), routineId: panelRoutineId() } : undefined;
  untracked(() => {
    const { [chatId]: before, ...others } = chatPanels();
    if (sameKept(before, kept)) return;
    chatPanels.set(kept ? { ...others, [chatId]: kept } : others);
  });
});

// A kept panel of a chat that no longer exists goes, whichever device deleted it.
effect(() => {
  const kept = chatPanels();
  const keptLive = Object.entries(kept).filter(([id]) => chatById(id));
  untracked(() => {
    if (keptLive.length !== Object.keys(kept).length) chatPanels.set(Object.fromEntries(keptLive));
  });
});

/** Sets up the panel a chat reopens with and returns its route: bot details on Settings, or on the routine left open while it exists. */
function restorePanel(chatId: string): Route | null {
  const kept = chatPanels()[chatId];
  if (!kept || !botsOfChat(chatId).some((b) => b.id === kept.botId)) return null;
  const routine = kept.tab === "routines" && kept.routineId && routineById(kept.routineId) ? kept.routineId : null;
  panelTab.set(routine ? "routines" : "settings");
  panelRoutineId.set(routine);
  panelPageId.set(null);
  return { name: "bot", id: kept.botId };
}

/** Opens a chat on every width: the stack becomes the chat, with the panel it was last shown with, over the list. Opening it reads it. */
export function openChat(id: string) {
  const current = lastRoute(nav.routes(), "chat")?.id;
  const shown = panel();
  batch(() => {
    const next = current === id && shown ? shown : wide() ? restorePanel(id) : null;
    if (Boolean(next) !== Boolean(shown)) glide(150);
    go([{ name: "home" }, { name: "chat", id }, ...(next ? [next] : [])]);
  });
  markOpened(id);
}

/** Archives a chat and leaves it. The route cannot be derived from "archived or snoozed": the Archived and Snoozed shelves open such chats on purpose. */
export function archiveChat(id: string) {
  void setChatArchived(id, true);
  leave({ name: "chat", id });
}

/** Snoozes a chat until `until` and leaves it. */
export function snoozeAndLeave(id: string, until: number) {
  void snoozeChat(id, until);
  leave({ name: "chat", id });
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
    go([{ name: "home" }, { name: "chat", id: chatId }, { name: "bot", id: botId }]);
  });
  if (chatId !== current) markOpened(chatId);
}

/** The New group form: in the panel on wide windows, a page on phones. It replaces bot details. */
export const openNewGroup = () => openPanel({ name: "new-group" });

/** The section being named: a new one (`id` null, `chatId` moved into it) or a rename; null while closed. */
export const sectionDialog = signal<{ id: string | null; chatId?: string } | null>(null);
/** The name typed in that dialog. */
export const sectionName = signal("");

export function nameSection(edit: { id: string | null; chatId?: string }, name = "") {
  sectionName.set(name);
  sectionDialog.set(edit);
}

// What follows a confirmed operation is declared once per kind, never scripted in a handler.
onConfirmed<Bot>("conversations", "bot.create", (bot) => openChat(bot.id));
// openChat replaces the stack, so the New group panel closes with it.
onConfirmed<Chat>("conversations", "group.create", (group) => openChat(group.id));
for (const kind of ["section.create", "section.rename"]) onConfirmed("conversations", kind, () => sectionDialog.set(null));
