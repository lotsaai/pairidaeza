import { cleanup, effect, resource } from "nsh";
import { ActivityDecoder, type RunActivity, type RunState } from "pairidaeza/native";
import { RequestError, send, sessionUser } from "../../lib/auth";
import { currentSpaceId } from "../spaces";
import { activityFilters } from "./sidebar";

const RECONNECT_MS = 3000;

type Runs = { active: RunActivity[]; recent: RunActivity[] };

// The current space's runs under the activity filter's status.
const read = resource(
  () => {
    const space = sessionUser() && currentSpaceId();
    if (!space) return null;
    const status = activityFilters().status;
    return { space, status: status === "all" ? undefined : status };
  },
  ({ space, status }, { signal: abort }) => readRuns(space, status, abort),
);

export const activeRuns = (): readonly RunActivity[] => read()?.active ?? [];

export const recentRuns = (): readonly RunActivity[] => read()?.recent ?? [];

export function runsRead(): "loading" | "ready" | "failed" {
  if (read.state() === "errored") return "failed";
  return read() === undefined ? "loading" : "ready";
}

export const latestRun = (chatId: string): RunActivity | undefined =>
  activeRuns().find((run) => run.threadId === chatId) ?? recentRuns().find((run) => run.threadId === chatId);

export const readRunsAgain = () => read.refetch();

export function forgetActiveRuns(chatId: string): void {
  const current = read();
  if (current) read.mutate({ ...current, active: current.active.filter((run) => run.threadId !== chatId) });
}

export const chatRunning = (chatId: string) => activeRuns().some((run) => run.threadId === chatId);

async function list(space: string, filter: "active" | "recent", status: RunState | undefined, abort: AbortSignal): Promise<RunActivity[]> {
  const query = `filter=${filter}${status ? `&status=${status}` : ""}`;
  const response = await send(`/api/v1/spaces/${encodeURIComponent(space)}/runs?${query}`, "GET", undefined, abort);
  if (!response.ok) throw new RequestError("http", response.status);
  return ActivityDecoder.runs(await response.text());
}

async function readRuns(space: string, status: RunState | undefined, abort: AbortSignal): Promise<Runs> {
  const [active, recent] = await Promise.all([list(space, "active", status, abort), list(space, "recent", status, abort)]);
  return { active, recent };
}

async function followChanges(space: string, abort: AbortSignal, changed: () => void): Promise<void> {
  const response = await send(`/api/v1/spaces/${encodeURIComponent(space)}/activity/events`, "GET", undefined, abort);
  if (!response.ok || response.body === null) throw new RequestError("http", response.status);
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let buffered = "";
  for (;;) {
    const chunk = await reader.read();
    if (chunk.done) return;
    buffered += decoder.decode(chunk.value, { stream: true }).replaceAll("\r\n", "\n");
    let seen = false;
    for (let end = buffered.indexOf("\n\n"); end >= 0; end = buffered.indexOf("\n\n")) {
      // Keep-alive frames are comments; a frame with data is a change.
      seen ||= buffered
        .slice(0, end)
        .split("\n")
        .some((line) => line.startsWith("data:"));
      buffered = buffered.slice(end + 2);
    }
    if (seen) changed();
  }
}

/** Reads the current space's runs again whenever its change stream says they changed, while the caller lives. */
export function useRunChanges(): void {
  effect(() => {
    const id = currentSpaceId();
    if (!id) return;
    const abort = new AbortController();
    void (async () => {
      while (!abort.signal.aborted) {
        try {
          await followChanges(id, abort.signal, () => read.refetch());
        } catch {
          // The stream dropped: read again once it is back, so no change in between is missed.
        }
        if (abort.signal.aborted) return;
        await new Promise<void>((resolve) => setTimeout(resolve, RECONNECT_MS));
        if (!abort.signal.aborted) read.refetch();
      }
    })();
    cleanup(() => abort.abort());
  });
}
