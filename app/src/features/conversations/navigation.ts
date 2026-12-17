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
    bot: { name: "bot"; id: string };
    "new-group": { name: "new-group" };
  }
}

export const openChatId = (): string | null => lastRoute(liveRoutes(), "chat")?.id ?? listedChats()[0]?.id ?? null;

const sameKept = (a: KeptPanel | undefined, b: KeptPanel | undefined) =>
  a?.botId === b?.botId && a?.tab === b?.tab && a?.routineId === b?.routineId;

const CHAT_PANELS = "pairidaeza.chatPanels";
const chatPanels = signal<Readonly<Record<string, KeptPanel>>>({});

export async function loadChatNavigation(userId: string): Promise<void> {
  chatPanels.set((await readKept(userKey(CHAT_PANELS, userId), (text) => Kept.chatPanels(text))) ?? {});
}

function keepPanels(next: Readonly<Record<string, KeptPanel>>) {
  chatPanels.set(next);
  const user = sessionUser();
  if (user) keep(userKey(CHAT_PANELS, user.id), next);
}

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

export const messageTargetShown = () => messageTarget.set(null);

export function openChatAt(chatId: string, messageId: string) {
  messageTarget.set({ chatId, messageId });
  if (wide()) {
    openChat(chatId);
    return;
  }
  go([{ name: "home" }, { name: "chat", id: chatId }]);
  markOpened(chatId).catch(shownUnderRow);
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
    go([{ name: "home" }, { name: "chat", id: chatId }, { name: "bot", id: botId }]);
  });
  if (chatId !== current) markOpened(chatId).catch(shownUnderRow);
}

export function openBotModel(botId: string) {
  panelModelFocus.set(true);
  openBotDetails(botId, "settings");
}

export const openNewGroup = () => openPanel({ name: "new-group" });

export const sectionDialog = signal<{ id: string | null; chatId?: string } | null>(null);
export const sectionName = signal("");

export function nameSection(edit: { id: string | null; chatId?: string }, name = "") {
  sectionName.set(name);
  sectionDialog.set(edit);
}
