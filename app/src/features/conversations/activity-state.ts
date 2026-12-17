import { batch, cleanup, effect, signal, untracked } from "nsh";
import { ActivityDecoder, type RunActivity, type RunState } from "pairidaeza/native";
import { RequestError, send } from "../../lib/auth";

const RECONNECT_MS = 3000;

const active = signal<readonly RunActivity[]>([]);
const recent = signal<readonly RunActivity[]>([]);
const reads = signal<"loading" | "ready" | "failed">("loading");
const attempts = signal(0);

export const activeRuns = () => active();

export const recentRuns = () => recent();

export const runsRead = () => reads();

export const latestRun = (chatId: string): RunActivity | undefined =>
  active().find((run) => run.threadId === chatId) ?? recent().find((run) => run.threadId === chatId);

export const readRunsAgain = () => attempts.update((n) => n + 1);

export const forgetActiveRuns = (chatId: string) => active.update((runs) => runs.filter((run) => run.threadId !== chatId));

export const chatRunning = (chatId: string) => active().some((run) => run.threadId === chatId);

async function list(space: string, filter: "active" | "recent", status: RunState | undefined, abort: AbortSignal): Promise<RunActivity[]> {
  const query = `filter=${filter}${status ? `&status=${status}` : ""}`;
  const response = await send(`/api/v1/spaces/${encodeURIComponent(space)}/runs?${query}`, "GET", undefined, abort);
  if (!response.ok) throw new RequestError("http", response.status);
  return ActivityDecoder.runs(await response.text());
}

async function readRuns(space: string, status: RunState | undefined, abort: AbortSignal): Promise<void> {
  const [working, settled] = await Promise.all([list(space, "active", status, abort), list(space, "recent", status, abort)]);
  if (abort.aborted) return;
  batch(() => {
    active.set(working);
    recent.set(settled);
    reads.set("ready");
  });
}

async function followChanges(space: string, status: RunState | undefined, abort: AbortSignal): Promise<void> {
  const response = await send(`/api/v1/spaces/${encodeURIComponent(space)}/activity/events`, "GET", undefined, abort);
  if (!response.ok || response.body === null) throw new RequestError("http", response.status);
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let buffered = "";
  for (;;) {
    const chunk = await reader.read();
    if (chunk.done) return;
    buffered += decoder.decode(chunk.value, { stream: true }).replaceAll("\r\n", "\n");
    let changed = false;
    for (let end = buffered.indexOf("\n\n"); end >= 0; end = buffered.indexOf("\n\n")) {
      // Keep-alive frames are comments; a frame with data is a change.
      changed ||= buffered
        .slice(0, end)
        .split("\n")
        .some((line) => line.startsWith("data:"));
      buffered = buffered.slice(end + 2);
    }
    if (changed) await readRuns(space, status, abort);
  }
}

export function useSpaceRuns(space: () => string, status: () => RunState | undefined): void {
  effect(() => {
    attempts();
    const id = space();
    const only = status();
    const abort = new AbortController();
    untracked(() => reads.set("loading"));
    void (async () => {
      while (!abort.signal.aborted) {
        try {
          await readRuns(id, only, abort.signal);
          await followChanges(id, only, abort.signal);
        } catch {
          if (!abort.signal.aborted) reads.set("failed");
        }
        if (!abort.signal.aborted) await new Promise<void>((resolve) => setTimeout(resolve, RECONNECT_MS));
      }
    })();
    cleanup(() => abort.abort());
  });
}
