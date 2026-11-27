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

export async function fixtureData() {
  const fixtures = { workspace, models, voice, memory, vault, usage, computer, approvals, integrations, templates };
  const documents: Record<string, { revision: number; state: Record<string, unknown> }> = {};
  for (const [name, state] of Object.entries(fixtures)) {
    documents[name] = { revision: 0, state: JSON.parse(JSON.stringify(state)) };
  }
  return { user: { id: "u1", name: "Alex Rivera", email: "alex@example.com", emailVerified: true }, documents };
}

// A request that waits at the server cannot be held with a promise: a step (`press`, `type`) waits for the app to be quiet, and an open request keeps
// it busy, so the step never returns. A delayed response (`StubResponse.delay`) runs on the app's manual clock instead: the step returns, the test
// looks at the app mid-request, and `app.clock.runFor(ms)` ends the wait.
export interface FixtureServer {
  documents: Record<string, { revision: number; state: Record<string, unknown> }>;
  /** Every PATCH the server received, in order, with the status it answers. The server applies a PATCH when it arrives; only its answer is late. */
  patches: { namespace: string; revision: number; changes: Record<string, unknown>; status: number }[];
  /** The next PATCH of `namespace` answers `ms` milliseconds of app time late (move the clock with `app.clock.runFor(ms)`); each call delays one more PATCH, in order. */
  delayNext(namespace: string, ms: number): void;
  /** The next PATCH of `namespace` answers `status` (500 by default), after the delay `delayNext` set. */
  failNext(namespace: string, status?: number): void;
  /** Another device's change: it lands on the server and bumps the revision. */
  edit(namespace: string, changes: Record<string, unknown>): void;
  /** The next bootstrap GET answers `ms` milliseconds of app time late, with the documents as they were when it arrived. */
  delayBootstrap(ms: number): void;
  /** The next bootstrap GET answers `status` (500 by default). */
  failBootstrap(status?: number): void;
  /** Starts the app against this server and waits for the workspace (`App.tsx` shows its first chat). */
  open(entry: string, options?: OpenOptions | null): Promise<App>;
  /** Starts the app against this server and waits for nothing: the caller decides what to wait for (a failed bootstrap shows no chat). */
  start(entry: string, options?: OpenOptions | null): Promise<App>;
}

const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value));

/** An in-memory server for UI journeys with isolated fixture state: the rules of `pairidaezad` (409 with the current document when the revision differs, else merge and bump), plus delays and failures for the tests. */
export async function fixtureServer(): Promise<FixtureServer> {
  const { user, documents } = await fixtureData();
  const patches: FixtureServer["patches"] = [];
  const delays = new Map<string, number[]>();
  const failures = new Map<string, number>();
  let bootstrapDelay: number | undefined;
  let bootstrapFailure: number | undefined;

  const network: Exclude<OpenOptions["network"], "live" | null | undefined> = {
    "GET */api/data/bootstrap": () => {
      const delay = bootstrapDelay;
      const status = bootstrapFailure;
      bootstrapDelay = undefined;
      bootstrapFailure = undefined;
      if (status !== undefined) return { status, delay, body: {} };
      return { delay, body: { user, documents: copy(documents) } };
    },
    "POST */auth/logout": { status: 204 },
    "PATCH */api/data/documents/*": (request) => {
      const namespace = decodeURIComponent(new URL(request.url).pathname.split("/").pop() ?? "");
      const body = JSON.parse(request.body ?? "{}") as { revision: number; changes: Record<string, unknown> };
      const entry = { namespace, revision: body.revision, changes: body.changes, status: 0 };
      patches.push(entry);
      const delay = delays.get(namespace)?.shift();
      const failing = failures.get(namespace);
      failures.delete(namespace);
      if (failing !== undefined) {
        entry.status = failing;
        return { status: failing, delay, body: {} };
      }
      const document = documents[namespace];
      if (!document) {
        entry.status = 404;
        return { status: 404, delay, body: {} };
      }
      if (body.revision !== document.revision) {
        entry.status = 409;
        return { status: 409, delay, body: copy(document) };
      }
      document.state = { ...document.state, ...body.changes };
      document.revision++;
      entry.status = 200;
      return { delay, body: copy(document) };
    },
  };

  // A manual clock: steps finish animations at once and waits move app time, not wall time.
  const start = (entry: string, options?: OpenOptions | null) =>
    openApp(entry, {
      clock: {},
      ...options,
      storage: {
        ...options?.storage,
        "pairidaeza.tokens": JSON.stringify({ accessToken: "test-session", refreshToken: null, expiresAt: null }),
      },
      network,
    });

  return {
    documents,
    patches,
    delayNext: (namespace, ms) => void delays.set(namespace, [...(delays.get(namespace) ?? []), ms]),
    failNext: (namespace, status = 500) => void failures.set(namespace, status),
    edit(namespace, changes) {
      const document = documents[namespace];
      document.state = { ...document.state, ...changes };
      document.revision++;
    },
    delayBootstrap: (ms) => void (bootstrapDelay = ms),
    failBootstrap: (status = 500) => void (bootstrapFailure = status),
    start,
    async open(entry, options) {
      const app = await start(entry, options);
      if (entry === "./App.tsx") await app.waitFor("role:button[Writer]");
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
