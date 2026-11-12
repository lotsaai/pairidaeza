import workspace from "./crates/pairidaezad/fixtures/workspace.json";
import models from "./crates/pairidaezad/fixtures/models.json";
import voice from "./crates/pairidaezad/fixtures/voice.json";
import memory from "./crates/pairidaezad/fixtures/memory.json";
import vault from "./crates/pairidaezad/fixtures/vault.json";
import usage from "./crates/pairidaezad/fixtures/usage.json";
import computer from "./crates/pairidaezad/fixtures/computer.json";
import approvals from "./crates/pairidaezad/fixtures/approvals.json";
import integrations from "./crates/pairidaezad/fixtures/integrations.json";
import templates from "./crates/pairidaezad/fixtures/templates.json";
import { type App, open as openApp, type OpenOptions } from "nsh/test";
import { type Bot, newDefinition } from "./bots";

export async function fixtureData() {
  const fixtures = { workspace, models, voice, memory, vault, usage, computer, approvals, integrations, templates };
  const documents: Record<string, { revision: number; state: Record<string, unknown> }> = {};
  for (const [name, state] of Object.entries(fixtures)) {
    documents[name] = { revision: 0, state: JSON.parse(JSON.stringify(state)) };
  }
  const state = documents.workspace.state;
  state.bots = (state.bots as { id: string; name: string; color: string; instructions: string }[]).map((bot) => ({
    ...newDefinition(bot.name, bot.color, bot.instructions),
    id: bot.id,
    spaceId: (state.chats as { id: string; spaceId: string }[]).find((chat) => chat.id === bot.id)?.spaceId ?? "personal",
    revision: 0,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    parentBotId: null,
    // The first fixture bot plays the owner's default bot the API seeds.
    isDefault: bot.id === "chief",
  }));
  return { user: { id: "u1", name: "Alex Rivera", email: "alex@example.com", emailVerified: true }, documents };
}

// A test holds an answer with a gate, never with time: an entry that imports answer-gate.ts (api-test-app.tsx, gated-app.tsx) keeps the
// app's next answers until the test releases them. The server got and applied the request; only the app hears late.

/** The answer to the app's next request waits until `release`. */
export const hold = (app: App) => app.host.send("hold");
/** Lets the oldest held answer through, or the oldest of `method` (`"GET"`, `"PATCH"`). */
export const release = (app: App, method?: string) => app.host.send("release", method ?? null);

export interface FixtureServer {
  documents: Record<string, { revision: number; state: Record<string, unknown> }>;
  /** Every PATCH the server received, in order, with the status it answers. The server applies a PATCH when it arrives. */
  patches: { namespace: string; revision: number; changes: Record<string, unknown>; status: number }[];
  /** The next PATCH of `namespace` answers `status` (500 by default); `bots` fails the next bot create. */
  failNext(namespace: string, status?: number): void;
  /** Another device's change: it lands on the server and bumps the revision. */
  edit(namespace: string, changes: Record<string, unknown>): void;
  /** The next bootstrap GET answers `status` (500 by default). */
  failBootstrap(status?: number): void;
  /** Starts the app against this server and waits for the workspace (`App.tsx` shows its first chat). */
  open(entry: string, options?: OpenOptions | null): Promise<App>;
  /** Starts the app against this server and waits for nothing: the caller decides what to wait for (a failed bootstrap shows no chat). */
  start(entry: string, options?: OpenOptions | null): Promise<App>;
}

const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value));

/** An in-memory server for UI journeys with isolated fixture state: the rules of `pairidaezad` (409 with the current document when the revision differs, else merge and bump), plus failures for the tests. */
export async function fixtureServer(): Promise<FixtureServer> {
  const { user, documents } = await fixtureData();
  const patches: FixtureServer["patches"] = [];
  const failures = new Map<string, number>();
  let bootstrapFailure: number | undefined;
  // The workspace document carries durable bots for bootstrap only.
  const bots = documents.workspace.state.bots as Bot[];
  let nextBot = 0;

  const network: Exclude<OpenOptions["network"], "live" | null | undefined> = {
    "GET */api/v1/data/bootstrap": () => {
      const status = bootstrapFailure;
      bootstrapFailure = undefined;
      if (status !== undefined) return { status, body: {} };
      const body = { user, documents: copy(documents) };
      const chats = body.documents.workspace.state.chats as { id: string; botIds: string[]; title: string; spaceId: string }[];
      for (const bot of bots) {
        if (!chats.some((chat) => chat.id === bot.id)) chats.push({ id: bot.id, botIds: [bot.id], title: bot.name, spaceId: bot.spaceId });
      }
      return { body };
    },
    "POST */auth/logout": { status: 204 },
    "GET */api/v1/bots": () => ({ body: bots }),
    "POST */api/v1/bots": (request) => {
      const failing = failures.get("bots");
      failures.delete("bots");
      if (failing !== undefined) return { status: failing, body: {} };
      const input = JSON.parse(request.body ?? "{}") as { spaceId: string; definition: Bot };
      const bot = {
        ...input.definition,
        id: `019a0000-0000-7000-8000-${(++nextBot).toString(16).padStart(12, "0")}`,
        spaceId: input.spaceId,
        revision: 0,
        createdAt: "2026-01-01T00:00:00Z",
        updatedAt: "2026-01-01T00:00:00Z",
        parentBotId: null,
        isDefault: false,
      };
      bots.push(bot);
      return { status: 201, body: bot };
    },
    "DELETE */api/v1/bots/*": (request) => {
      const id = decodeURIComponent(request.url.split("/").pop() ?? "");
      const index = bots.findIndex((bot) => bot.id === id);
      if (index < 0) return { status: 404 };
      if (bots[index].isDefault) return { status: 409 };
      bots.splice(index, 1);
      for (const bot of bots) if (bot.parentBotId === id) bot.parentBotId = null;
      return { status: 204 };
    },
    "PUT */api/v1/bots/*": (request) => {
      const id = decodeURIComponent(request.url.split("/").pop() ?? "");
      const index = bots.findIndex((bot) => bot.id === id);
      if (index < 0) return { status: 404 };
      const input = JSON.parse(request.body ?? "{}") as { revision: number; definition: Bot };
      if (input.revision !== bots[index].revision) return { status: 409, body: bots[index] };
      bots[index] = { ...bots[index], ...input.definition, revision: bots[index].revision + 1 };
      return { body: bots[index] };
    },
    "PATCH */api/v1/data/documents/*": (request) => {
      const namespace = decodeURIComponent(new URL(request.url).pathname.split("/").pop() ?? "");
      const body = JSON.parse(request.body ?? "{}") as { revision: number; changes: Record<string, unknown> };
      const entry = { namespace, revision: body.revision, changes: body.changes, status: 0 };
      patches.push(entry);
      const failing = failures.get(namespace);
      failures.delete(namespace);
      if (failing !== undefined) {
        entry.status = failing;
        return { status: failing, body: {} };
      }
      const document = documents[namespace];
      if (!document) {
        entry.status = 404;
        return { status: 404, body: {} };
      }
      if (body.revision !== document.revision) {
        entry.status = 409;
        return { status: 409, body: copy(document) };
      }
      document.state = { ...document.state, ...body.changes };
      document.revision++;
      entry.status = 200;
      return { body: copy(document) };
    },
  };

  // A manual clock: steps finish animations at once and waits move app time, not wall time.
  const start = (entry: string, options?: OpenOptions | null) =>
    openApp(entry, {
      clock: {},
      host: {},
      ...options,
      storage: {
        ...options?.storage,
        "pairidaeza.tokens": JSON.stringify({ accessToken: "test-session", refreshToken: null, expiresAt: null }),
      },
      network: { ...network, ...(options?.network && options.network !== "live" ? options.network : {}) },
    });

  return {
    documents,
    patches,
    failNext: (namespace, status = 500) => void failures.set(namespace, status),
    edit(namespace, changes) {
      const document = documents[namespace];
      document.state = { ...document.state, ...changes };
      document.revision++;
    },
    failBootstrap: (status = 500) => void (bootstrapFailure = status),
    start,
    async open(entry, options) {
      const app = await start(entry, options);
      if (entry === "./App.tsx" || entry === "./gated-app.tsx") await app.waitFor("role:button[Writer]");
      return app;
    },
  };
}

/** Start UI journeys with isolated fixture state. */
export async function fixtureApps() {
  return (await fixtureServer()).open;
}

export async function open(entry: string, options?: OpenOptions | null) {
  return (await fixtureApps())(entry, options);
}
