import { effect, signal } from "nsh";
import { BotDecoder, type Chat, type Message, type Routine } from "pairidaeza/native";
import { sessionUser, type User } from "../../lib/auth";
import { bootstrapped, send } from "../../lib/api";
import { chats as storedChats, reloadChats } from "../../lib/sidebar";
import { fixtures } from "../../lib/fixtures";
import { newId } from "../../lib/id";
import { reject, track } from "../../lib/ops";
import { currentSpaceId } from "../spaces";
import { type Bot, type BotDefinition, definition, newDefinition } from "./definition";

export type { Page, Routine } from "pairidaeza/native";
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

// Bot identity and definition are written through /api/v1/bots and only read through bootstrap: a fixture document answer never replaces
// the bots, so edits waiting for their PUT stay on screen.
const bots = signal<Bot[]>([]);
effect(() => {
  const loaded = bootstrapped();
  if (!loaded) return;
  botWrites.clear();
  bots.set(loaded.documents.workspace.state.bots);
});
effect(() => {
  if (sessionUser() === null) bots.set([]);
});
const routines = fixtures.field("routines");
const pages = fixtures.field("pages");
const runs = fixtures.field("runs");
const artifacts = fixtures.field("artifacts");
const messages = fixtures.field("messages");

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

/** Creates a bot on its own endpoint, which gives it its own chat, then writes the first greeting; resolves with the bot once both are saved. */
export function createBot(spec: { name: string; color: string; instructions?: string }): Promise<Bot> {
  const name = spec.name.trim();
  const spaceId = currentSpaceId();
  const owner = sessionUser();
  if (!owner) return reject({ kind: "bot.create" }, "signed-out");
  return track({ kind: "bot.create" }, async () => {
    const response = await send("/api/v1/bots", "POST", {
      spaceId,
      definition: newDefinition(name, spec.color, spec.instructions ?? ""),
    });
    if (!response.ok) throw new Error(`Creating bot failed (HTTP ${response.status})`);
    const created = BotDecoder.bot(await response.text());
    if (sessionUser() !== owner) throw new Error("Session changed while creating bot. Reload the app.");
    bots.update((all) => (all.some((b) => b.id === created.id) ? all : [...all, created]));
    const greeting: Message = {
      id: newId(),
      kind: "bot",
      botId: created.id,
      markdown: `hi, I'm ${created.name}. tell me what you'd like me to take on.`,
    };
    await fixtures.commit({
      kind: "bot.chat",
      target: created.id,
      values: { messages: { ...messages(), [created.id]: [greeting] } },
    });
    // The server made the chat with the bot. It joins the list only now: listed earlier, the wide layout would show it before
    // `bot.create` confirms, and the follow-up that opens it would close whatever the user opened in the meantime.
    const chat: Chat = { id: created.id, botIds: [created.id], title: created.name, preview: "", time: "", spaceId };
    storedChats.update((all) => (all.some((c) => c.id === chat.id) ? all : [chat, ...all]));
    return created;
  });
}

/** Writes one bot's edits to its endpoint: one PUT in flight, the edits made meanwhile ride the next one. */
async function drainBot(id: string, write: BotWrite): Promise<void> {
  const owner = sessionUser();
  try {
    await writeBot(id, write, owner);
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
    let outcome: "saved" | "conflict" | "stale";
    try {
      outcome = await track({ kind: "bot.update", target: id, retry: () => startBotWrite(id, write) }, async () => {
        const response = await send(`/api/v1/bots/${encodeURIComponent(id)}`, "PUT", {
          revision: write.revision,
          definition: definition(current),
        });
        if (sessionUser() !== owner || botWrites.get(id) !== write) return "stale";
        if (response.status === 409) return "conflict";
        if (!response.ok) throw new Error(`Saving bot failed (HTTP ${response.status})`);
        const saved = BotDecoder.bot(await response.text());
        if (sessionUser() !== owner || botWrites.get(id) !== write) return "stale";
        write.revision = saved.revision;
        bots.update((all) =>
          all.map((b) => (b.id === id ? (write.pending ? { ...b, revision: saved.revision, updatedAt: saved.updatedAt } : saved) : b)),
        );
        return "saved";
      });
    } catch (error) {
      // The edits stay on screen and unsaved; the next edit sends them again.
      write.pending = true;
      throw error;
    }
    if (outcome === "stale") return;
    if (outcome === "conflict") {
      // The server holds another version: the edits stay on screen until a reload shows it.
      write.pending = true;
      write.conflict = true;
      await reject({ kind: "bot.update", target: id }, "conflict");
    }
  }
}

/** Changes a bot's definition: it shows at once and is saved to the bot's endpoint. */
export function updateBot(id: string, patch: Partial<BotDefinition>): Promise<void> {
  const current = botById(id);
  if (!current) return Promise.resolve();
  let write = botWrites.get(id);
  if (!write) {
    write = { revision: current.revision, pending: false, busy: false, flush: Promise.resolve(), conflict: false };
    botWrites.set(id, write);
  }
  const target = write;
  target.pending = true;
  bots.update((all) => all.map((b) => (b.id === id ? { ...b, ...patch } : b)));
  const done = startBotWrite(id, target);
  done.catch(() => {});
  return done;
}

/** Deletes a bot on its endpoint, then what belongs to it: its own chat, messages, runs, routines, pages and files. The server takes
 * the bot out of groups and dissolves one left under two bots. Bots it created stay. The default bot cannot be deleted. */
export function deleteBot(id: string): Promise<void> {
  const bot = botById(id);
  if (!bot || bot.isDefault) return reject({ kind: "bot.delete", target: id }, "rejected");
  const owner = sessionUser();
  if (!owner) return reject({ kind: "bot.delete", target: id }, "signed-out");
  return track({ kind: "bot.delete", target: id }, async () => {
    const response = await send(`/api/v1/bots/${encodeURIComponent(id)}`, "DELETE");
    if (!response.ok && response.status !== 404) throw new Error(`Deleting bot failed (HTTP ${response.status})`);
    if (sessionUser() !== owner) throw new Error("Session changed while deleting bot. Reload the app.");
    botWrites.delete(id);
    bots.update((all) => all.filter((b) => b.id !== id));
    const before = storedChats();
    await reloadChats();
    const kept = new Set(storedChats().map((c) => c.id));
    const gone = new Set(before.filter((c) => !kept.has(c.id)).map((c) => c.id));
    await fixtures.commit({
      kind: "bot.delete.cleanup",
      target: id,
      values: {
        messages: Object.fromEntries(Object.entries(messages()).filter(([chatId]) => !gone.has(chatId))),
        runs: runs().filter((r) => r.botId !== id && !gone.has(r.chatId)),
        routines: routines().filter((r) => r.botId !== id),
        pages: pages().filter((p) => p.botId !== id),
        artifacts: artifacts().filter((a) => a.botId !== id),
      },
    });
  });
}

/** Changes a routine. The latest change of the same fields wins. */
export const updateRoutine = (id: string, patch: Partial<Omit<Routine, "id" | "botId">>): Promise<void> => {
  routines.update((all) => all.map((r) => (r.id === id ? { ...r, ...patch } : r)));
  return fixtures.save({ kind: "routine.update", target: id, fields: ["routines"] });
};

/** Adds a paused routine to a bot; resolves with it once saved. */
export function addRoutine(botId: string): Promise<Routine> {
  const routine: Routine = {
    id: newId(),
    botId,
    name: "New routine",
    instruction: "",
    schedule: "Weekdays at 9:00 AM",
    active: false,
    runs: [],
  };
  return fixtures.commit({ kind: "routine.add", target: botId, values: { routines: [...routines(), routine] }, result: routine });
}

/** Removes a routine. */
export const removeRoutine = (id: string): Promise<void> =>
  fixtures.commit({ kind: "routine.remove", target: id, values: { routines: routines().filter((r) => r.id !== id) } });

/** Runs a routine now: the run is logged and its bot reports in its chat. */
export function runRoutine(id: string): Promise<void> {
  const routine = routineById(id);
  if (!routine) return Promise.resolve();
  const report: Message = {
    id: newId(),
    kind: "bot",
    botId: routine.botId,
    markdown: `ran **${routine.name}**. results are in the thread notes.`,
  };
  return fixtures.commit({
    kind: "routine.run",
    target: id,
    values: {
      routines: routines().map((r) => (r.id === id ? { ...r, runs: ["Just now", ...r.runs] } : r)),
      messages: { ...messages(), [routine.botId]: [...(messages()[routine.botId] ?? []), report] },
    },
  });
}
