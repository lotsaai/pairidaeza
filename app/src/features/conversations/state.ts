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

/** A bot's own chat (its id is the bot's) shows the bot's name, as the server titles it: a rename writes only the bot. */
const chats = () => {
  const names = new Map(allBots().map((b) => [b.id, b.name]));
  return storedChats().map((c) => {
    const name = names.get(c.id);
    return name === undefined || name === c.title ? c : { ...c, title: name };
  });
};

/** The longest delay `setTimeout` takes. */
const MAX_TIMEOUT = 2147483647;

/** Now, as of the last wake: what snoozed and woken read. */
const clock = signal(Date.now());

/** Wakes the list when the next snooze ends, for as long as the calling component (the chat list) lives. */
export function useSnoozeClock() {
  effect(() => {
    const now = clock();
    const next = Math.min(...chats().flatMap((c) => (c.snoozedUntil != null && c.snoozedUntil > now ? [c.snoozedUntil] : [])));
    if (!Number.isFinite(next)) return;
    const delay = Math.max(0, next - Date.now());
    // A wait longer than a timer takes wakes the effect early, with the clock at the time it is.
    const id = setTimeout(() => clock.set(delay > MAX_TIMEOUT ? Date.now() : Math.max(Date.now(), next)), Math.min(MAX_TIMEOUT, delay));
    cleanup(() => clearTimeout(id));
  });
}

export const unreadMarker = (chatId: string): string | undefined => chatById(chatId)?.unreadMarker ?? undefined;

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

const chatPath = (id: string) => `/api/v1/chats/${encodeURIComponent(id)}`;
const sectionPath = (id: string) => `/api/v1/sections/${encodeURIComponent(id)}`;

/** Rejects with why `request` failed, after `undo` put back what the screen showed ahead of it. */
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

// Per chat, as data keyed by id (the sidebar's rows are recycled): why its last change failed, and whether it is being cleared or
// deleted.
const chatFailures = signal<Readonly<Record<string, RequestError>>>({});
const removing = signal<ReadonlySet<string>>(new Set());

/** Why a chat's last change failed (tracked where read). */
export const chatFailure = (id: string): RequestError | undefined => chatFailures()[id];
/** Hides a chat's failure. */
export const dismissChatFailure = (id: string) => chatFailures.update((all) => without(all, id));
const failChat = <T>(id: string, error: T) =>
  chatFailures.update((all) => ({ ...all, [id]: error instanceof RequestError ? error : new RequestError("network") }));
/** Whether a chat is being cleared or deleted (with its bot, for a bot's own chat): its row dims (tracked where read). */
export const isChatBusy = (id: string) => removing().has(id) || isDeleting(id);

// A later change to a field prevents an earlier failed request from undoing it.
const chatRevisions = new Map<string, number>();

/** A change to one chat: it shows at once, is saved as the chat's state, and goes back if the save fails; the failure shows under
 * the chat's row. */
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

/** Opening a chat reads it and ends a finished snooze. */
export function markOpened(id: string): Promise<void> {
  const chat = chatById(id);
  // Nothing changes: no write, so the sidebar does not regroup.
  if (!chat || (!chat.unread && !hasWoken(chat) && !chat.unreadMarker)) return Promise.resolve();
  const now = Date.now();
  const snoozedUntil = chat.snoozedUntil != null && chat.snoozedUntil <= now ? null : chat.snoozedUntil;
  return setChat(id, { unread: false, unreadMarker: null, snoozedUntil });
}

/** Snoozes a chat until `until` (ms), or wakes it with null; the list redraws when it wakes. */
export const snoozeChat = (id: string, until: number | null) => setChat(id, { snoozedUntil: until, pinned: false });

/** Adds a section at the end of a space's sections (and moves `chatId` into it); resolves with it once saved. */
export async function createSection(name: string, options: { spaceId?: string; chatId?: string } = {}): Promise<Section> {
  const spaceId = options.spaceId ?? currentSpaceId();
  const { chatId } = options;
  const response = await confirmed(send("/api/v1/sections", "POST", { spaceId, name: name.trim() }));
  const section = ChatDecoder.section(await response.text());
  changeSections((all) => [...all, section]);
  // The move is a chat change of its own: its failure shows under the chat's row.
  if (chatId) setChat(chatId, { sectionId: section.id, pinned: false }).catch(() => {});
  return section;
}

/** Moves `sourceId` to `targetId`'s place in the order (array order is the sidebar order). */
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

/** Bots whose own chat is in `spaceId`, not archived (tracked where read). */
export const botsInSpace = (spaceId: string) =>
  allBots().filter((b) => chats().some((c) => c.id === b.id && c.spaceId === spaceId && !c.archived));

// Group chats

/** Creates a group chat of 2–10 bots at the top of the list; resolves with it once saved. */
export async function createGroup(name: string, botIds: string[]): Promise<Chat> {
  const spaceId = currentSpaceId();
  const body = { spaceId, name: name.trim(), botIds: [...new Set(botIds)].slice(0, GROUP_MEMBER_MAX) };
  const response = await confirmed(send("/api/v1/groups", "POST", body));
  const chat = ChatDecoder.chat(await response.text());
  changeChats((all) => [chat, ...all.filter((c) => c.id !== chat.id)]);
  return chat;
}

/** Adds a bot to a group chat, up to the limit; a bot already in it changes nothing. A failure shows under the group's row. */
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

/** Renames a section: the name shows at once and goes back if the save fails, unless it was renamed again meanwhile. */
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

/** Removes a section; its chats return to Chats. */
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

/** Empties a chat's transcript in one request; the bot and its settings stay. The server removes what the caller may delete (a bot's,
 * the application's, their own); what is left is read again. The row dims until then; a failure shows under it. */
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

/** Stops every run of a chat that works or waits, drops them at once, then reads the space's runs again, so Activity lists them as stopped. */
export async function stopChat(id: string): Promise<void> {
  const response = await send(`${chatPath(id)}/stop`, "POST");
  if (!response.ok) throw new RequestError("http", response.status);
  forgetActiveRuns(id);
  readRunsAgain();
}

/** Deletes a chat once the server has: a bot's own chat with its bot (`deleteBot`), a group chat with its runs. The row dims until
 * then; a failure shows under it. */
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

/** One chat, or undefined (tracked where read). */
export const chatById = (id: string) => chats().find((chat) => chat.id === id);

/** A chat's bots, in the chat's order (tracked where read). */
export const botsOfChat = (chatId: string) =>
  (chatById(chatId)?.botIds ?? []).map((id) => botById(id)).filter((b): b is Bot => b !== undefined);

/** The message a reply quotes: what to send as `replyToMessageId`, who wrote it as the composer names them, and how the sent message shows it. */
export interface Quote {
  messageId: string;
  author: string;
  preview: ReplyPreview;
}

/** Whether the signed-in user wrote the message: the server decides, per caller. */
export const isMine = (message: ThreadMessage): boolean => message.mine;

/** Who wrote a message, or the message a reply quotes, as the transcript names them (tracked where read). */
export function speakerName(source: { role: MessageRole; botId?: string | null; author?: MessageAuthor | null; mine: boolean }): string {
  if (source.role === "bot") return (source.botId ? botById(source.botId)?.name : undefined) ?? "Bot";
  if (source.role === "system") return "System";
  if (source.mine) return "You";
  return source.author?.name ?? "Someone";
}

/** A message as the composer quotes it when replying to it (tracked where read). */
export const quoteOfMessage = (message: ThreadMessage): Quote => ({
  messageId: message.id,
  author: speakerName(message),
  preview: { role: message.role, botId: message.botId, author: message.author, mine: message.mine, text: quoteOf(spokenText(message)) },
});

/** Messages and reactions glide in, and the ones below make room, unless the user asked for less motion. */
function glide(): void {
  if (!reduceMotion())
    LayoutAnimation.configureNext({ duration: 200, create: { type: "easeOut", property: "opacity" }, update: { type: "easeOut" } });
}

/** A message of the user's own, as it shows while it is being sent. `replyTo` is the message it answers, with how the reply shows it. */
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

/** Saves a message the transcript already shows; the saved message takes its place. The server stores an id once, so sending the
 * same message again after a lost answer adds nothing twice. */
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

// Per message, as data keyed by id (the transcript's rows are recycled): where a sent message is, and why a reaction or an unread
// mark from it failed.
const delivery = signal<Readonly<Record<string, "sending" | "failed">>>({});
/** Per chat, the server's words for the last message it refused, shown over the message box. */
const sendErrors = signal<Readonly<Record<string, string>>>({});
/** Why the chat's last message was refused, when the server said (tracked where read). */
export const sendErrorOf = (chatId: string): string | undefined => sendErrors()[chatId];
export const dismissSendError = (chatId: string) => sendErrors.update((all) => without(all, chatId));
const messageFailures = signal<Readonly<Record<string, { error: RequestError; action: { react: string } | { unread: true } }>>>({});

/** Where a message is: on its way, saved, or not sent (tracked where read). */
export const deliveryOf = (messageId: string): "sending" | "sent" | "failed" => delivery()[messageId] ?? "sent";
/** Why a reaction to a message, or marking the chat unread from it, failed (tracked where read). */
export const messageFailure = (messageId: string) => messageFailures()[messageId];
export const dismissMessageFailure = (messageId: string) => messageFailures.update((all) => without(all, messageId));

/** Shows the message at once ("sending" until saved) and saves it; a failed one stays with "Not sent.", Retry and Delete. The bot's
 * reply arrives as the chat's events (lib/transcripts.ts `followTranscript`). */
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

/**
 * Sends a message, quoting `quote` when given; resolves with it once saved. It shows at once ("sending" until then) and a failed one
 * stays in the transcript with Retry. A blank message sends nothing and resolves with nothing.
 */
export function sendMessage(chatId: string, text: string, quote?: Quote): Promise<ThreadMessage | undefined> {
  const trimmed = text.trim();
  if (!trimmed || !chatById(chatId)) return Promise.resolve(undefined);
  const message = written(chatId, trimmed, quote && { id: quote.messageId, preview: quote.preview });
  glide();
  addMessage(chatId, message);
  return deliver(chatId, message);
}

/** Sends a message that was not sent again: the same message, so a save the server got but did not answer is not doubled. */
export async function resendMessage(chatId: string, messageId: string): Promise<ThreadMessage | undefined> {
  const message = messagesOf(chatId).find((m) => m.id === messageId);
  return message ? deliver(chatId, message) : undefined;
}

/** Gives up on a message that was not sent: it leaves the transcript. */
export function discardUnsent(chatId: string, messageId: string): void {
  batch(() => {
    delivery.update((all) => without(all, messageId));
    removeMessage(chatId, messageId);
  });
}

/** Ask cards whose answer is on its way, by card id: the card spins that answer's button and disables the others. */
const answering = signal<Readonly<Record<string, string>>>({});
const answerFailures = signal<Readonly<Record<string, RequestError>>>({});
/** The answer a card is saving, if any (tracked where read). */
export const answeringOf = (cardId: string): string | undefined => answering()[cardId];
/** Why a card's last answer failed (tracked where read). */
export const answerFailure = (cardId: string): RequestError | undefined => answerFailures()[cardId];
export const dismissAnswerFailure = (cardId: string) => answerFailures.update((all) => without(all, cardId));

/**
 * Answers a pending card with the action `answer`; answered cards stay as they are. The card spins that answer's button until the
 * server records it. An applied instructions card changes its bot's instructions (`instructions` when the user edited them first).
 */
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
  // An applied instructions card changes its bot's instructions through the bot's own endpoint, once the answer is saved.
  const update = block.instructionUpdate;
  if (update && answer === "allow") await updateBot(update.botId, { instructions: instructions ?? update.after });
}

/** Adds a reaction: a message that replies to `messageId` with the emoji alone, shown under that message at once. When it fails it
 * goes, and the message it reacted to shows why. */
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

/** Marks a chat unread from one message on: the sidebar shows it unread and a divider shows before the message. A failure shows
 * under the message. */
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
