// The messages of each chat. The server keeps them (/api/v1/chats/{id}/messages): the app reads the newest page when a chat opens
// and older pages as the reader scrolls up, writes by sending messages, and follows the chat's events (/api/v1/chats/{id}/events)
// while it is open, so bots' replies show as they are written.
import { batch, signal, untracked } from "nsh";
import { type ChatEvent, type RunUpdate, type ThreadMessage, TranscriptDecoder } from "pairidaeza/native";
import { RequestError, send, sessionUser } from "./auth";

/** How many messages one request reads. */
const PAGE_SIZE = 50;

/** How long a chat waits before it follows its events again after the stream ended or failed. */
const RECONNECT_MS = 3000;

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

/** A reply a bot is writing: its text so far, until the reply's message arrives. */
interface LiveReply {
  botId: string;
  text: string;
  /** When the app first heard of it, as an RFC 3339 timestamp. */
  since: string;
}

/** The replies bots are writing, by chat id, then by run id. */
const live = signal<Readonly<Record<string, Readonly<Record<string, LiveReply>>>>>({});

/** Each chat's newest run, when it failed, until the person dismisses it or a run starts again. */
const failedRuns = signal<Readonly<Record<string, RunUpdate>>>({});

/** Each chat's run its events reported last, so what lists runs (a routine's history) reads them again as they change. */
const lastRuns = signal<Readonly<Record<string, RunUpdate>>>({});

/** The run a chat's events reported last (tracked where read). */
export const lastRunOf = (chatId: string): RunUpdate | undefined => lastRuns()[chatId];

/** Where a chat's reads stand, by chat id: the newest page or an older one on its way, or the last one failed. A chat with no entry
 * has nothing on its way. */
export type TranscriptLoad = "loading" | "older" | "failed" | "olderFailed";
const loads = signal<Readonly<Record<string, TranscriptLoad>>>({});

/** What a chat's reads are doing (tracked where read). */
export const loadOf = (chatId: string): TranscriptLoad | undefined => loads()[chatId];

const without = <V>(all: Readonly<Record<string, V>>, id: string): Record<string, V> =>
  Object.fromEntries(Object.entries(all).filter(([key]) => key !== id));

function setLoad(chatId: string, load: TranscriptLoad | null): void {
  loads.update((all) => (load === null ? without(all, chatId) : { ...without(all, chatId), [chatId]: load }));
}
/** Dismisses a failed read without changing an in-flight request. */
export function dismissLoad(chatId: string): void {
  const load = loads()[chatId];
  if (load === "failed" || load === "olderFailed") setLoad(chatId, null);
}

/** Lets go of every chat's messages: a new workspace load starts from the server's. */
export function clearTranscripts(): void {
  batch(() => {
    transcripts.set({});
    live.set({});
    failedRuns.set({});
    lastRuns.set({});
    loads.set({});
  });
}

export const messagesPath = (chatId: string) => `/api/v1/chats/${encodeURIComponent(chatId)}/messages`;

/** The identifiers are UUIDv7s, so their order is the order the messages were written. */
const byId = (a: ThreadMessage, b: ThreadMessage) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0);

/** `incoming` among `held`, oldest first: a message with a held message's id replaces it. */
const merged = (held: readonly ThreadMessage[], incoming: readonly ThreadMessage[]): ThreadMessage[] => {
  const ids = new Set(incoming.map((m) => m.id));
  return [...held.filter((m) => !ids.has(m.id)), ...incoming].sort(byId);
};

/** A chat's messages, oldest first, with the replies bots are writing in their place (tracked where read). A reply being written
 * shows as the bot's message under its run's id, which sorts after the message the run answers. */
export function messagesOf(chatId: string): readonly ThreadMessage[] {
  const held = transcripts()[chatId]?.messages ?? [];
  const writing = Object.entries(live()[chatId] ?? {}).map(([runId, reply]): ThreadMessage => ({
    id: runId,
    threadId: chatId,
    role: "bot",
    blocks: [{ kind: "text", text: reply.text || "…" }],
    botId: reply.botId,
    mine: false,
    createdAt: reply.since,
  }));
  return writing.length === 0 ? held : [...held, ...writing].sort(byId);
}

/** Whether a message is a reply still being written: the server has no such message yet, so it takes no reply, reaction or unread
 * mark (tracked where read). */
export const isLive = (chatId: string, messageId: string): boolean => !!live()[chatId]?.[messageId];

/** The chat's newest run, when it failed and the person has not dismissed it (tracked where read). */
export const failedRunOf = (chatId: string): RunUpdate | undefined => failedRuns()[chatId];

/** Dismisses a chat's failed run. */
export const dismissFailedRun = (chatId: string): void => failedRuns.update((all) => without(all, chatId));

/** Runs a failed run's reply again; the run's events show how it goes. */
export async function retryRun(chatId: string, runId: string): Promise<void> {
  const response = await send(`/api/v1/chats/${encodeURIComponent(chatId)}/runs/${encodeURIComponent(runId)}/retry`, "POST");
  if (!response.ok) throw new RequestError("http", response.status);
  dismissFailedRun(chatId);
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
  batch(() => {
    transcripts.update(kept);
    live.update(kept);
    failedRuns.update(kept);
    lastRuns.update(kept);
  });
}

/** Writes the reply run `runId` is writing in `chatId`; null drops it. */
function setReply(chatId: string, runId: string, change: (reply: LiveReply | undefined) => LiveReply | null): void {
  live.update((all) => {
    const replies = all[chatId] ?? {};
    const next = change(replies[runId]);
    const rest = without(replies, runId);
    return { ...all, [chatId]: next === null ? rest : { ...rest, [runId]: next } };
  });
}

/** Drops the replies of `chatId` that `done` says have ended. */
function endReplies(chatId: string, done: (runId: string, reply: LiveReply) => boolean): void {
  const replies = untracked(live)[chatId];
  if (!replies || !Object.entries(replies).some(([runId, reply]) => done(runId, reply))) return;
  live.update((all) => ({ ...all, [chatId]: Object.fromEntries(Object.entries(replies).filter(([runId, reply]) => !done(runId, reply))) }));
}

const started = (botId: string) => (reply: LiveReply | undefined) => reply ?? { botId, text: "", since: new Date().toISOString() };

/** Shows where a run is: a working run's reply is on its way, a failed one's error shows until a run starts again. */
function showRun(chatId: string, run: RunUpdate): void {
  batch(() => {
    if (run.working) {
      setReply(chatId, run.id, started(run.botId));
      dismissFailedRun(chatId);
    } else {
      endReplies(chatId, (runId) => runId === run.id);
    }
    if (run.status === "failed" && run.error) failedRuns.update((all) => ({ ...all, [chatId]: run }));
    lastRuns.update((all) => ({ ...all, [chatId]: run }));
  });
}

/** One page of a chat, oldest first, where the page before it starts (null on the oldest page), the chat's event cursor when the
 * page was read, its runs that work or wait, and its newest run when that failed. */
export interface TranscriptPage {
  messages: ThreadMessage[];
  older: string | null;
  cursor: number;
  runs: RunUpdate[];
  failedRun: RunUpdate | null;
}

/** Reads one page; `before` is the message the page precedes. */
export async function readPage(chatId: string, before: string | null): Promise<TranscriptPage> {
  const query = `limit=${PAGE_SIZE}${before === null ? "" : `&before=${encodeURIComponent(before)}`}`;
  const response = await send(`${messagesPath(chatId)}?${query}`, "GET");
  if (!response.ok) throw new Error(`Loading messages failed (HTTP ${response.status})`);
  const page = TranscriptDecoder.page(await response.text());
  return {
    messages: [...page.messages].reverse(),
    older: page.nextCursor ?? null,
    cursor: page.cursor,
    runs: page.runs,
    failedRun: page.failedRun ?? null,
  };
}

/**
 * Reads a chat's newest page when it opens, and again whenever it reopens: what came since joins the held messages, and the chat's
 * working runs and failed run show. A chat that was only sent to before takes the page's cursor. Resolves with the chat's event
 * cursor when the page was read. shortcut: more than a page of messages arriving while the chat is not followed leaves a gap the
 * reader's scroll never fills; upgrade when a chat is followed while closed.
 */
export async function openTranscript(chatId: string): Promise<number> {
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
  if (sessionUser() !== owner) return page.cursor;
  batch(() => {
    hold(chatId, (held) => ({
      messages: merged(held.messages, page.messages),
      older: held.loaded ? held.older : page.older,
      loaded: true,
    }));
    const working = new Set(page.runs.filter((run) => run.working).map((run) => run.id));
    endReplies(chatId, (runId) => !working.has(runId));
    for (const run of page.runs) showRun(chatId, run);
    if (page.failedRun) showRun(chatId, page.failedRun);
  });
  return page.cursor;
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

/** Shows what one of the chat's events says happened. */
function heard(chatId: string, event: ChatEvent): void {
  switch (event.kind) {
    case "message": {
      const message = event.message;
      batch(() => {
        addMessage(chatId, message);
        // The reply's message takes the place of the text its bot was writing.
        if (message.role === "bot") endReplies(chatId, (_, reply) => reply.botId === message.botId);
      });
      return;
    }
    case "progress":
      setReply(chatId, event.runId, (reply) => {
        const current = started(event.botId)(reply);
        return { ...current, text: current.text + event.delta };
      });
      return;
    case "thinking":
      setReply(chatId, event.runId, started(event.botId));
      return;
    case "run":
      showRun(chatId, event.run);
      return;
    case "cleared":
      forgetTranscripts(new Set([chatId]));
      void openTranscript(chatId).catch(() => {});
      return;
  }
}

/** The `data` of one server-sent event frame, or null for a frame without data (the stream's keep-alive comments). */
function frameData(frame: string): string | null {
  const lines = frame.split("\n").filter((line) => line.startsWith("data:"));
  return lines.length === 0 ? null : lines.map((line) => line.slice(line.startsWith("data: ") ? 6 : 5)).join("\n");
}

/** Follows the chat's events after `after` until the stream ends; resolves with the cursor of the last event heard. */
async function followEvents(chatId: string, after: number, abort: AbortSignal): Promise<number> {
  const owner = sessionUser();
  const path = `/api/v1/chats/${encodeURIComponent(chatId)}/events?after=${after}`;
  const response = await send(path, "GET", undefined, abort);
  if (!response.ok || response.body === null) throw new RequestError("http", response.status);
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let buffered = "";
  let cursor = after;
  for (;;) {
    const chunk = await reader.read();
    if (chunk.done) return cursor;
    buffered += decoder.decode(chunk.value, { stream: true }).replaceAll("\r\n", "\n");
    for (let end = buffered.indexOf("\n\n"); end >= 0; end = buffered.indexOf("\n\n")) {
      const data = frameData(buffered.slice(0, end));
      buffered = buffered.slice(end + 2);
      if (data === null || sessionUser() !== owner) continue;
      const event = TranscriptDecoder.event(data);
      cursor = event.cursor;
      heard(chatId, event);
    }
  }
}

/**
 * Reads a chat's newest page and follows its events until the returned function stops it: messages, the replies bots are writing,
 * and runs that fail show as they happen. A stream that ends or fails is followed again after the last event it heard.
 */
export function followTranscript(chatId: string): () => void {
  const abort = new AbortController();
  void (async () => {
    let cursor: number | null = null;
    while (!abort.signal.aborted) {
      try {
        cursor ??= await openTranscript(chatId);
        cursor = await followEvents(chatId, cursor, abort.signal);
      } catch {
        // A failed read shows in the chat (`loadOf`); the next attempt follows the pause.
      }
      // Promise.withResolvers is not in the app's runtime types.
      if (!abort.signal.aborted) await new Promise<void>((resolve) => setTimeout(resolve, RECONNECT_MS));
    }
  })();
  return () => abort.abort();
}
