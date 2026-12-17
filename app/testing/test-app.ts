import { afterAll, type App, open as openApp, type OpenOptions } from "nsh/test";
import { type Recording, Replay } from "./replay";

function required(name: string) {
  const value = process.env[name];
  if (!value) throw new Error(`${name} is missing: run the tests through their mise task`);
  return value;
}

const tokens = required("PAIRIDAEZA_TEST_TOKENS");
export const expiredTokens = required("PAIRIDAEZA_TEST_EXPIRED_TOKENS");
export const email = required("TEST_USER_EMAIL");
const replaying = process.env.PAIRIDAEZA_TEST_REPLAY === "1";
const replays = new Map<Recording, Replay>();
if (replaying) afterAll(() => replays.forEach((replay) => replay.finished()));

export type TestOpenOptions = OpenOptions & { recording?: Recording };

export const hold = (app: App) => app.host.send("hold");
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

export const start = (entry: string, options?: TestOpenOptions | null) => launch(entry, options);

export async function open(entry: string, options?: TestOpenOptions | null) {
  const app = await start(entry, options);
  if (
    ["/App.tsx", "/gated-app.tsx", "/transcript-app.tsx", "/settings-app.tsx", "/onboarding-app.tsx", "/subscription-sign-in-app.tsx"].some(
      (name) => entry.endsWith(name),
    )
  ) {
    await app.waitFor("role:button[Writer]");
  }
  return app;
}

export const routineZone: TestOpenOptions = { localeSettings: { timeZone: "Europe/Berlin" } };

export async function showInChats(app: App, selector: string) {
  for (let step = 0; step < 20 && !app.shows(selector); step += 1) await app.scroll("id:chat-list", 480);
  await app.waitFor(selector);
}

export const showChat = (app: App, name: string) => showInChats(app, `role:button[${name}]`);

export const showChatsTop = (app: App) => app.scroll("id:chat-list", -10_000);

export async function openChat(app: App, name: string) {
  await showChat(app, name);
  await app.press(`role:button[${name}]`);
  await app.waitFor(`text:Message ${name}`);
}

export async function createBot(app: App, name: string) {
  await app.press("role:button[Create]");
  await app.press("id:bot-create-picker >> text:New bot");
  await app.type("label:Bot name", name);
  await app.press("role:button[Create bot]");
  await app.waitFor(`text:Message ${name}`);
}
