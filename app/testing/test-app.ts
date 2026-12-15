import { afterAll, type App, open as openApp, type OpenOptions } from "nsh/test";
import { type Recording, Replay } from "./replay";

/** The env var `name` the test task sets (.mise/lib/test-api.sh). */
function required(name: string) {
  const value = process.env[name];
  if (!value) throw new Error(`${name} is missing: run the tests through their mise task`);
  return value;
}

/** The test user's stored tokens, as the app keeps them: signed in to the real API. */
const tokens = required("PAIRIDAEZA_TEST_TOKENS");
/** Tokens of a sign-in of their own whose access token has expired: only the refresh test uses them, a refresh replaces them. */
export const expiredTokens = required("PAIRIDAEZA_TEST_EXPIRED_TOKENS");
/** The test user's email. */
export const email = required("TEST_USER_EMAIL");
/** Set by the browser UI task: the app's API requests are answered from the test's recording (./replay.ts). */
const replaying = process.env.PAIRIDAEZA_TEST_REPLAY === "1";
const replays = new Map<Recording, Replay>();
// Every recording a test file replayed was sent whole by the time its tests ended.
if (replaying) afterAll(() => replays.forEach((replay) => replay.finished()));

/** `open`'s options, with the recording a browser UI test answers the app's API requests from. */
export type TestOpenOptions = OpenOptions & { recording?: Recording };

// A test holds an answer with a gate, never with time: an entry that imports answer-gate.ts (api-test-app.tsx, gated-app.tsx) keeps the
// app's next answers until the test releases them. The server got and applied the request; only the app hears late.

/** The answer to the app's next request waits until `release`. */
export const hold = (app: App) => app.host.send("hold");
/** Lets the oldest held answer through, or the oldest of `method` (`"GET"`, `"PATCH"`). */
export const release = (app: App, method?: string) => app.host.send("release", method ?? null);

async function launch(entry: string, options: TestOpenOptions | null | undefined) {
  const { recording, ...rest } = options ?? {};
  let network: OpenOptions["network"] = "live";
  if (replaying) {
    if (!recording) throw new Error(`${entry}: on the web the app's API requests are answered from a recording: pass open's recording`);
    const replay = replays.get(recording) ?? new Replay(recording);
    replays.set(recording, replay);
    network = replay.routes;
  }
  return openApp(entry, {
    clock: {},
    ...rest,
    storage: { "pairidaeza.tokens": tokens, ...rest.storage },
    network,
  });
}

/** Starts the app signed in as the test user against the real API (on the web, its recording), and waits for nothing. A manual
 * clock: steps finish animations at once and waits move app time, not wall time. */
export const start = (entry: string, options?: TestOpenOptions | null) => launch(entry, options);

/** Starts the app signed in, and waits for the workspace when the entry is the app (`App.tsx` shows the seeded bots' chats). */
export async function open(entry: string, options?: TestOpenOptions | null) {
  const app = await start(entry, options);
  if (
    ["/App.tsx", "/gated-app.tsx", "/transcript-app.tsx", "/settings-app.tsx", "/onboarding-app.tsx"].some((name) => entry.endsWith(name))
  ) {
    await app.waitFor("role:button[Writer]");
  }
  return app;
}

/** The time zone the routine tests give the app: a new routine's schedule is read in it, and the acceptance run records its routines
 * in the same one (`ROUTINE_TIME_ZONE`, crates/api-acceptance/src/journeys.rs), as the seeded routines are (.mise/lib/test-api.sh). */
export const routineZone: TestOpenOptions = { localeSettings: { timeZone: "Europe/Berlin" } };

/** Scrolls the chat list down until `selector` shows: the list draws only the rows near the ones in view, and a run's list is long. */
export async function showInChats(app: App, selector: string) {
  for (let step = 0; step < 20 && !app.shows(selector); step += 1) await app.scroll("id:chat-list", 480);
  await app.waitFor(selector);
}

/** Scrolls the chat list down until the row of the chat `name` shows. */
export const showChat = (app: App, name: string) => showInChats(app, `role:button[${name}]`);

/** Scrolls the chat list back to its top, where the pinned rows, the sections and the first chats are: a press on a row far down
 * scrolled the list to it. */
export const showChatsTop = (app: App) => app.scroll("id:chat-list", -10_000);

/** Opens the chat of the seeded bot `name`. A test that changes data has a bot of its own in the seed, which no other test opens
 * (.mise/lib/seed-test-api.sql lists them by test). */
export async function openChat(app: App, name: string) {
  await showChat(app, name);
  await app.press(`role:button[${name}]`);
  await app.waitFor(`text:Message ${name}`);
}

/** Creates a bot named `name` through the UI and waits for its chat, which the app opens once the bot is saved. Only for a test of
 * creating a bot: its `name` is one no other test uses. */
export async function createBot(app: App, name: string) {
  await app.press("role:button[Create]");
  await app.press("id:bot-create-picker >> text:New bot");
  await app.type("label:Bot name", name);
  await app.press("role:button[Create bot]");
  await app.waitFor(`text:Message ${name}`);
}
