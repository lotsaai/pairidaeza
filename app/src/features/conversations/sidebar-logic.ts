// The sidebar's rules without any signals, so tests can run them directly: grouping, Activity sections and filters, drag and drop.
import type { Chat, RunActivity, RunState, Section } from "./state";
import type { Space } from "../spaces";

/** Queued work this old counts as stuck. */
export const STUCK_AFTER_MS = 4 * 60 * 60 * 1000;

/** The line a working or stuck chat shows in place of its preview. */
export const WORK_LINE: Partial<Record<RunState, string>> = {
  queued: "Waiting in line…",
  leased: "Working…",
  running: "Working…",
  waitingInput: "Needs an answer",
  waitingTakeover: "Needs you",
  failed: "Error",
};

export const STATUS_LABEL: Record<RunState, string> = {
  queued: "Queued",
  leased: "Starting",
  running: "Running",
  waitingInput: "Needs input",
  waitingTakeover: "Needs takeover",
  completed: "Done",
  failed: "Failed",
  cancelled: "Cancelled",
};

export const STATUS_FILTERS: RunState[] = [
  "running",
  "queued",
  "leased",
  "waitingInput",
  "waitingTakeover",
  "completed",
  "failed",
  "cancelled",
];

export type Attention = "needs_attention" | "working" | "unread" | null;

type Timed = Pick<RunActivity, "status" | "updatedAt">;

/** A question or a forgotten queue wins over work; a failure only matters while its chat is unread. */
export function activityAttention(run: Timed, unread = false, now = Date.now()): Attention {
  const stuck = run.status === "queued" && now - Date.parse(run.updatedAt) >= STUCK_AFTER_MS;
  if (run.status === "waitingInput" || run.status === "waitingTakeover" || stuck) return "needs_attention";
  if (run.status === "queued" || run.status === "leased" || run.status === "running") return "working";
  if (!unread) return null;
  return run.status === "failed" ? "needs_attention" : "unread";
}

/** Activity's sections: one run speaks for each chat (a question first, then live work, then the latest outcome), split into what
 * needs the person, what is running, unread chats (groups first) and the rest. A snoozed chat stays out until it wakes. `chats` are
 * the chats the view lists. */
export function activitySections(input: {
  active: readonly RunActivity[];
  recent: readonly RunActivity[];
  chats: readonly Chat[];
  now: number;
}) {
  const listed = new Map(input.chats.filter((c) => !c.snoozedUntil || c.snoozedUntil <= input.now).map((c) => [c.id, c]));
  const shown = (run: RunActivity) => listed.has(run.threadId);
  const unreadOf = (run: RunActivity) => !!listed.get(run.threadId)?.unread;
  const active = input.active.filter(shown);
  const byChat = new Map<string, RunActivity>();
  const waiting = active.filter((run) => activityAttention(run, false, input.now) === "needs_attention");
  for (const run of [...waiting, ...active, ...input.recent.filter(shown)]) if (!byChat.has(run.threadId)) byChat.set(run.threadId, run);
  const latest = [...byChat.values()];
  const kind = (run: RunActivity) => activityAttention(run, unreadOf(run), input.now);
  const attention = latest.filter((run) => kind(run) === "needs_attention");
  const busy = new Set(attention.map((run) => run.threadId));
  const workingRuns = latest.filter((run) => kind(run) === "working");
  for (const run of workingRuns) busy.add(run.threadId);
  const settled = latest.filter((run) => !busy.has(run.threadId));
  const unread = [...listed.values()].filter((c) => c.unread && !busy.has(c.id));
  return {
    attention,
    working: workingRuns,
    unread: [...unread.filter((c) => c.botIds.length > 1), ...unread.filter((c) => c.botIds.length <= 1)],
    /** Each quiet chat's latest run, unread ones included, for a view that hides the Unread section. */
    settled,
    recent: settled.filter((run) => !unreadOf(run)),
  };
}

export interface ActivityFilters {
  query: string;
  status: RunState | "all";
  /** ISO dates (`2026-11-08`) as typed; one that is not a date filters nothing. */
  from: string;
  to: string;
}

export const emptyFilters = (): ActivityFilters => ({ query: "", status: "all", from: "", to: "" });

const ISO_DAY = /^\d{4}-\d{2}-\d{2}$/u;
const dayStart = (iso: string) => (ISO_DAY.test(iso) ? Date.parse(`${iso}T00:00:00`) : Number.NaN);
const dayEnd = (iso: string) => (ISO_DAY.test(iso) ? Date.parse(`${iso}T23:59:59.999`) : Number.NaN);

/** The filters as they apply: trimmed text, and dates that are dates. */
export function appliedFilters(f: ActivityFilters): ActivityFilters {
  return {
    query: f.query.trim(),
    status: f.status,
    from: Number.isNaN(dayStart(f.from)) ? "" : f.from,
    to: Number.isNaN(dayEnd(f.to)) ? "" : f.to,
  };
}

/** How many filters apply, the search included (the argument is `appliedFilters`). */
export const filterCount = (f: ActivityFilters) => [f.query !== "", f.status !== "all", f.from !== "", f.to !== ""].filter(Boolean).length;

/** Whether the filter fields narrow the runs: a status or a date; the search shows in its own field. */
export const filtersSet = (f: ActivityFilters) => f.status !== "all" || f.from !== "" || f.to !== "";

/** Text as a search compares it: composed, then lowercase (which can make new composed sequences). */
const searchable = (text: string) => text.normalize("NFC").toLowerCase().normalize("NFC");

/** What a search looks in: the bot, the group, both together, and the preview. */
export function searchText(run: Pick<RunActivity, "botName" | "groupName">, preview: string): string {
  const parts = [run.botName];
  if (run.groupName) parts.push(run.groupName, `${run.botName} ${run.groupName}`);
  parts.push(preview);
  return searchable(parts.join(" "));
}

/** Whether a run passes the filters (the argument is `appliedFilters`); `haystack` is `searchText`. A From after To reads as the days
 * between the two. */
export function runMatches(run: Timed, haystack: string, f: ActivityFilters): boolean {
  if (f.query && !haystack.includes(searchable(f.query))) return false;
  if (f.status !== "all" && run.status !== f.status) return false;
  const swap = f.from !== "" && f.to !== "" && f.from > f.to;
  const first = swap ? f.to : f.from;
  const last = swap ? f.from : f.to;
  if (!first && !last) return true;
  const at = Date.parse(run.updatedAt);
  if (Number.isNaN(at)) return false;
  if (first && at < dayStart(first)) return false;
  if (last && at > dayEnd(last)) return false;
  return true;
}

export function clearFilter(f: ActivityFilters, field: "query" | "status" | "from" | "to"): ActivityFilters {
  return { ...f, [field]: field === "status" ? "all" : "" };
}

/** When a run last changed, as Activity says it: "just now", minutes, hours or days ago for a week, then the month and day, with the
 * year when it is not this year. */
export function activityTime(iso: string, locale: string, now = Date.now()): string {
  const at = Date.parse(iso);
  if (Number.isNaN(at)) return "";
  const seconds = Math.floor((now - at) / 1000);
  if (seconds < 60) return "just now";
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  const days = Math.floor(hours / 24);
  if (days < 7) return `${days}d ago`;
  const date = new Date(at);
  const sameYear = date.getFullYear() === new Date(now).getFullYear();
  return date.toLocaleDateString(locale, { month: "short", day: "numeric", ...(sameYear ? {} : { year: "numeric" }) });
}

export interface SidebarGroup {
  /** Folds and keys the header; includes the space once there are several. */
  key: string;
  kind: "pinned" | "section" | "chats" | "empty";
  title: string;
  /** The section's name under the space's, with several spaces. */
  subtitle?: string;
  spaceId: string;
  spaceName: string;
  /** Several spaces: headers carry a lock or the users icon. */
  showLock: boolean;
  shared: boolean;
  /** The section, for a section's group; null otherwise. */
  sectionId: string | null;
  /** The first header of its space carries the space's actions. */
  firstOfSpace: boolean;
  chats: Chat[];
}

/** Per space: Pinned, each section (empty ones too, so chats can move in), then the rest; a space with none keeps one header. Search narrows chats. */
export function sidebarGroups(input: { spaces: Space[]; chats: Chat[]; sections: Section[]; query: string }): SidebarGroup[] {
  const { spaces, query } = input;
  const several = spaces.length > 1;
  return spaces.flatMap((space) => {
    const chats = input.chats.filter((c) => c.spaceId === space.id && (!query || `${c.title} ${c.preview}`.toLowerCase().includes(query)));
    const sections = input.sections.filter((s) => s.spaceId === space.id);
    const known = new Set(sections.map((s) => s.id));
    const base = { spaceId: space.id, spaceName: space.name, showLock: several, shared: space.members.length > 1 };
    const header = (key: string, title: string) => ({
      key: several ? `space:${space.id}:${key}` : key,
      title: several ? space.name : title,
      subtitle: several ? title : undefined,
    });
    const groups: Omit<SidebarGroup, "firstOfSpace">[] = [
      { ...base, ...header("pinned", "Pinned"), kind: "pinned", sectionId: null, chats: chats.filter((c) => c.pinned) },
      ...sections.map((s) => ({
        ...base,
        ...header(`section:${s.id}`, s.name),
        kind: "section" as const,
        sectionId: s.id,
        chats: chats.filter((c) => !c.pinned && c.sectionId === s.id),
      })),
      {
        ...base,
        ...header("chats", "Chats"),
        kind: "chats",
        sectionId: null,
        chats: chats.filter((c) => !c.pinned && !(c.sectionId && known.has(c.sectionId))),
      },
    ];
    const shown = groups.filter((g) => g.chats.length > 0 || (g.kind === "section" && !query));
    if (shown.length === 0) {
      if (query) return [];
      return [
        {
          ...base,
          key: `space:${space.id}:empty`,
          kind: "empty" as const,
          title: space.name,
          sectionId: null,
          firstOfSpace: true,
          chats: [],
        },
      ];
    }
    return shown.map((g, i) => ({ ...g, firstOfSpace: i === 0 }));
  });
}

/** What the dragged row is: a single-bot chat, its place in the list as shown. */
export interface DropSource {
  id: string;
  botId: string;
  spaceId: string;
  pinned: boolean;
  /** The section it shows under; null for Chats. */
  sectionId: string | null;
}

export type DropTarget =
  | { kind: "bot"; id: string; spaceId: string; pinned: boolean; sectionId: string | null }
  | { kind: "group"; id: string; spaceId: string; memberIds: readonly string[] }
  | { kind: "section"; spaceId: string; sectionId: string | null };

export type DropAction =
  | { action: "reorder"; targetId: string }
  | { action: "move"; sectionId: string | null }
  | { action: "join"; groupId: string };

/** What dropping a bot on a row does: reorder among siblings, move to another section, join a group chat; null when refused. Pinned rows only reorder among pinned. */
export function resolveDrop(dragged: DropSource, target: DropTarget, groupMax: number): DropAction | null {
  if (target.spaceId !== dragged.spaceId) return null;
  switch (target.kind) {
    case "bot":
      if (target.id === dragged.id || target.pinned !== dragged.pinned) return null;
      if (dragged.pinned || target.sectionId === dragged.sectionId) return { action: "reorder", targetId: target.id };
      return { action: "move", sectionId: target.sectionId };
    case "section":
      if (dragged.pinned || target.sectionId === dragged.sectionId) return null;
      return { action: "move", sectionId: target.sectionId };
    case "group":
      if (target.memberIds.includes(dragged.botId) || target.memberIds.length >= groupMax) return null;
      return { action: "join", groupId: target.id };
  }
}

/** The row under the pointer: it started at the middle of row `from` and moved `dy` points; `heights` are the rows', in order. */
export function rowAt(heights: number[], from: number, dy: number): number {
  let i = from;
  let y = heights[i] / 2 + dy;
  while (y < 0 && i > 0) y += heights[--i];
  while (i < heights.length - 1 && y >= heights[i]) y -= heights[i++];
  return i;
}
