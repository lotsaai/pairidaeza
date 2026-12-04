import workspace from "../../crates/pairidaezad/fixtures/workspace.json";
import models from "../../crates/pairidaezad/fixtures/models.json";
import voice from "../../crates/pairidaezad/fixtures/voice.json";
import memory from "../../crates/pairidaezad/fixtures/memory.json";
import vault from "../../crates/pairidaezad/fixtures/vault.json";
import usage from "../../crates/pairidaezad/fixtures/usage.json";
import computer from "../../crates/pairidaezad/fixtures/computer.json";
import approvals from "../../crates/pairidaezad/fixtures/approvals.json";
import integrations from "../../crates/pairidaezad/fixtures/integrations.json";
import templates from "../../crates/pairidaezad/fixtures/templates.json";
import { type App, open as openApp, type OpenOptions } from "nsh/test";
import type { Bootstrap, VoiceState, WorkspaceState } from "pairidaeza/native";
// The bots index also loads the bots' state, which needs the native module; test files can only load the pure definitions.
import { type Bot, type BotDefinition, newDefinition } from "../src/features/bots/definition";

/** The fixture workspace as the server answers a bootstrap. Test files cannot load the native module on every target (Android runs
 * them off the device), so the fixtures are copied as JSON; the Rust tests in `crates/app/src/documents/` decode the same fixture
 * files into these types, which keeps the `Bootstrap` typing honest. */
export async function fixtureData(): Promise<Bootstrap> {
  const bots = workspace.bots.map((bot) => ({
    ...newDefinition(bot.name, bot.color, bot.instructions),
    id: bot.id,
    spaceId: workspace.chats.find((chat) => chat.id === bot.id)?.spaceId ?? "personal",
    revision: 0,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    parentBotId: null,
    // The first fixture bot plays the owner's default bot the API seeds.
    isDefault: bot.id === "chief",
  }));
  const document = <S>(state: S) => ({ revision: 0, state });
  return JSON.parse(
    JSON.stringify({
      user: { id: "u1", name: "Alex Rivera", email: "alex@example.com", emailVerified: true },
      documents: {
        workspace: document({ ...workspace, bots }),
        models: document(models),
        voice: document(voice),
        memory: document(memory),
        vault: document(vault),
        usage: document(usage),
        computer: document(computer),
        approvals: document(approvals),
        integrations: document(integrations),
        templates: document(templates),
      },
    }),
  );
}

// A test holds an answer with a gate, never with time: an entry that imports answer-gate.ts (api-test-app.tsx, gated-app.tsx) keeps the
// app's next answers until the test releases them. The server got and applied the request; only the app hears late.

/** The answer to the app's next request waits until `release`. */
export const hold = (app: App) => app.host.send("hold");
/** Lets the oldest held answer through, or the oldest of `method` (`"GET"`, `"PATCH"`). */
export const release = (app: App, method?: string) => app.host.send("release", method ?? null);

/** The fields a PATCH changes in the namespaces the tests look into. */
export type FixtureChanges = Partial<WorkspaceState> & Partial<VoiceState>;

const namespaces = [
  "workspace",
  "models",
  "voice",
  "memory",
  "vault",
  "usage",
  "computer",
  "approvals",
  "integrations",
  "templates",
] as const;
type Namespace = (typeof namespaces)[number];

export interface FixtureServer {
  documents: Bootstrap["documents"];
  /** Every PATCH the server received, in order, with the status it answers. The server applies a PATCH when it arrives. */
  patches: { namespace: string; revision: number; changes: FixtureChanges; status: number }[];
  /** The next PATCH of `namespace` answers `status` (500 by default); `bots` fails the next bot create. */
  failNext(namespace: string, status?: number): void;
  /** Another device's change: it lands on the server and bumps the revision. */
  edit(namespace: Namespace, changes: FixtureChanges): void;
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
  const { user, documents }: Pick<Bootstrap, "user" | "documents"> = await fixtureData();
  const patches: FixtureServer["patches"] = [];
  const failures = new Map<string, number>();
  let bootstrapFailure: number | undefined;
  // The workspace document carries durable bots for bootstrap only.
  const bots = documents.workspace.state.bots;
  let nextBot = 0;

  const network: Exclude<OpenOptions["network"], "live" | null | undefined> = {
    "GET */api/v1/data/bootstrap": () => {
      const status = bootstrapFailure;
      bootstrapFailure = undefined;
      if (status !== undefined) return { status, body: {} };
      const body = { user, documents: copy(documents) };
      const chats = body.documents.workspace.state.chats;
      for (const bot of bots) {
        if (!chats.some((chat) => chat.id === bot.id))
          chats.push({ id: bot.id, botIds: [bot.id], title: bot.name, preview: "", time: "", spaceId: bot.spaceId });
      }
      return { body };
    },
    "POST */auth/logout": { status: 204 },
    "GET */api/v1/bots": () => ({ body: bots }),
    "POST */api/v1/bots": (request) => {
      const failing = failures.get("bots");
      failures.delete("bots");
      if (failing !== undefined) return { status: failing, body: {} };
      const input: { spaceId: string; definition: BotDefinition } = JSON.parse(request.body ?? "{}");
      const bot: Bot = {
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
      const input: { revision: number; definition: BotDefinition } = JSON.parse(request.body ?? "{}");
      if (input.revision !== bots[index].revision) return { status: 409, body: bots[index] };
      bots[index] = { ...bots[index], ...input.definition, revision: bots[index].revision + 1 };
      return { body: bots[index] };
    },
    "PATCH */api/v1/data/documents/*": (request) => {
      const namespace = decodeURIComponent(new URL(request.url).pathname.split("/").pop() ?? "");
      const body: { revision: number; changes: FixtureChanges } = JSON.parse(request.body ?? "{}");
      const entry = { namespace, revision: body.revision, changes: body.changes, status: 0 };
      patches.push(entry);
      const failing = failures.get(namespace);
      failures.delete(namespace);
      if (failing !== undefined) {
        entry.status = failing;
        return { status: failing, body: {} };
      }
      const found = namespaces.find((name) => name === namespace);
      const document = found ? documents[found] : undefined;
      if (!document) {
        entry.status = 404;
        return { status: 404, body: {} };
      }
      if (body.revision !== document.revision) {
        entry.status = 409;
        return { status: 409, body: copy(document) };
      }
      Object.assign(document.state, body.changes);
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
      Object.assign(document.state, changes);
      document.revision++;
    },
    failBootstrap: (status = 500) => void (bootstrapFailure = status),
    start,
    async open(entry, options) {
      const app = await start(entry, options);
      if (entry.endsWith("/App.tsx") || entry.endsWith("/gated-app.tsx")) await app.waitFor("role:button[Writer]");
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
