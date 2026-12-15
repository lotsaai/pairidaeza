// Where the user is among chats: opening and leaving them, bot details and New group in the panel, and the panel each chat keeps.
import { batch, effect, signal, untracked } from "nsh";
import { Kept, type KeptPanel } from "pairidaeza/native";
import { glide, go, lastRoute, leave, liveRoutes, nav, openPanel, panel, topOf, type Route, wide } from "../shell";
import { sessionUser } from "../../lib/auth";
import { keep, readKept, userKey } from "../../lib/persisted";
import { panelModelFocus, panelPageId, panelRoutineId, type PanelTab, panelTab } from "../bots";
import { botsOfChat, chatById, listedChats, markOpened, setChatArchived, snoozeChat } from "./state";

declare module "../shell/nav" {
  interface Routes {
    chat: { name: "chat"; id: string };
    /** A bot's details, in the panel beside the chat. */
    bot: { name: "bot"; id: string };
    "new-group": { name: "new-group" };
  }
}

/** The chat the wide layout shows: the last chat route that still exists, or the first listed chat when there is none. */
export const openChatId = (): string | null => lastRoute(liveRoutes(), "chat")?.id ?? listedChats()[0]?.id ?? null;

const sameKept = (a: KeptPanel | undefined, b: KeptPanel | undefined) =>
  a?.botId === b?.botId && a?.tab === b?.tab && a?.routineId === b?.routineId;

const CHAT_PANELS = "pairidaeza.chatPanels";
/** The panel each chat was last shown with, kept per user; a chat with no panel, and New group, have no entry. */
const chatPanels = signal<Readonly<Record<string, KeptPanel>>>({});

/** Reads the panels the user's chats were last shown with on this device. */
export async function loadChatNavigation(userId: string): Promise<void> {
  chatPanels.set((await readKept(userKey(CHAT_PANELS, userId), (text) => Kept.chatPanels(text))) ?? {});
}

function keepPanels(next: Readonly<Record<string, KeptPanel>>) {
  chatPanels.set(next);
  const user = sessionUser();
  if (user) keep(userKey(CHAT_PANELS, user.id), next);
}

/** Keeps each chat's panel for as long as the calling component (the chat list) lives: the open chat's panel is written when it
 * differs from the kept one, and a kept panel of a chat that no longer exists goes, whichever device deleted it. */
export function useChatNavigation() {
  effect(() => {
    const routes = liveRoutes();
    const chatId = lastRoute(routes, "chat")?.id;
    const top = topOf(routes);
    if (!chatId || top?.name === "new-group") return;
    const kept = top?.name === "bot" ? { botId: top.id, tab: panelTab(), routineId: panelRoutineId() } : undefined;
    untracked(() => {
      const all = chatPanels();
      if (sameKept(all[chatId], kept)) return;
      const others = Object.fromEntries(Object.entries(all).filter(([id]) => id !== chatId));
      keepPanels(kept ? { ...others, [chatId]: kept } : others);
    });
  });
  effect(() => {
    const kept = chatPanels();
    const keptLive = Object.entries(kept).filter(([id]) => chatById(id));
    untracked(() => {
      if (keptLive.length !== Object.keys(kept).length) keepPanels(Object.fromEntries(keptLive));
    });
  });
}

/** Sets up the panel a chat reopens with and returns its route: bot details on Settings, or on the routine left open in Routines (the
 * Routines list once it shows the routine is gone). */
function restorePanel(chatId: string): Route | null {
  const kept = chatPanels()[chatId];
  if (!kept || !botsOfChat(chatId).some((b) => b.id === kept.botId)) return null;
  const routine = kept.tab === "routines" ? (kept.routineId ?? null) : null;
  panelTab.set(routine ? "routines" : "settings");
  panelRoutineId.set(routine);
  panelPageId.set(null);
  return { name: "bot", id: kept.botId };
}

// A chat change that fails shows under the chat's row (`chatFailure`); these callers move on.
const shownUnderRow = () => {};

/** Opens a chat on every width: the stack becomes the chat, with the panel it was last shown with, over the list. Opening it reads it. */
export function openChat(id: string) {
  const current = lastRoute(nav.routes(), "chat")?.id;
  const shown = panel();
  batch(() => {
    const next = current === id && shown ? shown : wide() ? restorePanel(id) : null;
    if (Boolean(next) !== Boolean(shown)) glide(150);
    go([{ name: "home" }, { name: "chat", id }, ...(next ? [next] : [])]);
  });
  markOpened(id).catch(shownUnderRow);
}

/** The message a chat was opened at, until the chat shows it. */
const messageTarget = signal<{ chatId: string; messageId: string } | null>(null);

/** The message the chat `chatId` was opened at and has not shown yet (tracked where read). */
export const messageTargetOf = (chatId: string): string | null => {
  const target = messageTarget();
  return target?.chatId === chatId ? target.messageId : null;
};

/** The chat showed the message it was opened at. */
export const messageTargetShown = () => messageTarget.set(null);

/** Opens a chat at one of its messages. A wide window opens it as `openChat` does; on a phone the chat comes forward over the page
 * that asked, so the message is in view. */
export function openChatAt(chatId: string, messageId: string) {
  messageTarget.set({ chatId, messageId });
  if (wide()) {
    openChat(chatId);
    return;
  }
  go([{ name: "home" }, { name: "chat", id: chatId }]);
  markOpened(chatId).catch(shownUnderRow);
}

/** Archives a chat and leaves it. The route cannot be derived from "archived or snoozed": the Archived and Snoozed shelves open such chats on purpose. */
export function archiveChat(id: string) {
  setChatArchived(id, true).catch(shownUnderRow);
  leave({ name: "chat", id });
}

/** Snoozes a chat until `until` and leaves it. */
export function snoozeAndLeave(id: string, until: number) {
  snoozeChat(id, until).catch(shownUnderRow);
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
  if (chatId !== current) markOpened(chatId).catch(shownUnderRow);
}

/** Shows a bot's details on Settings with its Settings section open and the model row focused. */
export function openBotModel(botId: string) {
  panelModelFocus.set(true);
  openBotDetails(botId, "settings");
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
