import { batch, computed, effect, signal } from "nsh";
import { Kept, type KeptPanel } from "pairidaeza/native";
import { glide, go, lastRoute, leave, liveRoutes, nav, openPanel, panel, topOf, type Route, wide } from "../shell";
import { sessionUser } from "../../lib/auth";
import { keep, readKept, userKey } from "../../lib/persisted";
import { panelModelFocus, panelPageId, panelRoutineId, type PanelTab, panelTab } from "../bots";
import { botsOfChat, chatById, listedChats, markOpened, setChatArchived, snoozeChat } from "./state";

declare module "../shell/nav" {
  interface Routes {
    chat: { name: "chat"; id: string };
    bot: { name: "bot"; id: string };
    "new-group": { name: "new-group" };
  }
}

export const openChatId = (): string | null => lastRoute(liveRoutes(), "chat")?.id ?? listedChats()[0]?.id ?? null;

const sameKept = (a: KeptPanel | undefined, b: KeptPanel | undefined) =>
  a?.botId === b?.botId && a?.tab === b?.tab && a?.routineId === b?.routineId;

const CHAT_PANELS = "pairidaeza.chatPanels";
// The panels kept when the person signed in.
const storedPanels = signal<Readonly<Record<string, KeptPanel>>>({});

export async function loadChatNavigation(userId: string): Promise<void> {
  storedPanels.set((await readKept(userKey(CHAT_PANELS, userId), (text) => Kept.chatPanels(text))) ?? {});
}

type KeptPanels = { from: Readonly<Record<string, KeptPanel>>; panels: Readonly<Record<string, KeptPanel>> };

// Per chat, the bot panel open beside it: the stored ones, then each chat's as the person leaves it, for live chats only.
// Nothing is kept while signed out, so loading this module reads no other.
const keptPanels = computed<KeptPanels | undefined>((previous) => {
  if (!sessionUser()) return undefined;
  const stored = storedPanels();
  let panels = previous?.from === stored ? previous.panels : stored;
  const routes = liveRoutes();
  const chatId = lastRoute(routes, "chat")?.id;
  const top = topOf(routes);
  if (chatId && top?.name !== "new-group") {
    const kept = top?.name === "bot" ? { botId: top.id, tab: panelTab(), routineId: panelRoutineId() } : undefined;
    if (!sameKept(panels[chatId], kept)) {
      const others = Object.fromEntries(Object.entries(panels).filter(([id]) => id !== chatId));
      panels = kept ? { ...others, [chatId]: kept } : others;
    }
  }
  const live = Object.entries(panels).filter(([id]) => chatById(id));
  if (live.length !== Object.keys(panels).length) panels = Object.fromEntries(live);
  return previous?.from === stored && previous.panels === panels ? previous : { from: stored, panels };
});
const chatPanels = () => keptPanels()?.panels ?? {};

/** Keeps each chat's panel across launches while the caller lives. */
export function useChatNavigation() {
  effect(() => {
    const panels = chatPanels();
    const user = sessionUser();
    if (user) keep(userKey(CHAT_PANELS, user.id), panels);
  });
}

function restorePanel(chatId: string): Route | null {
  const kept = chatPanels()[chatId];
  if (!kept || !botsOfChat(chatId).some((b) => b.id === kept.botId)) return null;
  const routine = kept.tab === "routines" ? (kept.routineId ?? null) : null;
  panelTab.set(routine ? "routines" : "settings");
  panelRoutineId.set(routine);
  panelPageId.set(null);
  return { name: "bot", id: kept.botId };
}

const shownUnderRow = () => {};

export function openChat(id: string) {
  const current = lastRoute(nav.routes(), "chat")?.id;
  const shown = panel();
  batch(() => {
    messageTarget.set(null);
    const next = current === id && shown ? shown : wide() ? restorePanel(id) : null;
    if (Boolean(next) !== Boolean(shown)) glide(150);
    go([{ name: "home" }, { name: "chat", id }, ...(next ? [next] : [])]);
  });
  markOpened(id).catch(shownUnderRow);
}

const messageTarget = signal<{ chatId: string; messageId: string } | null>(null);

export const messageTargetOf = (chatId: string): string | null => {
  const target = messageTarget();
  return target?.chatId === chatId ? target.messageId : null;
};

export function openChatAt(chatId: string, messageId: string) {
  if (wide()) openChat(chatId);
  else {
    go([{ name: "home" }, { name: "chat", id: chatId }]);
    markOpened(chatId).catch(shownUnderRow);
  }
  messageTarget.set({ chatId, messageId });
}

export function archiveChat(id: string) {
  setChatArchived(id, true).catch(shownUnderRow);
  leave({ name: "chat", id });
}

export function snoozeAndLeave(id: string, until: number) {
  snoozeChat(id, until).catch(shownUnderRow);
  leave({ name: "chat", id });
}

export function openBotDetails(botId: string, tab: PanelTab = "settings", pageId: string | null = null) {
  const current = openChatId();
  const chatId = current && botsOfChat(current).some((b) => b.id === botId) ? current : botId;
  batch(() => {
    if (!panel()) glide(150);
    panelTab.set(tab);
    panelRoutineId.set(null);
    panelPageId.set(pageId);
    panelModelFocus.set(false);
    go([{ name: "home" }, { name: "chat", id: chatId }, { name: "bot", id: botId }]);
  });
  if (chatId !== current) markOpened(chatId).catch(shownUnderRow);
}

export function openBotModel(botId: string) {
  openBotDetails(botId, "settings");
  panelModelFocus.set(true);
}

export const openNewGroup = () => openPanel({ name: "new-group" });

export const sectionDialog = signal<{ id: string | null; chatId?: string } | null>(null);
export const sectionName = signal("");

export function nameSection(edit: { id: string | null; chatId?: string }, name = "") {
  sectionName.set(name);
  sectionDialog.set(edit);
}
