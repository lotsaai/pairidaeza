import { type App, expect, test } from "nsh/test";
import providerRecording from "../../../testing/recordings/memory-provider.recording.json";
import sharedRecording from "../../../testing/recordings/memory-shared.recording.json";
import { open } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };
const provider = "/api/v1/me/memory/provider";
// What the test seed's Chief of Staff remembered in the default space (.mise/lib/seed-test-memory.json).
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

  // Puts the seed's text back from the revision the first save made, so the test user's memory keeps nothing of this test.
  await app.clear("label:Main memory");
  await app.type("label:Main memory", seeded);
  await app.press("role:button[Save]");
  await app.waitUntil(() => saves().length === 2);
  expect(saves()[1]).toEqual({ content: seeded, expectedRevision: saves()[0].expectedRevision + 1 });

  // Back to the list of the space's notes, then to the cards; the index can't be deleted, the archive can.
  await app.press("role:button[Back]");
  await app.press("role:button[Archive]");
  await app.waitFor("role:button[Delete]");
  await app.press("role:button[Back]");
  await app.press("role:button[Main memory]");
  expect(app.shows("role:button[Delete]")).toBe(false);
});

test("a memory provider connects, changes its default scope, and disconnects after confirming", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: providerRecording });
  await openMemory(app);
  await app.press("role:button[Connect]");
  await app.waitFor("text:An external memory service for storing and recalling context across chats.");
  await app.type("label:Organization API key", "sm_journey-key");
  await app.press("role:button[Connect]");
  await app.waitFor("text:Connected");
  await app.waitFor("text:Supermemory Cloud");
  expect(sent(app, "PUT", (url) => url.endsWith(provider))).toEqual([
    { provider: "supermemory", settings: { mode: "cloud" }, credentials: { apiKey: "sm_journey-key" }, defaultMemoryScope: "isolated" },
  ]);

  await app.press("text:Shared");
  await app.waitUntil(() => sent(app, "PUT", (url) => url.endsWith(`${provider}/scope`)).length === 1);
  expect(sent(app, "PUT", (url) => url.endsWith(`${provider}/scope`))).toEqual([{ defaultMemoryScope: "shared" }]);

  // Disconnects, so the test user keeps no connection of this test.
  await app.press("role:button[Disconnect]");
  await app.waitFor("text:Bots in every Space without their own provider stop using it.");
  await app.press("label:Disconnect your memory provider? >> role:button[Disconnect]");
  await app.waitFor("role:button[Connect]");
  expect(app.requests().some(({ method, url }) => method === "DELETE" && url.endsWith(provider))).toBe(true);
});
