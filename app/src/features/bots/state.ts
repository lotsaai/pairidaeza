import { batch, computed, type InitializedResource, type Resource, resource, signal, untracked } from "nsh";
import { BotDecoder, type Chat, type ModelThinkingLevel, type Page, type Routine, type RoutineRun } from "pairidaeza/native";
import { RequestError, refusedWith, send, sessionUser, type User, workspaceChanged, workspaceState } from "../../lib/auth";
import { workspace } from "../../lib/fixtures";
import { changeChats } from "../../lib/sidebar";
import { forgetTranscripts } from "../../lib/transcripts";
import { artifactsWithout, forgetBotArtifacts } from "../artifacts";
import { currentSpaceId } from "../spaces";
import { type Bot, type BotDefinition, definition, newDefinition } from "./definition";

export type { Page, Routine, RoutineRun } from "pairidaeza/native";
export type { Bot, BotDefinition, ComputerMode } from "./definition";

export const GROUP_MEMBER_MIN = 2;
export const GROUP_MEMBER_MAX = 10;

export const botColors = ["#3EC5A8", "#F5A03C", "#6A6BF5", "#9B5CF6", "#3B82F6", "#F2622A", "#D9508A"];

// A read older than a bot this session saved since keeps the saved one.
function newest(loaded: Bot[]): Bot[] {
  const current = untracked(confirmedBots);
  return loaded.map((bot) => {
    const previous = current.find((item) => item.id === bot.id);
    return previous && previous.revision > bot.revision ? previous : bot;
  });
}

// The bots as the server last confirmed them.
const confirmedBots: InitializedResource<Bot[]> = resource(
  workspaceState,
  async ({ bootstrap, changes }, { refetching, signal: abort }) => {
    if (changes === 0 && !refetching) return newest(bootstrap.documents.workspace.state.bots);
    const response = await send("/api/v1/bots", "GET", undefined, abort);
    if (!response.ok) throw new RequestError("http", response.status);
    return newest(BotDecoder.bots(await response.text()));
  },
  { initialValue: [] },
);
const confirmedBot = (id: string) => confirmedBots().find((b) => b.id === id);

/** A bot's edits the server has not confirmed yet, shown over the bot as it last confirmed it. */
interface Draft {
  edits: Partial<BotDefinition>;
  /** The save sending them now; edits made meanwhile go with the next one. */
  save: Promise<void> | null;
  /** Why the last save failed; after a conflict nothing more is sent. */
  failure: RequestError | null;
}

// The drafts of the sign-in that made them: a later sign-in starts with none.
const edited = signal<{ owner: User | null; drafts: Readonly<Record<string, Draft>> }>({ owner: null, drafts: {} });
const drafts = (): Readonly<Record<string, Draft>> => {
  const { owner, drafts: pending } = edited();
  return owner !== null && owner === sessionUser() ? pending : {};
};
function changeDraft(id: string, change: (draft: Draft | undefined) => Draft | undefined): void {
  const { [id]: current, ...others } = drafts();
  const next = change(current);
  if (next !== current) edited.set({ owner: sessionUser(), drafts: next ? { ...others, [id]: next } : others });
}

const bots = computed((): Bot[] => {
  const pending = drafts();
  return confirmedBots().map((bot) => {
    const draft = pending[bot.id];
    return draft ? { ...bot, ...draft.edits } : bot;
  });
});

// The sign-in's bot pages, kept as they are here while a change of the workspace document is in flight or newer.
const pages: InitializedResource<Page[]> = resource(
  () => workspaceState()?.bootstrap,
  ({ user, documents }) => (workspace.load(user.id, documents.workspace) ? documents.workspace.state.pages : untracked(pages)),
  { initialValue: [] },
);
const deleting = signal<ReadonlySet<string>>(new Set());
export const botSaveFailure = (id: string): RequestError | undefined => drafts()[id]?.failure ?? undefined;
export const dismissBotSaveFailure = (id: string) => changeDraft(id, (draft) => draft && { ...draft, failure: null });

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
    const all = confirmedBots();
    if (!all.some((b) => b.id === created.id)) confirmedBots.mutate([...all, created]);
    changeChats((all) => (all.some((c) => c.id === chat.id) ? all : [chat, ...all]));
  });
  return created;
}

function failed(id: string, owner: User, error: RequestError): RequestError {
  if (sessionUser() === owner) changeDraft(id, (draft) => draft && { ...draft, failure: error });
  return error;
}

// Sends a bot's edits until the server has confirmed the latest. One save runs at a time, so each carries the revision the one before it got.
async function sendEdits(id: string, owner: User): Promise<void> {
  for (;;) {
    const draft = drafts()[id];
    const confirmed = confirmedBot(id);
    if (sessionUser() !== owner || !draft || !confirmed) return;
    const sent = draft.edits;
    let response: Response;
    try {
      response = await send(`/api/v1/bots/${encodeURIComponent(id)}`, "PUT", {
        revision: confirmed.revision,
        definition: definition({ ...confirmed, ...sent }),
      });
    } catch {
      throw failed(id, owner, new RequestError("network"));
    }
    if (sessionUser() !== owner) return;
    if (!response.ok) throw failed(id, owner, response.status === 409 ? new RequestError("conflict", 409) : await refusedWith(response));
    const saved = BotDecoder.bot(await response.text());
    if (sessionUser() !== owner) return;
    batch(() => {
      confirmedBots.mutate(confirmedBots().map((b) => (b.id === id ? saved : b)));
      // Edits made while this save ran stay, and go with the next one.
      changeDraft(id, (current) => current && (current.edits === sent ? undefined : { ...current, failure: null }));
    });
  }
}

function saveBot(id: string): Promise<void> {
  const draft = drafts()[id];
  const owner = sessionUser();
  if (!owner || !draft || draft.failure?.code === "conflict") return Promise.resolve();
  if (draft.save) return draft.save;
  const save: Promise<void> = sendEdits(id, owner).finally(() =>
    changeDraft(id, (current) => (current?.save === save ? { ...current, save: null } : current)),
  );
  changeDraft(id, (current) => current && { ...current, save });
  return save;
}

export function updateBot(id: string, patch: Partial<BotDefinition>): Promise<void> {
  if (!botById(id)) return Promise.resolve();
  changeDraft(id, (draft) => ({ edits: { ...draft?.edits, ...patch }, save: draft?.save ?? null, failure: draft?.failure ?? null }));
  const done = saveBot(id);
  done.catch(() => {});
  return done;
}

/** Takes back a bot's model change the server refused, keeping its other edits. */
export function revertBotModel(id: string): void {
  changeDraft(id, (draft) => {
    if (!draft) return draft;
    const { model: _model, thinkingLevel: _thinkingLevel, ...edits } = draft.edits;
    const confirmed = confirmedBot(id);
    const unchanged = confirmed && JSON.stringify(definition({ ...confirmed, ...edits })) === JSON.stringify(definition(confirmed));
    return unchanged && !draft.save ? undefined : { ...draft, edits };
  });
}

export const saveBotAgain = (id: string): Promise<void> => saveBot(id);

export async function deleteBot(id: string): Promise<void> {
  const bot = botById(id);
  if (!bot || bot.isDefault) return;
  const owner = sessionUser();
  deleting.update((ids) => new Set([...ids, id]));
  try {
    const response = await send(`/api/v1/bots/${encodeURIComponent(id)}`, "DELETE");
    if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
    if (sessionUser() !== owner) throw new RequestError("unauthorized");
    changeDraft(id, () => undefined);
    workspaceChanged();
    // The bot's own chat has the bot's id.
    forgetTranscripts(new Set([id]));
    const left = pages().filter((p) => p.botId !== id);
    await workspace.patch({ pages: left, artifacts: artifactsWithout(id) });
    batch(() => {
      pages.mutate(left);
      forgetBotArtifacts(id);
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

const routinePath = (id: string) => `/api/v1/routines/${encodeURIComponent(id)}`;

async function refusal(response: Response): Promise<Error> {
  return response.status === 400 || response.status === 422
    ? new RoutineRefusal(await response.text())
    : new RequestError("http", response.status);
}

/** A bot's routines, read while the component that owns them lives, and the changes to them. */
export interface BotRoutines {
  read: Resource<Routine[]>;
  byId(id: string): Routine | undefined;
  create(draft: RoutineDraft): Promise<Routine>;
  save(id: string, draft: RoutineDraft): Promise<Routine>;
  setActive(id: string, active: boolean): Promise<void>;
  remove(id: string): Promise<void>;
}

/** The routines of `botId`, owned by the calling component. */
export function useRoutines(botId: string): BotRoutines {
  const read = resource(async ({ signal: abort }) => {
    const response = await send(`/api/v1/bots/${encodeURIComponent(botId)}/routines`, "GET", undefined, abort);
    if (!response.ok) throw new RequestError("http", response.status);
    return BotDecoder.routines(await response.text());
  });
  const byId = (id: string) => read()?.find((r) => r.id === id);
  const change = (update: (all: readonly Routine[]) => Routine[]) => {
    const current = read();
    if (current) read.mutate(update(current));
  };
  const replaced = (routine: Routine) => (all: readonly Routine[]) => all.map((r) => (r.id === routine.id ? routine : r));

  async function put(routine: Routine, draft: RoutineDraft): Promise<Routine> {
    const response = await send(routinePath(routine.id), "PUT", { revision: routine.revision, ...draft });
    if (response.status === 409) {
      change(replaced(BotDecoder.routine(await response.text())));
      throw new RequestError("conflict", 409);
    }
    if (!response.ok) throw await refusal(response);
    const saved = BotDecoder.routine(await response.text());
    change(replaced(saved));
    return saved;
  }

  return {
    read,
    byId,
    async create(draft: RoutineDraft): Promise<Routine> {
      const response = await send(`/api/v1/bots/${encodeURIComponent(botId)}/routines`, "POST", draft);
      if (!response.ok) throw await refusal(response);
      const created = BotDecoder.routine(await response.text());
      change((all) => [...all, created]);
      return created;
    },
    async save(id: string, draft: RoutineDraft): Promise<Routine> {
      const routine = byId(id);
      if (!routine) throw new RequestError("http", 404);
      return put(routine, draft);
    },
    async setActive(id: string, active: boolean): Promise<void> {
      const before = byId(id);
      if (!before) return;
      const shown = { ...before, active };
      change(replaced(shown));
      try {
        const { name, instruction, crons, timezone } = before;
        await put(before, { name, instruction, crons, timezone, active });
      } catch (error) {
        if (byId(id) === shown) change(replaced(before));
        throw error;
      }
    },
    async remove(id: string): Promise<void> {
      const response = await send(routinePath(id), "DELETE");
      if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
      change((all) => all.filter((r) => r.id !== id));
    },
  };
}

export async function runRoutine(id: string, runId: string): Promise<void> {
  const response = await send(`${routinePath(id)}/runs`, "POST", { id: runId });
  if (!response.ok) throw await refusal(response);
}

export const ROUTINE_RUNS_FIRST_PAGE = 5;

export const ROUTINE_RUNS_PAGE = 20;

export async function routineRuns(id: string, before: string | null, abort?: AbortSignal): Promise<RoutineRun[]> {
  const query = before ? `limit=${ROUTINE_RUNS_PAGE}&before=${encodeURIComponent(before)}` : `limit=${ROUTINE_RUNS_FIRST_PAGE}`;
  const response = await send(`${routinePath(id)}/runs?${query}`, "GET", undefined, abort);
  if (!response.ok) throw new RequestError("http", response.status);
  return BotDecoder.routineRuns(await response.text());
}
