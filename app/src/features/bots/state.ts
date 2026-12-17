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

export const GROUP_MEMBER_MIN = 2;
export const GROUP_MEMBER_MAX = 10;

export const botColors = ["#3EC5A8", "#F5A03C", "#6A6BF5", "#9B5CF6", "#3B82F6", "#F2622A", "#D9508A"];

interface BotWrite {
  revision: number;
  pending: boolean;
  busy: boolean;
  flush: Promise<void>;
  conflict: boolean;
  saved: Bot;
}
const botWrites = new Map<string, BotWrite>();

const botsRead = signal<InitializedResource<Bot[]> | null>(null);
const bots = (): Bot[] => botsRead()?.() ?? [];
const updateBots = (update: (all: Bot[]) => Bot[]) => botsRead()?.mutate(update(bots()));
const pages = signal<Page[]>([]);
const deleting = signal<ReadonlySet<string>>(new Set());
const saveFailures = signal<Readonly<Record<string, RequestError>>>({});
export const botSaveFailure = (id: string): RequestError | undefined => saveFailures()[id];
export const dismissBotSaveFailure = (id: string) =>
  saveFailures.update((all) => Object.fromEntries(Object.entries(all).filter(([key]) => key !== id)));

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

export const refreshBots = () => botsRead()?.refetch();

export function loadBotDocuments(bootstrap: Bootstrap): void {
  if (!workspace.load(bootstrap.user.id, bootstrap.documents.workspace)) return;
  pages.set(bootstrap.documents.workspace.state.pages);
}

export const botById = (id: string) => bots().find((b) => b.id === id);

export const pagesOf = (botId: string) => pages().filter((p) => p.botId === botId);

export const allBots = () => bots();

export const allPages = () => pages();

export const isDeleting = (id: string) => deleting().has(id);

export async function createBot(spec: { name: string; color: string; instructions?: string }): Promise<Bot> {
  const name = spec.name.trim();
  const spaceId = currentSpaceId();
  const owner = sessionUser();
  const response = await send("/api/v1/bots", "POST", { spaceId, definition: newDefinition(name, spec.color, spec.instructions ?? "") });
  if (!response.ok) throw new RequestError("http", response.status);
  const created = BotDecoder.bot(await response.text());
  if (sessionUser() !== owner) throw new RequestError("unauthorized");
  const chat: Chat = { id: created.id, botIds: [created.id], title: created.name, preview: "", time: "", spaceId };
  batch(() => {
    updateBots((all) => (all.some((b) => b.id === created.id) ? all : [...all, created]));
    changeChats((all) => (all.some((c) => c.id === chat.id) ? all : [chat, ...all]));
  });
  return created;
}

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
      write.pending = true;
      throw new RequestError("network");
    }
    if (sessionUser() !== owner || botWrites.get(id) !== write) return;
    if (response.status === 409) {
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
  done.catch(() => {});
  return done;
}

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

export function saveBotAgain(id: string): Promise<void> {
  const write = botWrites.get(id);
  return write ? startBotWrite(id, write) : Promise.resolve();
}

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

export interface RoutineDraft {
  name: string;
  instruction: string;
  crons: readonly string[];
  timezone: string;
  active: boolean;
  modelProvider?: string | null;
  modelId?: string | null;
  thinkingLevel?: ModelThinkingLevel | null;
}

export class RoutineRefusal extends Error {
  readonly name = "RoutineRefusal";
}

const routinesRead = signal<{ botId: string; read: Resource<Routine[]> } | null>(null);

const routinePath = (id: string) => `/api/v1/routines/${encodeURIComponent(id)}`;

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

export function routinesOf(botId: string): readonly Routine[] | undefined {
  const current = routinesRead();
  return current?.botId === botId ? current.read() : undefined;
}

export function routinesFailed(botId: string): boolean {
  const current = routinesRead();
  return current?.botId === botId && current.read.state() === "errored";
}

export const reloadRoutines = () => routinesRead()?.read.refetch();

export const routineById = (id: string): Routine | undefined =>
  routinesRead()
    ?.read()
    ?.find((r) => r.id === id);

function changeRoutines(botId: string, change: (all: readonly Routine[]) => Routine[]): void {
  const current = routinesRead();
  const all = current?.botId === botId ? current.read() : undefined;
  if (current && all) current.read.mutate(change(all));
}

const replaced = (routine: Routine) => (all: readonly Routine[]) => all.map((r) => (r.id === routine.id ? routine : r));

async function refusal(response: Response): Promise<Error> {
  return response.status === 400 || response.status === 422
    ? new RoutineRefusal(await response.text())
    : new RequestError("http", response.status);
}

export async function createRoutine(botId: string, draft: RoutineDraft): Promise<Routine> {
  const response = await send(`/api/v1/bots/${encodeURIComponent(botId)}/routines`, "POST", draft);
  if (!response.ok) throw await refusal(response);
  const created = BotDecoder.routine(await response.text());
  changeRoutines(botId, (all) => [...all, created]);
  return created;
}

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

export async function saveRoutine(id: string, draft: RoutineDraft): Promise<Routine> {
  const routine = routineById(id);
  if (!routine) throw new RequestError("http", 404);
  return putRoutine(routine, draft);
}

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

export async function runRoutine(id: string, runId: string): Promise<void> {
  const response = await send(`${routinePath(id)}/runs`, "POST", { id: runId });
  if (!response.ok) throw await refusal(response);
}

export async function deleteRoutine(id: string): Promise<void> {
  const routine = routineById(id);
  if (!routine) return;
  const response = await send(routinePath(id), "DELETE");
  if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
  changeRoutines(routine.botId, (all) => all.filter((r) => r.id !== id));
}

export const ROUTINE_RUNS_FIRST_PAGE = 5;

export const ROUTINE_RUNS_PAGE = 20;

export async function routineRuns(id: string, before: string | null, abort?: AbortSignal): Promise<RoutineRun[]> {
  const query = before ? `limit=${ROUTINE_RUNS_PAGE}&before=${encodeURIComponent(before)}` : `limit=${ROUTINE_RUNS_FIRST_PAGE}`;
  const response = await send(`${routinePath(id)}/runs?${query}`, "GET", undefined, abort);
  if (!response.ok) throw new RequestError("http", response.status);
  return BotDecoder.routineRuns(await response.text());
}
