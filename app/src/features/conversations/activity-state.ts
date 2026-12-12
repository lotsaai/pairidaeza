// The space's runs, as the server lists them for Activity (/api/v1/spaces/{id}/runs): those that work or wait, and each chat's latest
// settled one. The chat list reads them while it shows (`useSpaceRuns`), and again whenever the space's change stream
// (/api/v1/spaces/{id}/activity/events) says a run changed status.
import { batch, cleanup, effect, signal, untracked } from "nsh";
import { ActivityDecoder, type RunActivity, type RunState } from "pairidaeza/native";
import { RequestError, send } from "../../lib/auth";

/** How long the chat list waits before it follows the space's changes again after the stream ended or failed. */
const RECONNECT_MS = 3000;

const active = signal<readonly RunActivity[]>([]);
const recent = signal<readonly RunActivity[]>([]);
/** Where the reads stand: the first on its way, the last one answered, or the last one failed (the runs read before stay). */
const reads = signal<"loading" | "ready" | "failed">("loading");
/** Raised by Try again: the reads start over. */
const attempts = signal(0);

/** The runs that work or wait, newest change first (tracked where read). */
export const activeRuns = () => active();

/** Each chat's latest settled run, newest first (tracked where read). */
export const recentRuns = () => recent();

/** Where the reads of the space's runs stand (tracked where read). */
export const runsRead = () => reads();

/** A chat's run the list shows: one that works or waits, else its latest settled one (tracked where read). */
export const latestRun = (chatId: string): RunActivity | undefined =>
  active().find((run) => run.threadId === chatId) ?? recent().find((run) => run.threadId === chatId);

/** Reads both lists again, keeping the filters. */
export const readRunsAgain = () => attempts.update((n) => n + 1);

/** Drops a chat's runs that work or wait at once, as a stop the server took settles them before its change arrives. */
export const forgetActiveRuns = (chatId: string) => active.update((runs) => runs.filter((run) => run.threadId !== chatId));

/** Whether a run of the chat works or waits (tracked where read). */
export const chatRunning = (chatId: string) => active().some((run) => run.threadId === chatId);

async function list(space: string, filter: "active" | "recent", status: RunState | undefined, abort: AbortSignal): Promise<RunActivity[]> {
  const query = `filter=${filter}${status ? `&status=${status}` : ""}`;
  const response = await send(`/api/v1/spaces/${encodeURIComponent(space)}/runs?${query}`, "GET", undefined, abort);
  if (!response.ok) throw new RequestError("http", response.status);
  return ActivityDecoder.runs(await response.text());
}

/** Reads both lists; a failed read keeps the runs read before. */
async function readRuns(space: string, status: RunState | undefined, abort: AbortSignal): Promise<void> {
  try {
    const [working, settled] = await Promise.all([list(space, "active", status, abort), list(space, "recent", status, abort)]);
    if (abort.aborted) return;
    batch(() => {
      active.set(working);
      recent.set(settled);
      reads.set("ready");
    });
  } catch (error) {
    if (abort.aborted) return;
    reads.set("failed");
    throw error;
  }
}

/** Follows the space's changes until the stream ends, reading both lists at each. */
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

/**
 * Reads the space's runs, only those in `status` when one is chosen (both tracked), and reads them again whenever a run of the space
 * changes status, for as long as the calling component lives. A change of space or status, or Try again, starts over.
 */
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
          // A failed read shows in Activity (`runsRead`); the next attempt follows the pause.
        }
        if (!abort.signal.aborted) await new Promise<void>((resolve) => setTimeout(resolve, RECONNECT_MS));
      }
    })();
    cleanup(() => abort.abort());
  });
}
