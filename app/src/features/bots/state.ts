import { batch, cleanup, type InitializedResource, type Resource, resource, signal } from "nsh";
import {
  type Bootstrap,
  BotDecoder,
  type Chat,
  type ModelThinkingLevel,
  type Page,
  type Routine,
  type RoutineRun,
} from "pairidaeza/native";
import { RequestError, refusedWith, send, sessionUser, type User } from "../../lib/auth";
import { workspace } from "../../lib/fixtures";
import { changeChats, chats, takeCurrentChats } from "../../lib/sidebar";
import { forgetTranscripts } from "../../lib/transcripts";
import { artifactsWithout, showArtifacts } from "../artifacts";
import { currentSpaceId } from "../spaces";
import { type Bot, type BotDefinition, definition, newDefinition } from "./definition";

export type { Page, Routine, RoutineRun } from "pairidaeza/native";
export type { Bot, BotDefinition, ComputerMode } from "./definition";

/** Group chats hold this many bots. */
export const GROUP_MEMBER_MIN = 2;
export const GROUP_MEMBER_MAX = 10;

/** Body colors a new bot can take. */
export const botColors = ["#3EC5A8", "#F5A03C", "#6A6BF5", "#9B5CF6", "#3B82F6", "#F2622A", "#D9508A"];

/** Where one bot's writes stand: the revision its next PUT carries, whether edits wait to be sent, the loop sending them, a lost race, and
 * the bot as the server last saved it. */
interface BotWrite {
  revision: number;
  pending: boolean;
  /** The loop is running. */
  busy: boolean;
  /** The running loop, or the last one. */
  flush: Promise<void>;
  conflict: boolean;
  saved: Bot;
}
const botWrites = new Map<string, BotWrite>();

// Pages remain in the fixture document.
/** The bot read while someone is signed in (`useBots`); none while signed out. */
const botsRead = signal<InitializedResource<Bot[]> | null>(null);
const bots = (): Bot[] => botsRead()?.() ?? [];
const updateBots = (update: (all: Bot[]) => Bot[]) => botsRead()?.mutate(update(bots()));
const pages = signal<Page[]>([]);
/** Bots whose deletion is on its way: their rows dim until the server answers. */
const deleting = signal<ReadonlySet<string>>(new Set());
/** Why a bot's last save failed, by bot id; a bot saved since has no entry. */
const saveFailures = signal<Readonly<Record<string, RequestError>>>({});
/** Why a bot's edits are not saved (tracked where read). */
export const botSaveFailure = (id: string): RequestError | undefined => saveFailures()[id];
/** Hides a bot's save failure; its edits stay unsaved until the next edit or Try again. */
export const dismissBotSaveFailure = (id: string) =>
  saveFailures.update((all) => Object.fromEntries(Object.entries(all).filter(([key]) => key !== id)));

/** Starts the bot read with the bootstrap's value, for as long as the calling component lives. */
export function useBots(bootstrap: Bootstrap): void {
  botWrites.clear();
  saveFailures.set({});
  botsRead.set(
    resource(
      async ({ signal: abort }) => {
        const response = await send("/api/v1/bots", "GET", undefined, abort);
        if (!response.ok) throw new RequestError("http", response.status);
        const loaded = BotDecoder.bots(await response.text());
        const current = bots();
        // Edits not yet saved, or saved past what this load read, stay on screen.
        return loaded.map((bot) => {
          const write = botWrites.get(bot.id);
          const previous = current.find((item) => item.id === bot.id);
          return previous && (previous.revision > bot.revision || (write && (write.pending || write.busy || write.conflict)))
            ? previous
            : bot;
        });
      },
      { initialValue: bootstrap.documents.workspace.state.bots },
    ),
  );
  cleanup(() => botsRead.set(null));
}

/** Loads the bots again from the server. */
export const refreshBots = () => botsRead()?.refetch();

/** Takes fixture-backed bot documents from the workspace. */
export function loadBotDocuments(bootstrap: Bootstrap): void {
  if (!workspace.load(bootstrap.user.id, bootstrap.documents.workspace)) return;
  pages.set(bootstrap.documents.workspace.state.pages);
}

/** One bot, or undefined (tracked where read). */
export const botById = (id: string) => bots().find((b) => b.id === id);

/** A bot's pages (tracked where read). */
export const pagesOf = (botId: string) => pages().filter((p) => p.botId === botId);

/** Every bot (tracked where read). */
export const allBots = () => bots();

/** Every page (tracked where read). */
export const allPages = () => pages();

/** Whether a bot's deletion is on its way (tracked where read). */
export const isDeleting = (id: string) => deleting().has(id);

/** Creates a bot on its own endpoint, which gives it its own chat; resolves with the bot once it is saved. When the caller has a model
 * set up, the bot introduces itself in that chat, and the chat's events bring the introduction. */
export async function createBot(spec: { name: string; color: string; instructions?: string }): Promise<Bot> {
  const name = spec.name.trim();
  const spaceId = currentSpaceId();
  const owner = sessionUser();
  const response = await send("/api/v1/bots", "POST", { spaceId, definition: newDefinition(name, spec.color, spec.instructions ?? "") });
  if (!response.ok) throw new RequestError("http", response.status);
  const created = BotDecoder.bot(await response.text());
  if (sessionUser() !== owner) throw new RequestError("unauthorized");
  // The server made the chat with the bot; both show now, with the answer, so the chat can be opened at once.
  const chat: Chat = { id: created.id, botIds: [created.id], title: created.name, preview: "", time: "", spaceId };
  batch(() => {
    updateBots((all) => (all.some((b) => b.id === created.id) ? all : [...all, created]));
    changeChats((all) => (all.some((c) => c.id === chat.id) ? all : [chat, ...all]));
  });
  return created;
}

/** Writes one bot's edits to its endpoint: one PUT in flight, the edits made meanwhile ride the next one. */
async function drainBot(id: string, write: BotWrite): Promise<void> {
  const owner = sessionUser();
  try {
    await writeBot(id, write, owner);
  } catch (error) {
    if (error instanceof RequestError) saveFailures.update((all) => ({ ...all, [id]: error }));
    throw error;
  } finally {
    write.busy = false;
  }
}

function startBotWrite(id: string, write: BotWrite): Promise<void> {
  if (!write.busy) {
    write.busy = true;
    write.flush = drainBot(id, write);
  }
  return write.flush;
}

async function writeBot(id: string, write: BotWrite, owner: User | null): Promise<void> {
  while (owner && sessionUser() === owner && botWrites.get(id) === write && write.pending && !write.conflict) {
    const current = botById(id);
    if (!current) return;
    write.pending = false;
    let response: Response;
    try {
      response = await send(`/api/v1/bots/${encodeURIComponent(id)}`, "PUT", { revision: write.revision, definition: definition(current) });
    } catch {
      // The edits stay on screen and unsaved; the next edit, or Try again, sends them.
      write.pending = true;
      throw new RequestError("network");
    }
    if (sessionUser() !== owner || botWrites.get(id) !== write) return;
    if (response.status === 409) {
      // The server holds another version: the edits stay on screen until a reload shows it.
      write.pending = true;
      write.conflict = true;
      throw new RequestError("conflict", 409);
    }
    if (!response.ok) {
      write.pending = true;
      throw await refusedWith(response);
    }
    const saved = BotDecoder.bot(await response.text());
    if (sessionUser() !== owner || botWrites.get(id) !== write) return;
    write.revision = saved.revision;
    write.saved = saved;
    saveFailures.update((all) => Object.fromEntries(Object.entries(all).filter(([key]) => key !== id)));
    updateBots((all) =>
      all.map((b) => (b.id === id ? (write.pending ? { ...b, revision: saved.revision, updatedAt: saved.updatedAt } : saved) : b)),
    );
  }
}

/** Changes a bot's definition: it shows at once and is saved to the bot's endpoint. Rejects while the edits are not saved. */
export function updateBot(id: string, patch: Partial<BotDefinition>): Promise<void> {
  const current = botById(id);
  if (!current) return Promise.resolve();
  let write = botWrites.get(id);
  if (!write) {
    write = { revision: current.revision, pending: false, busy: false, flush: Promise.resolve(), conflict: false, saved: current };
    botWrites.set(id, write);
  }
  write.pending = true;
  updateBots((all) => all.map((b) => (b.id === id ? { ...b, ...patch } : b)));
  const done = startBotWrite(id, write);
  // Typing calls this on every key: the panel shows a failure from `botSaveFailure`, so a caller need not await each call.
  done.catch(() => {});
  return done;
}

/** Puts a bot's model and thinking level back to what the server last saved, after it refused a change of them; with nothing else unsaved, the bot has no edits left to send. */
export function revertBotModel(id: string): void {
  const write = botWrites.get(id);
  if (!write) return;
  const { model, thinkingLevel } = write.saved;
  updateBots((all) => all.map((b) => (b.id === id ? { ...b, model, thinkingLevel } : b)));
  const current = botById(id);
  if (current && JSON.stringify(definition(current)) === JSON.stringify(definition(write.saved))) {
    write.pending = false;
    dismissBotSaveFailure(id);
  }
}

/** Sends a bot's unsaved edits again. */
export function saveBotAgain(id: string): Promise<void> {
  const write = botWrites.get(id);
  return write ? startBotWrite(id, write) : Promise.resolve();
}

/** Deletes a bot on its endpoint, then what belongs to it: its own chat, messages, pages and files; the server deletes its runs and
 * routines. The server takes the bot out of groups and dissolves one left under two bots. Bots it created stay. The default bot
 * cannot be deleted. Its row dims until the server answers. */
export async function deleteBot(id: string): Promise<void> {
  const bot = botById(id);
  if (!bot || bot.isDefault) return;
  const owner = sessionUser();
  deleting.update((ids) => new Set([...ids, id]));
  try {
    const response = await send(`/api/v1/bots/${encodeURIComponent(id)}`, "DELETE");
    if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
    if (sessionUser() !== owner) throw new RequestError("unauthorized");
    botWrites.delete(id);
    refreshBots();
    const before = chats();
    const current = await takeCurrentChats();
    if (sessionUser() !== owner) throw new RequestError("unauthorized");
    const kept = new Set(current.map((c) => c.id));
    const gone = new Set(before.filter((c) => !kept.has(c.id)).map((c) => c.id));
    forgetTranscripts(gone);
    const next = { pages: pages().filter((p) => p.botId !== id), artifacts: artifactsWithout(id) };
    await workspace.patch(next);
    batch(() => {
      pages.set(next.pages);
      showArtifacts(next.artifacts);
    });
  } finally {
    deleting.update((ids) => new Set([...ids].filter((other) => other !== id)));
  }
}

/** What a person sets on a routine: the body of its create and of its revisioned save. */
export interface RoutineDraft {
  name: string;
  instruction: string;
  crons: readonly string[];
  timezone: string;
  active: boolean;
  /** The model its runs use instead of their bot's, with its thinking level; null clears them, and leaving them out keeps them. */
  modelProvider?: string | null;
  modelId?: string | null;
  thinkingLevel?: ModelThinkingLevel | null;
}

/** A routine write the server refused, in its own words: a schedule it cannot read (400), or a routine it will not turn on, the
 * bot having as many active routines as it may or its creator having left the space (422). */
export class RoutineRefusal extends Error {
  readonly name = "RoutineRefusal";
}

/** The routines of the bot whose Routines tab shows (`useRoutines`); none while no tab shows them. */
const routinesRead = signal<{ botId: string; read: Resource<Routine[]> } | null>(null);

const routinePath = (id: string) => `/api/v1/routines/${encodeURIComponent(id)}`;

/** Reads a bot's routines from its endpoint for as long as the calling component (the bot's Routines tab) lives. */
export function useRoutines(botId: string): void {
  const read = resource(async ({ signal: abort }) => {
    const response = await send(`/api/v1/bots/${encodeURIComponent(botId)}/routines`, "GET", undefined, abort);
    if (!response.ok) throw new RequestError("http", response.status);
    return BotDecoder.routines(await response.text());
  });
  routinesRead.set({ botId, read });
  cleanup(() => {
    if (routinesRead()?.read === read) routinesRead.set(null);
  });
}

/** A bot's routines, undefined until the first read answers (tracked where read). */
export function routinesOf(botId: string): readonly Routine[] | undefined {
  const current = routinesRead();
  return current?.botId === botId ? current.read() : undefined;
}

/** Whether the last read of a bot's routines failed (tracked where read). */
export function routinesFailed(botId: string): boolean {
  const current = routinesRead();
  return current?.botId === botId && current.read.state() === "errored";
}

/** Reads the shown bot's routines again. */
export const reloadRoutines = () => routinesRead()?.read.refetch();

/** One routine of the shown bot, or undefined (tracked where read). */
export const routineById = (id: string): Routine | undefined =>
  routinesRead()
    ?.read()
    ?.find((r) => r.id === id);

/** Changes the shown routines when they are `botId`'s: a write that answers after the tab closed changes nothing. */
function changeRoutines(botId: string, change: (all: readonly Routine[]) => Routine[]): void {
  const current = routinesRead();
  const all = current?.botId === botId ? current.read() : undefined;
  if (current && all) current.read.mutate(change(all));
}

const replaced = (routine: Routine) => (all: readonly Routine[]) => all.map((r) => (r.id === routine.id ? routine : r));

/** What a refused routine write rejects with: the server's words for a schedule or a turn-on it refuses, else the status. */
async function refusal(response: Response): Promise<Error> {
  return response.status === 400 || response.status === 422
    ? new RoutineRefusal(await response.text())
    : new RequestError("http", response.status);
}

/** Creates a routine of a bot, replying in the bot's own chat; resolves with it once saved. */
export async function createRoutine(botId: string, draft: RoutineDraft): Promise<Routine> {
  const response = await send(`/api/v1/bots/${encodeURIComponent(botId)}/routines`, "POST", draft);
  if (!response.ok) throw await refusal(response);
  const created = BotDecoder.routine(await response.text());
  changeRoutines(botId, (all) => [...all, created]);
  return created;
}

/** Writes `draft` over the routine at the revision this device read. When another device saved it since, the routine shows as the
 * server holds it, and the save rejects with a conflict: saving again writes over it. */
async function putRoutine(routine: Routine, draft: RoutineDraft): Promise<Routine> {
  const response = await send(routinePath(routine.id), "PUT", { revision: routine.revision, ...draft });
  if (response.status === 409) {
    changeRoutines(routine.botId, replaced(BotDecoder.routine(await response.text())));
    throw new RequestError("conflict", 409);
  }
  if (!response.ok) throw await refusal(response);
  const saved = BotDecoder.routine(await response.text());
  changeRoutines(routine.botId, replaced(saved));
  return saved;
}

/** Saves what a person set on a routine. */
export async function saveRoutine(id: string, draft: RoutineDraft): Promise<Routine> {
  const routine = routineById(id);
  if (!routine) throw new RequestError("http", 404);
  return putRoutine(routine, draft);
}

/** Turns a routine on or off: the switch moves at once and goes back when the server refuses, unless the routine changed meanwhile. */
export async function setRoutineActive(id: string, active: boolean): Promise<void> {
  const before = routineById(id);
  if (!before) return;
  const shown = { ...before, active };
  changeRoutines(before.botId, replaced(shown));
  try {
    const { name, instruction, crons, timezone } = before;
    await putRoutine(before, { name, instruction, crons, timezone, active });
  } catch (error) {
    if (routineById(id) === shown) changeRoutines(before.botId, replaced(before));
    throw error;
  }
}

/** Runs a routine now, leaving its schedule alone. `runId` names the run, so sending it again runs nothing more. */
export async function runRoutine(id: string, runId: string): Promise<void> {
  const response = await send(`${routinePath(id)}/runs`, "POST", { id: runId });
  if (!response.ok) throw await refusal(response);
}

/** Deletes a routine and stops its run that works or waits; its past runs keep their history. It leaves the list once the server
 * has deleted it. */
export async function deleteRoutine(id: string): Promise<void> {
  const routine = routineById(id);
  if (!routine) return;
  const response = await send(routinePath(id), "DELETE");
  if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
  changeRoutines(routine.botId, (all) => all.filter((r) => r.id !== id));
}

/** How many runs the first page of a routine's history holds; older pages hold `ROUTINE_RUNS_PAGE`. */
export const ROUTINE_RUNS_FIRST_PAGE = 5;

/** How many runs an older page of a routine's history holds. */
export const ROUTINE_RUNS_PAGE = 20;

/** A page of a routine's runs, newest first: the newest few, or a fuller page of those older than the run `before`. */
export async function routineRuns(id: string, before: string | null, abort?: AbortSignal): Promise<RoutineRun[]> {
  const query = before ? `limit=${ROUTINE_RUNS_PAGE}&before=${encodeURIComponent(before)}` : `limit=${ROUTINE_RUNS_FIRST_PAGE}`;
  const response = await send(`${routinePath(id)}/runs?${query}`, "GET", undefined, abort);
  if (!response.ok) throw new RequestError("http", response.status);
  return BotDecoder.routineRuns(await response.text());
}
