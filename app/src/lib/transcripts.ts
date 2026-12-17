import { batch, signal, untracked } from "nsh";
import { type ChatEvent, type RunUpdate, type ThreadMessage, TranscriptDecoder } from "pairidaeza/native";
import { RequestError, send, sessionUser } from "./auth";

const PAGE_SIZE = 50;

const RECONNECT_MS = 3000;

export interface Transcript {
  messages: readonly ThreadMessage[];
  older: string | null;
  loaded: boolean;
}

const transcripts = signal<Readonly<Record<string, Transcript>>>({});

interface LiveReply {
  botId: string;
  text: string;
  since: string;
}

const live = signal<Readonly<Record<string, Readonly<Record<string, LiveReply>>>>>({});

const failedRuns = signal<Readonly<Record<string, RunUpdate>>>({});

const lastRuns = signal<Readonly<Record<string, RunUpdate>>>({});

export const lastRunOf = (chatId: string): RunUpdate | undefined => lastRuns()[chatId];

export type TranscriptLoad = "loading" | "older" | "failed" | "olderFailed";
const loads = signal<Readonly<Record<string, TranscriptLoad>>>({});

export const loadOf = (chatId: string): TranscriptLoad | undefined => loads()[chatId];

const without = <V>(all: Readonly<Record<string, V>>, id: string): Record<string, V> =>
  Object.fromEntries(Object.entries(all).filter(([key]) => key !== id));

function setLoad(chatId: string, load: TranscriptLoad | null): void {
  loads.update((all) => (load === null ? without(all, chatId) : { ...without(all, chatId), [chatId]: load }));
}
export function dismissLoad(chatId: string): void {
  const load = loads()[chatId];
  if (load === "failed" || load === "olderFailed") setLoad(chatId, null);
}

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

const byId = (a: ThreadMessage, b: ThreadMessage) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0);

const merged = (held: readonly ThreadMessage[], incoming: readonly ThreadMessage[]): ThreadMessage[] => {
  const ids = new Set(incoming.map((m) => m.id));
  return [...held.filter((m) => !ids.has(m.id)), ...incoming].sort(byId);
};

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

export const isLive = (chatId: string, messageId: string): boolean => !!live()[chatId]?.[messageId];

export const failedRunOf = (chatId: string): RunUpdate | undefined => failedRuns()[chatId];

export const dismissFailedRun = (chatId: string): void => failedRuns.update((all) => without(all, chatId));

export async function retryRun(chatId: string, runId: string): Promise<void> {
  const response = await send(`/api/v1/chats/${encodeURIComponent(chatId)}/runs/${encodeURIComponent(runId)}/retry`, "POST");
  if (!response.ok) throw new RequestError("http", response.status);
  dismissFailedRun(chatId);
}

function hold(chatId: string, change: (held: Transcript) => Transcript): void {
  transcripts.update((all) => ({ ...all, [chatId]: change(all[chatId] ?? { messages: [], older: null, loaded: false }) }));
}

export const addMessage = (chatId: string, message: ThreadMessage): void =>
  hold(chatId, (held) => ({ ...held, messages: merged(held.messages, [message]) }));

export const removeMessage = (chatId: string, messageId: string): void =>
  hold(chatId, (held) => ({ ...held, messages: held.messages.filter((m) => m.id !== messageId) }));

export function forgetTranscripts(chatIds: ReadonlySet<string>): void {
  const kept = <V>(all: Readonly<Record<string, V>>) => Object.fromEntries(Object.entries(all).filter(([id]) => !chatIds.has(id)));
  batch(() => {
    transcripts.update(kept);
    live.update(kept);
    failedRuns.update(kept);
    lastRuns.update(kept);
  });
}

function setReply(chatId: string, runId: string, change: (reply: LiveReply | undefined) => LiveReply | null): void {
  live.update((all) => {
    const replies = all[chatId] ?? {};
    const next = change(replies[runId]);
    const rest = without(replies, runId);
    return { ...all, [chatId]: next === null ? rest : { ...rest, [runId]: next } };
  });
}

function endReplies(chatId: string, done: (runId: string, reply: LiveReply) => boolean): void {
  const replies = untracked(live)[chatId];
  if (!replies || !Object.entries(replies).some(([runId, reply]) => done(runId, reply))) return;
  live.update((all) => ({ ...all, [chatId]: Object.fromEntries(Object.entries(replies).filter(([runId, reply]) => !done(runId, reply))) }));
}

const started = (botId: string) => (reply: LiveReply | undefined) => reply ?? { botId, text: "", since: new Date().toISOString() };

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

export interface TranscriptPage {
  messages: ThreadMessage[];
  older: string | null;
  cursor: number;
  runs: RunUpdate[];
  failedRun: RunUpdate | null;
}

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

/** shortcut: more than a page of messages arriving while the chat is not followed leaves a gap the reader's scroll never fills;
 * upgrade when a chat is followed while closed. */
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

function heard(chatId: string, event: ChatEvent): void {
  switch (event.kind) {
    case "message": {
      const message = event.message;
      batch(() => {
        addMessage(chatId, message);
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

function frameData(frame: string): string | null {
  const lines = frame.split("\n").filter((line) => line.startsWith("data:"));
  return lines.length === 0 ? null : lines.map((line) => line.slice(line.startsWith("data: ") ? 6 : 5)).join("\n");
}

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

export function followTranscript(chatId: string): () => void {
  const abort = new AbortController();
  void (async () => {
    let cursor: number | null = null;
    while (!abort.signal.aborted) {
      try {
        cursor ??= await openTranscript(chatId);
        cursor = await followEvents(chatId, cursor, abort.signal);
      } catch {
        if (abort.signal.aborted) return;
        cursor = null;
        setLoad(chatId, "failed");
      }
      if (!abort.signal.aborted) await new Promise<void>((resolve) => setTimeout(resolve, RECONNECT_MS));
    }
  })();
  return () => abort.abort();
}
