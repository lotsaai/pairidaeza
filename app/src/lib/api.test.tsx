import { expect, test } from "nsh/test";
import { fixtureServer, hold, release } from "../../testing/test-app";

const SAVE_FAILED = "Couldn't save. Try again.";

/** The layer's test app against a fixture server whose `voice` document starts with a known `serverUrl` and no `connected` provider. */
async function layer() {
  const server = await fixtureServer();
  Object.assign(server.documents.voice.state, { serverUrl: "initial", connected: [] });
  const app = await server.start("../../testing/api-test-app.tsx");
  await app.waitFor("text:Value: initial");
  return { server, app };
}

test("bootstrap reaches the configured route from the app origin", async () => {
  const { app } = await layer();
  expect(app.shows("ready")).toBe(true);
  expect(app.requests().map(({ method, url }) => `${method} ${new URL(url).pathname}`)).toEqual(["GET /api/v1/data/bootstrap"]);
});

test("an optimistic change shows at once while its save is held", async () => {
  const { server, app } = await layer();
  await hold(app);
  await app.press("role:button[First]");
  await app.waitFor("text:Value: first");
  await app.waitFor("Saving");
  expect(server.patches.map((p) => p.changes)).toEqual([{ serverUrl: "first" }]);
  await release(app);
  await app.waitFor("Saved");
  expect(app.shows("text:Value: first")).toBe(true);
  expect(server.documents.voice.state.serverUrl).toBe("first");
});

test("a failed optimistic save rolls back only its own change and keeps later edits", async () => {
  const { server, app } = await layer();
  await hold(app);
  server.failNext("voice");
  await app.press("role:button[First]");
  await app.press("role:button[Second]");
  await app.waitFor("text:Value: second");
  await release(app);
  await app.waitFor("Saved");
  expect(server.patches.map((p) => [p.changes.serverUrl, p.status])).toEqual([
    ["first", 500],
    ["second", 200],
  ]);
  expect(app.shows("text:Value: second")).toBe(true);
  expect(app.shows(SAVE_FAILED)).toBe(true);
  expect(server.documents.voice.state.serverUrl).toBe("second");
});

test("rapid changes while a save is in flight send the latest value next", async () => {
  const { server, app } = await layer();
  await hold(app);
  await app.press("role:button[First]");
  await app.press("role:button[Second]");
  await app.press("role:button[Third]");
  expect(server.patches.length).toBe(1);
  await release(app);
  await app.waitFor("Saved");
  expect(server.patches.map((p) => [p.changes.serverUrl, p.status])).toEqual([
    ["first", 200],
    ["third", 200],
  ]);
  expect(server.documents.voice.state.serverUrl).toBe("third");
});

test("a pessimistic create shows its pending state, refuses a second press and appears once confirmed", async () => {
  const { server, app } = await layer();
  await hold(app);
  await app.press("role:button[Add item]");
  await app.waitFor("role:button[Adding…]");
  expect(app.enabled("role:button[Adding…]")).toBe(false);
  await expect(app.press("role:button[Adding…]")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  expect(app.shows("text:Items: added")).toBe(false);
  expect(server.patches.length).toBe(1);
  await release(app);
  await app.waitFor("text:Items: added");
  await app.waitFor("role:button[Add item]");
  expect(app.enabled("role:button[Add item]")).toBe(true);
  expect(server.patches.length).toBe(1);
});

test("a failed pessimistic create shows its error and Try again persists it", async () => {
  const { server, app } = await layer();
  server.failNext("voice");
  await app.press("role:button[Add item]");
  await app.waitFor(SAVE_FAILED);
  expect(app.shows("text:Items: added")).toBe(false);
  await app.press("role:button[Try again]");
  await app.waitFor("text:Items: added");
  expect(server.patches.map((p) => p.status)).toEqual([500, 200]);
  expect(server.documents.voice.state.connected).toEqual(["added"]);
  expect(app.shows(SAVE_FAILED)).toBe(false);
});

test("a 409 adopts another device's change and fails the save with a note", async () => {
  const { server, app } = await layer();
  server.edit("voice", { connected: ["b"] });
  await hold(app);
  await app.press("role:button[Add item]");
  await release(app);
  await app.waitFor("text:Items: b");
  await app.waitFor("This changed on another device. Try again.");
  expect(server.patches.map((p) => p.status)).toEqual([409]);
  expect(server.documents.voice.state.connected).toEqual(["b"]);
});

test("a snapshot that answers after a newer save is ignored", async () => {
  const { server, app } = await layer();
  await hold(app);
  await hold(app);
  await app.press("role:button[Refresh]");
  await app.press("role:button[First]");
  await release(app, "PATCH");
  await app.waitFor("Saved");
  await release(app, "GET");
  expect(app.shows("text:Value: first")).toBe(true);
  expect(server.documents.voice.state.serverUrl).toBe("first");
});

test("sign-out discards queued operations and rejects them", async () => {
  const { app } = await layer();
  await hold(app);
  await app.press("role:button[First]");
  await app.waitFor("Saving");
  await app.press("role:button[Sign out]");
  await app.waitFor("Saved");
  await release(app);
  expect(app.shows("text:Value: first")).toBe(false);
  expect(app.shows("Saved")).toBe(true);
});
