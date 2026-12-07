import { cleanup, effect, LayoutAnimation, reduceMotion, signal } from "nsh";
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
import { allBots, botById, GROUP_MEMBER_MAX, updateBot } from "../bots";
import { type Bot } from "../bots";
import { send } from "../../lib/api";
import { fixtures } from "../../lib/fixtures";
import { newId } from "../../lib/id";
import { dismiss, failedOp, onConfirmed, pendingOp, track } from "../../lib/ops";
import { chats as storedChats, sections } from "../../lib/sidebar";
import { addMessage, addStandIn, forgetTranscripts, messagesPath, openTranscript, removeMessage } from "../../lib/transcripts";
import { currentSpaceId } from "../spaces";
import { quoteOf, spokenText } from "./transcript";

export type { AskAction, AskBlock, Chat, MessageBlock, Run, RunStatus, Section, ThreadMessage } from "pairidaeza/native";

export const GROUP_NAME_MAX_LENGTH = 80;

/** A bot's own chat (its id is the bot's) shows the bot's name, as the server titles it: a rename writes only the bot. */
const chats = () => {
  const names = new Map(allBots().map((b) => [b.id, b.name]));
  return storedChats().map((c) => {
    const name = names.get(c.id);
    return name === undefined || name === c.title ? c : { ...c, title: name };
  });
};
const runs = fixtures.field("runs");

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

/** Every run, newest first (tracked where read). */
export const allRuns = () => runs();

/** A chat's newest run, or undefined (tracked where read). */
export const latestRun = (chatId: string) => runs().find((r) => r.chatId === chatId);

const chatPath = (id: string) => `/api/v1/chats/${encodeURIComponent(id)}`;
const sectionPath = (id: string) => `/api/v1/sections/${encodeURIComponent(id)}`;

/** Throws once the request failed, after `undo` put back what the screen showed ahead of it. */
async function confirmed(request: Promise<Response>, failure: string, undo: () => void = () => {}): Promise<Response> {
  let response: Response;
  try {
    response = await request;
  } catch (error) {
    undo();
    throw error;
  }
  if (!response.ok) {
    undo();
    throw new Error(`${failure} (HTTP ${response.status})`);
  }
  return response;
}

/** One write at a time, in the order made: a chat's state goes whole, so two in flight could land the older one last. */
let writes: Promise<void> = Promise.resolve();
function queued<T>(work: () => Promise<T>): Promise<T> {
  const run = writes.then(work);
  writes = run.then(
    () => {},
    () => {},
  );
  return run;
}

/** What the server keeps about a chat for the user. */
const stateOf = (chat: Chat) => ({
  pinned: chat.pinned ?? false,
  archived: chat.archived ?? false,
  unread: chat.unread ?? false,
  unreadMarker: chat.unreadMarker ?? null,
  snoozedUntil: chat.snoozedUntil ?? null,
  sectionId: chat.sectionId ?? null,
});

/** A change to one chat: it shows at once, is saved as the chat's state, and goes back if the save fails. */
function setChat(kind: string, id: string, patch: Partial<Chat>, target = id): Promise<void> {
  const before = storedChats().find((c) => c.id === id);
  if (!before) return Promise.resolve();
  const undo: Partial<Chat> = Object.fromEntries((Object.keys(patch) as (keyof Chat)[]).map((key) => [key, before[key]]));
  storedChats.update((all) => all.map((c) => (c.id === id ? { ...c, ...patch } : c)));
  return track({ kind, target }, () =>
    queued(async () => {
      const current = storedChats().find((c) => c.id === id);
      // Deleted meanwhile: nothing left to save.
      if (!current) return;
      await confirmed(send(`${chatPath(id)}/state`, "PUT", stateOf(current)), "Saving chat failed", () =>
        storedChats.update((all) => all.map((c) => (c.id === id ? { ...c, ...undo } : c))),
      );
    }),
  );
}

export const setChatPinned = (id: string, pinned: boolean) => setChat("chat.pin", id, { pinned });
export const setChatUnread = (id: string, unread: boolean) => setChat("chat.unread", id, { unread });
export const setChatArchived = (id: string, archived: boolean) => setChat("chat.archive", id, { archived, pinned: false });
export const setChatSection = (id: string, sectionId: string | null) => setChat("chat.section", id, { sectionId, pinned: false });

/** Opening a chat reads it and ends a finished snooze. */
export function markOpened(id: string): Promise<void> {
  const chat = chatById(id);
  // Nothing changes: no write, so the sidebar does not regroup.
  if (!chat || (!chat.unread && !hasWoken(chat) && !chat.unreadMarker)) return Promise.resolve();
  const now = Date.now();
  const snoozedUntil = chat.snoozedUntil != null && chat.snoozedUntil <= now ? null : chat.snoozedUntil;
  return setChat("chat.open", id, { unread: false, unreadMarker: null, snoozedUntil });
}

/** Marks a chat unread from one message on: the sidebar shows it unread and a divider shows before the message. */
export const markMessageUnread = (chatId: string, messageId: string): Promise<void> =>
  setChat("message.markUnread", chatId, { unread: true, unreadMarker: messageId }, messageId);

/** Snoozes a chat until `until` (ms), or wakes it with null; the list redraws when it wakes. */
export const snoozeChat = (id: string, until: number | null) => setChat("chat.snooze", id, { snoozedUntil: until, pinned: false });

/** Adds a section at the end of a space's sections (and moves `chatId` into it); resolves with it once saved. */
export function createSection(name: string, options: { spaceId?: string; chatId?: string } = {}): Promise<Section> {
  const spaceId = options.spaceId ?? currentSpaceId();
  const { chatId } = options;
  return track({ kind: "section.create", target: spaceId }, async () => {
    const response = await confirmed(send("/api/v1/sections", "POST", { spaceId, name: name.trim() }), "Creating section failed");
    const section = ChatDecoder.section(await response.text());
    sections.update((all) => [...all, section]);
    // The move is a chat operation of its own: its failure shows under the chat's row.
    if (chatId) void setChat("chat.section", chatId, { sectionId: section.id, pinned: false });
    return section;
  });
}

/** Moves `sourceId` to `targetId`'s place in the order (array order is the sidebar order). */
export function reorderChat(sourceId: string, targetId: string): Promise<void> {
  const before = storedChats();
  const next = [...before];
  const from = next.findIndex((c) => c.id === sourceId);
  const to = next.findIndex((c) => c.id === targetId);
  if (from < 0 || to < 0 || from === to) return Promise.resolve();
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  storedChats.set(next);
  return track({ kind: "chat.reorder", target: sourceId }, () =>
    queued(async () => {
      await confirmed(send("/api/v1/chats/order", "PUT", { chatIds: storedChats().map((c) => c.id) }), "Saving order failed", () =>
        storedChats.set(before),
      );
    }),
  );
}

/** Bots whose own chat is in `spaceId`, not archived (tracked where read). */
export const botsInSpace = (spaceId: string) =>
  allBots().filter((b) => chats().some((c) => c.id === b.id && c.spaceId === spaceId && !c.archived));

// Group chats

/** Creates a group chat of 2–10 bots at the top of the list; resolves with it once saved. */
export function createGroup(name: string, botIds: string[]): Promise<Chat> {
  const spaceId = currentSpaceId();
  const body = { spaceId, name: name.trim(), botIds: [...new Set(botIds)].slice(0, GROUP_MEMBER_MAX) };
  return track({ kind: "group.create", target: spaceId }, async () => {
    const response = await confirmed(send("/api/v1/groups", "POST", body), "Creating group failed");
    const chat = ChatDecoder.chat(await response.text());
    storedChats.update((all) => [chat, ...all.filter((c) => c.id !== chat.id)]);
    return chat;
  });
}

/** Adds a bot to a group chat, up to the limit; a bot already in it changes nothing. */
export function joinGroup(groupId: string, botId: string): Promise<void> {
  const group = storedChats().find((c) => c.id === groupId);
  if (!group || group.botIds.includes(botId) || group.botIds.length >= GROUP_MEMBER_MAX) return Promise.resolve();
  return track({ kind: "group.join", target: groupId }, async () => {
    const response = await confirmed(send(`/api/v1/groups/${encodeURIComponent(groupId)}/bots`, "POST", { botId }), "Joining group failed");
    const joined = ChatDecoder.chat(await response.text());
    storedChats.update((all) => all.map((c) => (c.id === groupId ? joined : c)));
  });
}

/** Renames a section: the name shows at once and goes back if the save fails. */
export function renameSection(id: string, name: string): Promise<void> {
  const before = sections().find((x) => x.id === id);
  if (!before) return Promise.resolve();
  const trimmed = name.trim();
  sections.update((all) => all.map((x) => (x.id === id ? { ...x, name: trimmed } : x)));
  return track({ kind: "section.rename", target: id }, async () => {
    const response = await confirmed(send(sectionPath(id), "PUT", { name: trimmed }), "Renaming section failed", () =>
      sections.update((all) => all.map((x) => (x.id === id ? before : x))),
    );
    const saved = ChatDecoder.section(await response.text());
    sections.update((all) => all.map((x) => (x.id === id ? saved : x)));
  });
}

/** Removes a section; its chats return to Chats. */
export const deleteSection = (id: string): Promise<void> =>
  track({ kind: "section.delete", target: id }, async () => {
    const response = await send(sectionPath(id), "DELETE");
    if (!response.ok && response.status !== 404) throw new Error(`Deleting section failed (HTTP ${response.status})`);
    sections.update((all) => all.filter((x) => x.id !== id));
    storedChats.update((all) => all.map((c) => (c.sectionId === id ? { ...c, sectionId: null } : c)));
  });

/** Empties a chat's transcript in one request; the bot and its settings stay. The server removes what the caller may delete (a bot's, the application's, their own); what is left is read again. */
export const clearHistory = (id: string): Promise<void> =>
  track({ kind: "chat.clearHistory", target: id }, async () => {
    const response = await send(messagesPath(id), "DELETE");
    if (!response.ok) throw new Error(`Clearing history failed (HTTP ${response.status})`);
    forgetTranscripts(new Set([id]));
    await openTranscript(id);
  });

/** Deletes a group chat, then the runs that were filed under it; a bot's own chat goes with its bot (`deleteBot`). */
export const deleteChat = (id: string): Promise<void> =>
  track({ kind: "chat.delete", target: id }, async () => {
    const response = await send(chatPath(id), "DELETE");
    if (!response.ok && response.status !== 404) throw new Error(`Deleting chat failed (HTTP ${response.status})`);
    storedChats.update((all) => all.filter((c) => c.id !== id));
    await fixtures.commit({ kind: "chat.delete.cleanup", target: id, values: { runs: runs().filter((r) => r.chatId !== id) } });
  });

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

/**
 * Shows `message` at once, then saves it: the saved message takes its place. A message that is kept stays on screen when saving fails,
 * "Not sent." with Retry (the same message again: the server stores an id once) and Delete; one that is not kept goes, and Try again
 * puts it back. The server's answer is the only place a message's time and quote come from.
 */
function post(chatId: string, message: ThreadMessage, op: { kind: string; target: string; keep: boolean }): Promise<ThreadMessage> {
  glide();
  addMessage(chatId, message);
  const attempt = (): Promise<ThreadMessage> =>
    track(
      {
        kind: op.kind,
        target: op.target,
        retry: async () => {
          if (!op.keep) addMessage(chatId, message);
          await attempt();
        },
      },
      async () => {
        try {
          const response = await send(messagesPath(chatId), "POST", {
            id: message.id,
            blocks: message.blocks,
            replyToMessageId: message.replyToMessageId,
          });
          if (!response.ok) throw new Error(`Sending failed (HTTP ${response.status})`);
          const saved = TranscriptDecoder.message(await response.text());
          addMessage(chatId, saved);
          return saved;
        } catch (error) {
          if (!op.keep) removeMessage(chatId, message.id);
          throw error;
        }
      },
    );
  return attempt();
}

/**
 * Sends a message, quoting `quote` when given; resolves with it once saved. It shows at once ("sending" until then) and a failed one
 * stays in the transcript with Retry. A blank message sends nothing and resolves with nothing.
 */
export function sendMessage(chatId: string, text: string, quote?: Quote): Promise<ThreadMessage | undefined> {
  const trimmed = text.trim();
  if (!trimmed || !chatById(chatId)) return Promise.resolve(undefined);
  const message = written(chatId, trimmed, quote && { id: quote.messageId, preview: quote.preview });
  return post(chatId, message, { kind: "message.send", target: message.id, keep: true });
}

/** Where a message is: on its way, saved, or not sent (tracked where read). */
export const deliveryOf = (messageId: string): "sending" | "sent" | "failed" =>
  pendingOp({ kind: "message.send", target: messageId })
    ? "sending"
    : failedOp({ kind: "message.send", target: messageId })
      ? "failed"
      : "sent";

/** Gives up on a message that was not sent: it leaves the transcript with its note. */
export function discardUnsent(chatId: string, messageId: string): void {
  const record = failedOp({ kind: "message.send", target: messageId });
  if (record) dismiss(record.id);
  removeMessage(chatId, messageId);
}

// The stand-in responder: until the server's bots reply, a bot answers a saved message on this device after a moment. The line is only
// shown (lib/transcripts.ts `addStandIn`): it is never stored or sent, and the next load of the chat does not have it.
onConfirmed<ThreadMessage>("chats/state", "message.send", (message) => {
  setTimeout(() => {
    const botId = chatById(message.threadId)?.botIds[0];
    if (!botId) return;
    glide();
    addStandIn(message.threadId, botId, "on it. I'll report back here when it's done.");
  }, 600);
});

/**
 * Answers a pending card with the action `answer`; answered cards stay as they are. The card spins that answer's button until the
 * server records it. An applied instructions card changes its bot's instructions (`instructions` when the user edited them first).
 */
export function answerAsk(chatId: string, card: ThreadMessage, answer: string, instructions?: string): Promise<void> {
  const block = card.blocks.find((b) => b.kind === "ask");
  if (block?.kind !== "ask" || block.answer) return Promise.resolve();
  const answered = track({ kind: "ask.answer", target: card.id, payload: { op: "ask.answer", answer } }, async () => {
    const response = await send(`${messagesPath(chatId)}/${encodeURIComponent(card.id)}/answer`, "POST", { actionId: answer });
    if (!response.ok) throw new Error(`Answering failed (HTTP ${response.status})`);
    addMessage(chatId, TranscriptDecoder.message(await response.text()));
  });
  // An applied instructions card changes its bot's instructions through the bot's own endpoint, once the answer is saved.
  const update = block.instructionUpdate;
  if (!update || answer !== "allow") return answered;
  return answered.then(() => updateBot(update.botId, { instructions: instructions ?? update.after }));
}

/** Adds a reaction: a message that replies to `messageId` with the emoji alone, shown under that message at once. */
export function reactToMessage(chatId: string, messageId: string, emoji: string): Promise<ThreadMessage | undefined> {
  return post(chatId, written(chatId, emoji, { id: messageId }), { kind: "message.react", target: messageId, keep: false });
}
