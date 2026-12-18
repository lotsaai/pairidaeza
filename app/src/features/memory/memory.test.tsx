import { type App, expect, test } from "nsh/test";
import conflictRecording from "../../../testing/recordings/memory-conflict.recording.json";
import providerRecording from "../../../testing/recordings/memory-provider.recording.json";
import scopeRefused from "../../../testing/recordings/memory-scope-refused.recording.json";
import sharedRecording from "../../../testing/recordings/memory-shared.recording.json";
import { hold, open, release } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };
const provider = "/api/v1/me/memory/provider";
const seeded = "# Memory\n\nThe team ships on Fridays.\n";

async function openMemory(app: App) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Memory]");
  await app.waitFor("text:Memory provider");
}

const sent = (app: App, method: string, matches: (url: string) => boolean) =>
  app
    .requests()
    .filter((request) => request.method === method && matches(request.url))
    .map(({ body }) => JSON.parse(body ?? "null"));

test("a space's shared memory opens from its card, saves from the revision it was read at, and downloads", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: sharedRecording });
  await openMemory(app);
  await app.waitFor("text:Shared memory");
  await app.waitFor("text:2 memories");
  await app.press("text:The team ships on Fridays.");
  await app.press("role:button[Main memory]");
  await app.waitFor("role:button[Download]");

  await app.clear("label:Main memory");
  await app.type("label:Main memory", "# Memory\n\nThe team ships on Thursdays.\n");
  await app.press("role:button[Save]");
  const saves = () => sent(app, "PUT", (url) => /\/spaces\/[^/]+\/memory\/[^/]+$/u.test(url));
  await app.waitUntil(() => saves().length === 1);
  expect(saves()[0].content).toBe("# Memory\n\nThe team ships on Thursdays.\n");
  expect(typeof saves()[0].expectedRevision).toBe("number");

  await app.press("role:button[Download]");
  await app.waitUntil(() => app.openedUrls().some((url) => url.includes("/api/v1/memory/download?token=")));

  await app.clear("label:Main memory");
  await app.type("label:Main memory", seeded);
  await app.press("role:button[Save]");
  await app.waitUntil(() => saves().length === 2);
  expect(saves()[1]).toEqual({ content: seeded, expectedRevision: saves()[0].expectedRevision + 1 });

  await app.press("role:button[Back]");
  await app.press("role:button[Archive]");
  await app.waitFor("role:button[Delete]");
  await app.press("role:button[Back]");
  await app.press("role:button[Main memory]");
  expect(app.shows("role:button[Delete]")).toBe(false);
});

const notebook = "label:Notebook";

async function openNotebook(app: App) {
  await openMemory(app);
  await app.press("id:space-memory-019b0a00-0000-7000-8000-000000000304");
  await app.waitFor(notebook);
}

async function saveNotebook(app: App, content: string) {
  const saves = sent(app, "PUT", (url) => /\/spaces\/[^/]+\/memory\/[^/]+$/u.test(url)).length;
  await app.clear(notebook);
  await app.type(notebook, content);
  await app.press("role:button[Save]");
  await app.waitUntil(() => sent(app, "PUT", (url) => /\/spaces\/[^/]+\/memory\/[^/]+$/u.test(url)).length === saves + 1);
  await app.waitUntil(() => app.accessibility("role:button[Save]")?.busy === false);
}

test("a memory saved elsewhere refuses the older save, and the memory opened again saves", async () => {
  const stale = await open("../../../App.tsx", { ...wide, recording: conflictRecording });
  const other = await open("../../../App.tsx", { ...wide, recording: conflictRecording });
  await openNotebook(stale);
  await openNotebook(other);
  await saveNotebook(other, "# Notebook\n\nStand-up moves to nine.\n");

  const changed = "text:Document changed. Reopen to edit the latest version.";
  await saveNotebook(stale, "# Notebook\n\nStand-up moves to eleven.\n");
  await stale.waitFor(changed);
  expect(stale.enabled("role:button[Save]")).toBe(false);
  await stale.press("role:button[Back]");
  await stale.press("id:space-memory-019b0a00-0000-7000-8000-000000000304");
  await stale.waitUntil(() => stale.value(notebook) === "# Notebook\n\nStand-up moves to nine.\n");
  await saveNotebook(stale, "# Notebook\n\nStand-up moves to eleven.\n");
  expect(stale.shows(changed)).toBe(false);
  expect(stale.shows("text:Could not save")).toBe(false);
});

test("a memory provider connects after its save, changes its default scope, and disconnects after confirming", async () => {
  const app = await open("../../../testing/gated-app.tsx", { ...wide, recording: providerRecording });
  await openMemory(app);
  await app.press("role:button[Connect]");
  await app.waitFor("text:An external memory service for storing and recalling context across chats.");
  await app.type("label:Organization API key", "sm_journey-key");
  await hold(app, "PUT", provider);
  await app.press("role:button[Connect]");
  await app.waitFor("role:button[Connecting…]");
  expect(app.enabled("role:button[Connecting…]")).toBe(false);
  expect(app.shows("text:Connected")).toBe(false);
  await release(app, "PUT");
  await app.waitFor("text:Connected");
  await app.waitFor("text:Supermemory Cloud");
  expect(sent(app, "PUT", (url) => url.endsWith(provider))).toEqual([
    { provider: "supermemory", settings: { mode: "cloud" }, credentials: { apiKey: "sm_journey-key" }, defaultMemoryScope: "isolated" },
  ]);

  await app.press("text:Shared");
  await app.waitUntil(() => sent(app, "PUT", (url) => url.endsWith(`${provider}/scope`)).length === 1);
  expect(sent(app, "PUT", (url) => url.endsWith(`${provider}/scope`))).toEqual([{ defaultMemoryScope: "shared" }]);

  await app.press("role:button[Disconnect]");
  await app.waitFor("text:Bots in every Space without their own provider stop using it.");
  await app.press("label:Disconnect your memory provider? >> role:button[Disconnect]");
  await app.waitFor("role:button[Connect]");
  expect(app.requests().some(({ method, url }) => method === "DELETE" && url.endsWith(provider))).toBe(true);
});

type Node = { name: string; pressed?: string | null; children?: Node[] };
const pressed = (app: App, label: string) => {
  const find = (nodes: Node[]): Node | undefined =>
    nodes.map((node) => (node.name === label && node.pressed ? node : find(node.children ?? []))).find(Boolean);
  return find([app.accessibility() as Node])?.pressed === "true";
};

test("a default scope refused after a disconnect elsewhere shows at once, then goes back and says why", async () => {
  const stale = await open("../../../testing/gated-app.tsx", { ...wide, recording: scopeRefused });
  await openMemory(stale);
  await stale.press("role:button[Connect]");
  await stale.type("label:Organization API key", "sm_journey-key");
  await stale.press("role:button[Connect]");
  await stale.waitFor("text:Connected");

  const other = await open("../../../App.tsx", { ...wide, recording: scopeRefused });
  await openMemory(other);
  await other.press("role:button[Disconnect]");
  await other.press("label:Disconnect your memory provider? >> role:button[Disconnect]");
  await other.waitFor("role:button[Connect]");

  await hold(stale, "PUT", "/scope");
  await stale.press("text:Shared");
  await stale.waitUntil(() => pressed(stale, "Shared"));
  await release(stale, "PUT");
  await stale.waitFor("text:Could not update the default memory scope");
  expect(pressed(stale, "Isolated")).toBe(true);
  expect(pressed(stale, "Shared")).toBe(false);
});
