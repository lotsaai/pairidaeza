import { batch, cleanup, type InitializedResource, resource, signal } from "nsh";
import { type Bootstrap, BotDecoder, type Chat, type Page, type Routine, type Run } from "pairidaeza/native";
import { RequestError, send, sessionUser, type User } from "../../lib/auth";
import { workspace } from "../../lib/fixtures";
import { newId } from "../../lib/id";
import { changeChats, chats, takeCurrentChats } from "../../lib/sidebar";
import { addStandIn, forgetTranscripts } from "../../lib/transcripts";
import { artifactsWithout, showArtifacts } from "../artifacts";
import { currentSpaceId } from "../spaces";
import { type Bot, type BotDefinition, definition, newDefinition } from "./definition";

export type { Page, Routine, Run } from "pairidaeza/native";
export type { Bot, BotDefinition, ComputerMode } from "./definition";

/** Group chats hold this many bots. */
export const GROUP_MEMBER_MIN = 2;
export const GROUP_MEMBER_MAX = 10;

/** Body colors a new bot can take. */
export const botColors = ["#3EC5A8", "#F5A03C", "#6A6BF5", "#9B5CF6", "#3B82F6", "#F2622A", "#D9508A"];

/** Where one bot's writes stand: the revision its next PUT carries, whether edits wait to be sent, the loop sending them, a lost race. */
interface BotWrite {
  revision: number;
  pending: boolean;
  /** The loop is running. */
  busy: boolean;
  /** The running loop, or the last one. */
  flush: Promise<void>;
  conflict: boolean;
}
const botWrites = new Map<string, BotWrite>();

// Routines, pages and runs remain in the fixture document.
/** The bot read while someone is signed in (`useBots`); none while signed out. */
const botsRead = signal<InitializedResource<Bot[]> | null>(null);
const bots = (): Bot[] => botsRead()?.() ?? [];
const updateBots = (update: (all: Bot[]) => Bot[]) => botsRead()?.mutate(update(bots()));
const routines = signal<Routine[]>([]);
const pages = signal<Page[]>([]);
const runs = signal<Run[]>([]);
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
  const state = bootstrap.documents.workspace.state;
  if (!workspace.load(bootstrap.user.id, bootstrap.documents.workspace)) return;
  routines.set(state.routines);
  pages.set(state.pages);
  runs.set(state.runs);
}

/** One bot, or undefined (tracked where read). */
export const botById = (id: string) => bots().find((b) => b.id === id);

/** A bot's routines (tracked where read). */
export const routinesOf = (botId: string) => routines().filter((r) => r.botId === botId);

/** One routine, or undefined (tracked where read). */
export const routineById = (id: string) => routines().find((r) => r.id === id);

/** A bot's pages (tracked where read). */
export const pagesOf = (botId: string) => pages().filter((p) => p.botId === botId);

/** Every bot (tracked where read). */
export const allBots = () => bots();

/** Every page (tracked where read). */
export const allPages = () => pages();

/** Every run, newest first (tracked where read). */
export const allRuns = () => runs();

/** Whether a bot's deletion is on its way (tracked where read). */
export const isDeleting = (id: string) => deleting().has(id);

/** Creates a bot on its own endpoint, which gives it its own chat, then writes the first greeting; resolves with the bot once both are saved. */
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
    // No bot writes yet: the greeting is a line shown on this device, not a message the server holds.
    addStandIn(created.id, created.id, `hi, I'm ${created.name}. tell me what you'd like me to take on.`);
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
      throw new RequestError("http", response.status);
    }
    const saved = BotDecoder.bot(await response.text());
    if (sessionUser() !== owner || botWrites.get(id) !== write) return;
    write.revision = saved.revision;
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
    write = { revision: current.revision, pending: false, busy: false, flush: Promise.resolve(), conflict: false };
    botWrites.set(id, write);
  }
  write.pending = true;
  updateBots((all) => all.map((b) => (b.id === id ? { ...b, ...patch } : b)));
  const done = startBotWrite(id, write);
  // Typing calls this on every key: the panel shows a failure from `botSaveFailure`, so a caller need not await each call.
  done.catch(() => {});
  return done;
}

/** Sends a bot's unsaved edits again. */
export function saveBotAgain(id: string): Promise<void> {
  const write = botWrites.get(id);
  return write ? startBotWrite(id, write) : Promise.resolve();
}

/** Deletes a bot on its endpoint, then what belongs to it: its own chat, messages, runs, routines, pages and files. The server takes
 * the bot out of groups and dissolves one left under two bots. Bots it created stay. The default bot cannot be deleted. Its row
 * dims until the server answers. */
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
    const next = {
      runs: runs().filter((r) => r.botId !== id && !gone.has(r.chatId)),
      routines: routines().filter((r) => r.botId !== id),
      pages: pages().filter((p) => p.botId !== id),
      artifacts: artifactsWithout(id),
    };
    await workspace.patch(next);
    batch(() => {
      runs.set(next.runs);
      routines.set(next.routines);
      pages.set(next.pages);
      showArtifacts(next.artifacts);
    });
  } finally {
    deleting.update((ids) => new Set([...ids].filter((other) => other !== id)));
  }
}

/** Takes the runs filed under a deleted group chat. */
export async function forgetRunsOfChat(chatId: string): Promise<void> {
  const next = runs().filter((r) => r.chatId !== chatId);
  await workspace.patch({ runs: next });
  runs.set(next);
}

/** Changes a routine: it shows at once and goes back when the server refuses it, unless it was changed again meanwhile. */
export async function updateRoutine(id: string, patch: Partial<Omit<Routine, "id" | "botId">>): Promise<void> {
  const before = routineById(id);
  if (!before) return;
  const shown = { ...before, ...patch };
  const next = routines().map((r) => (r.id === id ? shown : r));
  routines.set(next);
  try {
    await workspace.patch({ routines: next });
  } catch (error) {
    if (routineById(id) === shown) routines.update((all) => all.map((r) => (r.id === id ? before : r)));
    throw error;
  }
}

/** Adds a paused routine to a bot; resolves with it once saved. */
export async function addRoutine(botId: string): Promise<Routine> {
  const routine: Routine = {
    id: newId(),
    botId,
    name: "New routine",
    instruction: "",
    schedule: "Weekdays at 9:00 AM",
    active: false,
    runs: [],
  };
  const next = [...routines(), routine];
  await workspace.patch({ routines: next });
  routines.set(next);
  return routine;
}

/** Removes a routine once the server has it. */
export async function removeRoutine(id: string): Promise<void> {
  const next = routines().filter((r) => r.id !== id);
  await workspace.patch({ routines: next });
  routines.set(next);
}

/** Runs a routine now: the run is logged and its bot reports in its chat. */
export async function runRoutine(id: string): Promise<void> {
  const routine = routineById(id);
  if (!routine) return;
  const next = routines().map((r) => (r.id === id ? { ...r, runs: ["Just now", ...r.runs] } : r));
  await workspace.patch({ routines: next });
  routines.set(next);
  addStandIn(routine.botId, routine.botId, `ran **${routine.name}**. results are in the thread notes.`);
}
