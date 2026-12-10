// The messages of each chat. The server keeps them (/api/v1/chats/{id}/messages): the app reads the newest page when a chat opens
// and older pages as the reader scrolls up, and writes by sending messages, never through the fixture document.
import { signal, untracked } from "nsh";
import { type ThreadMessage, TranscriptDecoder } from "pairidaeza/native";
import { send } from "./auth";
import { sessionUser } from "./auth";
import { newId } from "./id";

/** How many messages one request reads. */
const PAGE_SIZE = 50;

/** The messages of one chat the app holds. */
export interface Transcript {
  /** Oldest first: the newest page, then every older page read so far, and what this device sent. */
  messages: readonly ThreadMessage[];
  /** The message to pass as `before` for the next older page; null once the oldest message is held. Meaningful once `loaded`. */
  older: string | null;
  /** The newest page was read. */
  loaded: boolean;
}

/** Each chat's messages, by chat id. A chat has an entry from its first read or its first send. */
const transcripts = signal<Readonly<Record<string, Transcript>>>({});

/** What bots "wrote" on this device while they have no server behind them (a greeting, a stand-in reply): never sent, lost on reload. */
const standIns = signal<Readonly<Record<string, readonly ThreadMessage[]>>>({});

/** Where a chat's reads stand, by chat id: the newest page or an older one on its way, or the last one failed. A chat with no entry
 * has nothing on its way. */
export type TranscriptLoad = "loading" | "older" | "failed" | "olderFailed";
const loads = signal<Readonly<Record<string, TranscriptLoad>>>({});

/** What a chat's reads are doing (tracked where read). */
export const loadOf = (chatId: string): TranscriptLoad | undefined => loads()[chatId];

function setLoad(chatId: string, load: TranscriptLoad | null): void {
  loads.update((all) => {
    const rest = Object.fromEntries(Object.entries(all).filter(([id]) => id !== chatId));
    return load === null ? rest : { ...rest, [chatId]: load };
  });
}
/** Dismisses a failed read without changing an in-flight request. */
export function dismissLoad(chatId: string): void {
  const load = loads()[chatId];
  if (load === "failed" || load === "olderFailed") setLoad(chatId, null);
}

/** Lets go of every chat's messages: a new workspace load starts from the server's. */
export function clearTranscripts(): void {
  transcripts.set({});
  standIns.set({});
  loads.set({});
}

export const messagesPath = (chatId: string) => `/api/v1/chats/${encodeURIComponent(chatId)}/messages`;

/** The identifiers are UUIDv7s, so their order is the order the messages were written. */
const byId = (a: ThreadMessage, b: ThreadMessage) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0);

/** `incoming` among `held`, oldest first: a message with a held message's id replaces it. */
const merged = (held: readonly ThreadMessage[], incoming: readonly ThreadMessage[]): ThreadMessage[] => {
  const ids = new Set(incoming.map((m) => m.id));
  return [...held.filter((m) => !ids.has(m.id)), ...incoming].sort(byId);
};

/** A chat's messages, oldest first, with the lines bots wrote on this device in their place (tracked where read). */
export function messagesOf(chatId: string): readonly ThreadMessage[] {
  const held = transcripts()[chatId]?.messages ?? [];
  const extra = standIns()[chatId];
  return extra ? [...held, ...extra].sort(byId) : held;
}

function hold(chatId: string, change: (held: Transcript) => Transcript): void {
  transcripts.update((all) => ({ ...all, [chatId]: change(all[chatId] ?? { messages: [], older: null, loaded: false }) }));
}

/** Shows `message` in its chat now, in its place by id; a held message with its id gives way. */
export const addMessage = (chatId: string, message: ThreadMessage): void =>
  hold(chatId, (held) => ({ ...held, messages: merged(held.messages, [message]) }));

/** Takes a message out of its chat's transcript. */
export const removeMessage = (chatId: string, messageId: string): void =>
  hold(chatId, (held) => ({ ...held, messages: held.messages.filter((m) => m.id !== messageId) }));

/** Lets go of what the app holds of chats that no longer exist, or whose messages are read again. */
export function forgetTranscripts(chatIds: ReadonlySet<string>): void {
  const kept = <V>(all: Readonly<Record<string, V>>) => Object.fromEntries(Object.entries(all).filter(([id]) => !chatIds.has(id)));
  transcripts.update(kept);
  standIns.update(kept);
}

/** One page of a chat, oldest first, and where the page before it starts (null on the oldest page). */
export interface TranscriptPage {
  messages: ThreadMessage[];
  older: string | null;
}

/** Reads one page; `before` is the message the page precedes. */
export async function readPage(chatId: string, before: string | null): Promise<TranscriptPage> {
  const query = `limit=${PAGE_SIZE}${before === null ? "" : `&before=${encodeURIComponent(before)}`}`;
  const response = await send(`${messagesPath(chatId)}?${query}`, "GET");
  if (!response.ok) throw new Error(`Loading messages failed (HTTP ${response.status})`);
  const page = TranscriptDecoder.page(await response.text());
  return { messages: [...page.messages].reverse(), older: page.nextCursor ?? null };
}

/**
 * Reads a chat's newest page when it opens, and again whenever it reopens: what came since joins the held messages. A chat that was
 * only sent to before takes the page's cursor. shortcut: more than a page of messages arriving while the chat is held leaves a gap
 * the reader's scroll never fills; upgrade when other writers (several people, running bots) exist.
 */
export async function openTranscript(chatId: string): Promise<void> {
  const owner = sessionUser();
  setLoad(chatId, "loading");
  let page: TranscriptPage;
  try {
    page = await readPage(chatId, null);
  } catch (error) {
    setLoad(chatId, "failed");
    throw error;
  }
  setLoad(chatId, null);
  // Signed out meanwhile: there is nobody to show it to.
  if (sessionUser() !== owner) return;
  hold(chatId, (held) => ({
    messages: merged(held.messages, page.messages),
    older: held.loaded ? held.older : page.older,
    loaded: true,
  }));
}

/** Reads the page before the oldest held message and puts it above; nothing while one is on its way or the oldest message is held. */
export async function loadOlder(chatId: string): Promise<void> {
  const held = untracked(transcripts)[chatId];
  const before = held?.older ?? null;
  if (!held?.loaded || before === null || untracked(loads)[chatId] === "older") return;
  const owner = sessionUser();
  setLoad(chatId, "older");
  let page: TranscriptPage;
  try {
    page = await readPage(chatId, before);
  } catch (error) {
    setLoad(chatId, "olderFailed");
    throw error;
  }
  setLoad(chatId, null);
  if (sessionUser() !== owner) return;
  hold(chatId, (current) => ({ ...current, messages: merged(current.messages, page.messages), older: page.older }));
}

/** Shows a line a bot "wrote" in `chatId` (see `standIns`). */
export function addStandIn(chatId: string, botId: string, text: string): void {
  const line: ThreadMessage = {
    id: newId(),
    threadId: chatId,
    role: "bot",
    blocks: [{ kind: "text", text }],
    botId,
    mine: false,
    createdAt: new Date().toISOString(),
  };
  standIns.update((all) => ({ ...all, [chatId]: [...(all[chatId] ?? []), line] }));
}

/** Whether a message is one of those lines: the server has no such message, so it takes no reply, reaction or unread mark (tracked where read). */
export const isStandIn = (chatId: string, messageId: string): boolean => !!standIns()[chatId]?.some((m) => m.id === messageId);
