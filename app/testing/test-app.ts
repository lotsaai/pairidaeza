import { type App, open as openApp, type OpenOptions } from "nsh/test";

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
/** The test user's browser session (`webui`'s cookie), set only by the browser UI task: on `--target web` the app signs in with it. */
const webSession = process.env.PAIRIDAEZA_TEST_WEB_SESSION;
/** A second browser session of the same user, for the test that logs out: logout destroys its session, so the shared one must outlast it. */
const signOutWebSession = process.env.PAIRIDAEZA_TEST_SIGN_OUT_WEB_SESSION;

// A test holds an answer with a gate, never with time: an entry that imports answer-gate.ts (api-test-app.tsx, gated-app.tsx) keeps the
// app's next answers until the test releases them. The server got and applied the request; only the app hears late.

/** The answer to the app's next request waits until `release`. */
export const hold = (app: App) => app.host.send("hold");
/** Lets the oldest held answer through, or the oldest of `method` (`"GET"`, `"PATCH"`). */
export const release = (app: App, method?: string) => app.host.send("release", method ?? null);

function launch(entry: string, options: OpenOptions | null | undefined, session: string | undefined) {
  return openApp(entry, {
    clock: {},
    ...options,
    storage: { "pairidaeza.tokens": tokens, ...options?.storage },
    ...(session ? { cookies: { id: session } } : {}),
    network: "live",
  });
}

/** Starts the app signed in as the test user against the real API, and waits for nothing. A manual clock: steps finish
 * animations at once and waits move app time, not wall time. */
export const start = (entry: string, options?: OpenOptions | null) => launch(entry, options, webSession);

/** Like `start`, on a browser session of its own: for the test that logs out, so the shared session outlasts it. */
export const startSigningOut = (entry: string, options?: OpenOptions | null) => launch(entry, options, signOutWebSession);

/** Starts the app signed in, and waits for the workspace when the entry is the app (`App.tsx` shows the seeded bots' chats). */
export async function open(entry: string, options?: OpenOptions | null) {
  const app = await start(entry, options);
  if (entry.endsWith("/App.tsx") || entry.endsWith("/gated-app.tsx") || entry.endsWith("/transcript-app.tsx")) {
    await app.waitFor("role:button[Writer]");
  }
  return app;
}

let made = 0;
/** A name no other test uses in this run, so a test finds only what it made itself. */
export const unique = (label: string) => `${label} ${Date.now().toString(36)}${(++made).toString(36)}`;

/** Creates a bot named `name` through the UI and waits for its chat, which the app opens once the bot is saved. */
export async function createBot(app: App, name: string) {
  await app.press("role:button[Create]");
  await app.press("id:bot-create-picker >> text:New bot");
  await app.type("label:Bot name", name);
  await app.press("role:button[Create bot]");
  await app.waitFor(`text:Message ${name}`);
}
