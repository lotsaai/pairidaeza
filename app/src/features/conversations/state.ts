import { batch, cleanup, effect, LayoutAnimation, reduceMotion, signal } from "nsh";
import {
  type Chat,
  ChatDecoder,
  type MessageAuthor,
  type MessageRole,
  type ReplyPreview,
  type Section,
  type ThreadMessage,
  TranscriptDecoder,
} from "pairidaeza/native";
import { allBots, botById, deleteBot, GROUP_MEMBER_MAX, isDeleting, updateBot } from "../bots";
import { type Bot } from "../bots";
import { RequestError, refusedWith, send } from "../../lib/auth";
import { newId } from "../../lib/id";
import { changeChats, changeSections, chats as storedChats, sections } from "../../lib/sidebar";
import { addMessage, forgetTranscripts, messagesOf, messagesPath, openTranscript, removeMessage } from "../../lib/transcripts";
import { currentSpaceId } from "../spaces";
import { quoteOf, spokenText } from "./transcript";
import { forgetActiveRuns, readRunsAgain } from "./activity-state";

export type { AskAction, AskBlock, Chat, MessageBlock, RunActivity, RunState, Section, ThreadMessage } from "pairidaeza/native";
export { latestRun } from "./activity-state";

export const GROUP_NAME_MAX_LENGTH = 80;

const chats = () => {
  const names = new Map(allBots().map((b) => [b.id, b.name]));
  return storedChats().map((c) => {
    const name = names.get(c.id);
    return name === undefined || name === c.title ? c : { ...c, title: name };
  });
};

const MAX_TIMEOUT = 2147483647;

const clock = signal(Date.now());

export function useSnoozeClock() {
  effect(() => {
    const now = clock();
    const next = Math.min(...chats().flatMap((c) => (c.snoozedUntil != null && c.snoozedUntil > now ? [c.snoozedUntil] : [])));
    if (!Number.isFinite(next)) return;
    const delay = Math.max(0, next - Date.now());
    const id = setTimeout(() => clock.set(delay > MAX_TIMEOUT ? Date.now() : Math.max(Date.now(), next)), Math.min(MAX_TIMEOUT, delay));
    cleanup(() => clearTimeout(id));
  });
}

export const unreadMarker = (chatId: string): string | undefined => chatById(chatId)?.unreadMarker ?? undefined;

export const allChats = () => chats().filter((c) => !c.archived);
export const archivedChats = () => chats().filter((c) => c.archived);

export const isSnoozed = (chat: Chat) => chat.snoozedUntil != null && chat.snoozedUntil > clock();
export const hasWoken = (chat: Chat) => chat.snoozedUntil != null && chat.snoozedUntil <= clock();

export const listedChats = () => allChats().filter((c) => !isSnoozed(c));
export const snoozedChats = () => allChats().filter(isSnoozed);

export const allSections = () => sections();

const chatPath = (id: string) => `/api/v1/chats/${encodeURIComponent(id)}`;
const sectionPath = (id: string) => `/api/v1/sections/${encodeURIComponent(id)}`;

async function confirmed(request: Promise<Response>, undo: () => void = () => {}): Promise<Response> {
  let response: Response;
  try {
    response = await request;
  } catch {
    undo();
    throw new RequestError("network");
  }
  if (!response.ok) {
    undo();
    throw new RequestError("http", response.status);
  }
  return response;
}

const without = <V>(all: Readonly<Record<string, V>>, id: string) => Object.fromEntries(Object.entries(all).filter(([key]) => key !== id));

const chatFailures = signal<Readonly<Record<string, RequestError>>>({});
const removing = signal<ReadonlySet<string>>(new Set());

export const chatFailure = (id: string): RequestError | undefined => chatFailures()[id];
export const dismissChatFailure = (id: string) => chatFailures.update((all) => without(all, id));
const failChat = <T>(id: string, error: T) =>
  chatFailures.update((all) => ({ ...all, [id]: error instanceof RequestError ? error : new RequestError("network") }));
export const isChatBusy = (id: string) => removing().has(id) || isDeleting(id);

const chatRevisions = new Map<string, number>();

async function setChat(id: string, patch: Partial<Chat>): Promise<void> {
  const before = storedChats().find((c) => c.id === id);
  if (!before) return;
  const fields = Object.keys(patch) as (keyof Chat)[];
  const stamps = fields.map((key) => {
    const revisionKey = `${id}:${key}`;
    const revision = (chatRevisions.get(revisionKey) ?? 0) + 1;
    chatRevisions.set(revisionKey, revision);
    return [key, revisionKey, revision] as const;
  });
  batch(() => {
    changeChats((all) => all.map((c) => (c.id === id ? { ...c, ...patch } : c)));
    dismissChatFailure(id);
  });
  try {
    await confirmed(send(`${chatPath(id)}/state`, "PATCH", patch), () => {
      const undo = Object.fromEntries(
        stamps.filter(([, key, revision]) => chatRevisions.get(key) === revision).map(([key]) => [key, before[key]]),
      );
      changeChats((all) => all.map((c) => (c.id === id ? { ...c, ...undo } : c)));
    });
  } catch (error) {
    failChat(id, error);
    throw error;
  }
}

export const setChatPinned = (id: string, pinned: boolean) => setChat(id, { pinned });
export const setChatUnread = (id: string, unread: boolean) => setChat(id, { unread });
export const setChatArchived = (id: string, archived: boolean) => setChat(id, { archived, pinned: false });
export const setChatSection = (id: string, sectionId: string | null) => setChat(id, { sectionId, pinned: false });

export function markOpened(id: string): Promise<void> {
  const chat = chatById(id);
  if (!chat || (!chat.unread && !hasWoken(chat) && !chat.unreadMarker)) return Promise.resolve();
  const now = Date.now();
  const snoozedUntil = chat.snoozedUntil != null && chat.snoozedUntil <= now ? null : chat.snoozedUntil;
  return setChat(id, { unread: false, unreadMarker: null, snoozedUntil });
}

export const snoozeChat = (id: string, until: number | null) => setChat(id, { snoozedUntil: until, pinned: false });

export async function createSection(name: string, options: { spaceId?: string; chatId?: string } = {}): Promise<Section> {
  const spaceId = options.spaceId ?? currentSpaceId();
  const { chatId } = options;
  const response = await confirmed(send("/api/v1/sections", "POST", { spaceId, name: name.trim() }));
  const section = ChatDecoder.section(await response.text());
  changeSections((all) => [...all, section]);
  if (chatId) setChat(chatId, { sectionId: section.id, pinned: false }).catch(() => {});
  return section;
}

export async function reorderChat(sourceId: string, targetId: string): Promise<void> {
  const before = storedChats();
  const next = [...before];
  const from = next.findIndex((c) => c.id === sourceId);
  const to = next.findIndex((c) => c.id === targetId);
  if (from < 0 || to < 0 || from === to) return;
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  batch(() => {
    changeChats(() => next);
    dismissChatFailure(sourceId);
  });
  try {
    await confirmed(send("/api/v1/chats/order", "PUT", { chatIds: next.map((c) => c.id) }), () => {
      if (storedChats() === next) changeChats(() => before);
    });
  } catch (error) {
    failChat(sourceId, error);
    throw error;
  }
}

export const botsInSpace = (spaceId: string) =>
  allBots().filter((b) => chats().some((c) => c.id === b.id && c.spaceId === spaceId && !c.archived));

export async function createGroup(name: string, botIds: string[]): Promise<Chat> {
  const spaceId = currentSpaceId();
  const body = { spaceId, name: name.trim(), botIds: [...new Set(botIds)].slice(0, GROUP_MEMBER_MAX) };
  const response = await confirmed(send("/api/v1/groups", "POST", body));
  const chat = ChatDecoder.chat(await response.text());
  changeChats((all) => [chat, ...all.filter((c) => c.id !== chat.id)]);
  return chat;
}

export async function joinGroup(groupId: string, botId: string): Promise<void> {
  const group = storedChats().find((c) => c.id === groupId);
  if (!group || group.botIds.includes(botId) || group.botIds.length >= GROUP_MEMBER_MAX) return;
  dismissChatFailure(groupId);
  try {
    const response = await confirmed(send(`/api/v1/groups/${encodeURIComponent(groupId)}/bots`, "POST", { botId }));
    const joined = ChatDecoder.chat(await response.text());
    changeChats((all) => all.map((c) => (c.id === groupId ? joined : c)));
  } catch (error) {
    failChat(groupId, error);
    throw error;
  }
}

export async function renameSection(id: string, name: string): Promise<void> {
  const before = sections().find((x) => x.id === id);
  if (!before) return;
  const shown = { ...before, name: name.trim() };
  changeSections((all) => all.map((x) => (x.id === id ? shown : x)));
  const response = await confirmed(send(sectionPath(id), "PUT", { name: shown.name }), () =>
    changeSections((all) => all.map((x) => (x === shown ? before : x))),
  );
  const saved = ChatDecoder.section(await response.text());
  changeSections((all) => all.map((x) => (x === shown ? saved : x)));
}

export async function deleteSection(id: string): Promise<void> {
  const response = await send(sectionPath(id), "DELETE");
  if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
  batch(() => {
    changeSections((all) => all.filter((x) => x.id !== id));
    changeChats((all) => all.map((c) => (c.sectionId === id ? { ...c, sectionId: null } : c)));
  });
}

const markRemoving = (id: string, on: boolean) =>
  removing.update((ids) => (on ? new Set([...ids, id]) : new Set([...ids].filter((other) => other !== id))));

export async function clearHistory(id: string): Promise<void> {
  markRemoving(id, true);
  dismissChatFailure(id);
  try {
    const response = await send(messagesPath(id), "DELETE");
    if (!response.ok) throw new RequestError("http", response.status);
    forgetTranscripts(new Set([id]));
    await openTranscript(id);
  } catch (error) {
    failChat(id, error);
    throw error;
  } finally {
    markRemoving(id, false);
  }
}

export async function stopChat(id: string): Promise<void> {
  const response = await send(`${chatPath(id)}/stop`, "POST");
  if (!response.ok) throw new RequestError("http", response.status);
  forgetActiveRuns(id);
  readRunsAgain();
}

export async function deleteChat(id: string): Promise<void> {
  markRemoving(id, true);
  dismissChatFailure(id);
  try {
    if (botById(id)) {
      await deleteBot(id);
      return;
    }
    const response = await send(chatPath(id), "DELETE");
    if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
    changeChats((all) => all.filter((c) => c.id !== id));
  } catch (error) {
    failChat(id, error);
    throw error;
  } finally {
    markRemoving(id, false);
  }
}

export const chatById = (id: string) => chats().find((chat) => chat.id === id);

export const botsOfChat = (chatId: string) =>
  (chatById(chatId)?.botIds ?? []).map((id) => botById(id)).filter((b): b is Bot => b !== undefined);

export interface Quote {
  messageId: string;
  author: string;
  preview: ReplyPreview;
}

export const isMine = (message: ThreadMessage): boolean => message.mine;

export function speakerName(source: { role: MessageRole; botId?: string | null; author?: MessageAuthor | null; mine: boolean }): string {
  if (source.role === "bot") return (source.botId ? botById(source.botId)?.name : undefined) ?? "Bot";
  if (source.role === "system") return "System";
  if (source.mine) return "You";
  return source.author?.name ?? "Someone";
}

export const quoteOfMessage = (message: ThreadMessage): Quote => ({
  messageId: message.id,
  author: speakerName(message),
  preview: { role: message.role, botId: message.botId, author: message.author, mine: message.mine, text: quoteOf(spokenText(message)) },
});

function glide(): void {
  if (!reduceMotion())
    LayoutAnimation.configureNext({ duration: 200, create: { type: "easeOut", property: "opacity" }, update: { type: "easeOut" } });
}

function written(chatId: string, text: string, replyTo?: { id: string; preview?: ReplyPreview }): ThreadMessage {
  const message: ThreadMessage = {
    id: newId(),
    threadId: chatId,
    role: "user",
    blocks: [{ kind: "text", text }],
    mine: true,
    createdAt: new Date().toISOString(),
  };
  if (!replyTo) return message;
  return { ...message, replyToMessageId: replyTo.id, ...(replyTo.preview ? { replyPreview: replyTo.preview } : {}) };
}

async function post(chatId: string, message: ThreadMessage): Promise<ThreadMessage> {
  let response: Response;
  try {
    response = await send(messagesPath(chatId), "POST", {
      id: message.id,
      blocks: message.blocks,
      replyToMessageId: message.replyToMessageId,
    });
  } catch {
    throw new RequestError("network");
  }
  if (!response.ok) throw await refusedWith(response);
  const saved = TranscriptDecoder.message(await response.text());
  addMessage(chatId, saved);
  return saved;
}

const delivery = signal<Readonly<Record<string, "sending" | "failed">>>({});
const sendErrors = signal<Readonly<Record<string, string>>>({});
export const sendErrorOf = (chatId: string): string | undefined => sendErrors()[chatId];
export const dismissSendError = (chatId: string) => sendErrors.update((all) => without(all, chatId));
const messageFailures = signal<Readonly<Record<string, { error: RequestError; action: { react: string } | { unread: true } }>>>({});

export const deliveryOf = (messageId: string): "sending" | "sent" | "failed" => delivery()[messageId] ?? "sent";
export const messageFailure = (messageId: string) => messageFailures()[messageId];
export const dismissMessageFailure = (messageId: string) => messageFailures.update((all) => without(all, messageId));

async function deliver(chatId: string, message: ThreadMessage): Promise<ThreadMessage> {
  delivery.update((all) => ({ ...all, [message.id]: "sending" }));
  let saved: ThreadMessage;
  try {
    saved = await post(chatId, message);
  } catch (error) {
    batch(() => {
      delivery.update((all) => ({ ...all, [message.id]: "failed" }));
      sendErrors.update((all) =>
        error instanceof RequestError && error.reason ? { ...all, [chatId]: error.reason } : without(all, chatId),
      );
    });
    throw error;
  }
  batch(() => {
    delivery.update((all) => without(all, message.id));
    dismissSendError(chatId);
  });
  return saved;
}

export function sendMessage(chatId: string, text: string, quote?: Quote): Promise<ThreadMessage | undefined> {
  const trimmed = text.trim();
  if (!trimmed || !chatById(chatId)) return Promise.resolve(undefined);
  const message = written(chatId, trimmed, quote && { id: quote.messageId, preview: quote.preview });
  glide();
  addMessage(chatId, message);
  return deliver(chatId, message);
}

export async function resendMessage(chatId: string, messageId: string): Promise<ThreadMessage | undefined> {
  const message = messagesOf(chatId).find((m) => m.id === messageId);
  return message ? deliver(chatId, message) : undefined;
}

export function discardUnsent(chatId: string, messageId: string): void {
  batch(() => {
    delivery.update((all) => without(all, messageId));
    removeMessage(chatId, messageId);
  });
}

const answering = signal<Readonly<Record<string, string>>>({});
const answerFailures = signal<Readonly<Record<string, RequestError>>>({});
export const answeringOf = (cardId: string): string | undefined => answering()[cardId];
export const answerFailure = (cardId: string): RequestError | undefined => answerFailures()[cardId];
export const dismissAnswerFailure = (cardId: string) => answerFailures.update((all) => without(all, cardId));

export async function answerAsk(chatId: string, card: ThreadMessage, answer: string, instructions?: string): Promise<void> {
  const block = card.blocks.find((b) => b.kind === "ask");
  if (block?.kind !== "ask" || block.answer || answering()[card.id]) return;
  batch(() => {
    answering.update((all) => ({ ...all, [card.id]: answer }));
    dismissAnswerFailure(card.id);
  });
  try {
    const response = await send(`${messagesPath(chatId)}/${encodeURIComponent(card.id)}/answer`, "POST", { actionId: answer }).catch(() => {
      throw new RequestError("network");
    });
    if (!response.ok) throw new RequestError("http", response.status);
    addMessage(chatId, TranscriptDecoder.message(await response.text()));
  } catch (error) {
    answerFailures.update((all) => ({ ...all, [card.id]: error instanceof RequestError ? error : new RequestError("network") }));
    throw error;
  } finally {
    answering.update((all) => without(all, card.id));
  }
  const update = block.instructionUpdate;
  if (update && answer === "allow") await updateBot(update.botId, { instructions: instructions ?? update.after });
}

export async function reactToMessage(chatId: string, messageId: string, emoji: string): Promise<ThreadMessage | undefined> {
  const reaction = written(chatId, emoji, { id: messageId });
  glide();
  batch(() => {
    addMessage(chatId, reaction);
    dismissMessageFailure(messageId);
  });
  try {
    return await post(chatId, reaction);
  } catch (error) {
    batch(() => {
      removeMessage(chatId, reaction.id);
      messageFailures.update((all) => ({
        ...all,
        [messageId]: { error: error instanceof RequestError ? error : new RequestError("network"), action: { react: emoji } },
      }));
    });
    throw error;
  }
}

export async function markMessageUnread(chatId: string, messageId: string): Promise<void> {
  dismissMessageFailure(messageId);
  try {
    await setChat(chatId, { unread: true, unreadMarker: messageId });
  } catch (error) {
    messageFailures.update((all) => ({
      ...all,
      [messageId]: { error: error instanceof RequestError ? error : new RequestError("network"), action: { unread: true } },
    }));
    throw error;
  }
}
