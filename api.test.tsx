import { type App, expect, test } from "nsh/test";
import { fixtureServer } from "./test-app";

const SAVE_FAILED = "Couldn't save. Try again.";

/** The layer's test app against a fixture server holding a `test` document. */
async function layer() {
  const server = await fixtureServer();
  server.documents.test = { revision: 0, state: { value: "initial", items: [] } };
  const app = await server.start("./api-test-app.tsx");
  await app.waitFor("text:Value: initial");
  return { server, app };
}

/** Moves app time, so a delayed answer arrives. */
const elapse = (app: App, ms: number) => app.clock!.runFor(ms);

test("bootstrap reaches the configured route from the app origin", async () => {
  const { app } = await layer();
  expect(app.shows("ready")).toBe(true);
  expect(app.requests().map(({ method, url }) => `${method} ${new URL(url).pathname}`)).toEqual(["GET /api/data/bootstrap"]);
});

test("an optimistic change shows at once while its save is held", async () => {
  const { server, app } = await layer();
  server.delayNext("test", 1000);
  await app.press("role:button[First]");
  await app.waitFor("text:Value: first");
  await app.waitFor("Saving");
  expect(server.patches.map((p) => p.changes)).toEqual([{ value: "first" }]);
  await elapse(app, 1500);
  await app.waitFor("Saved");
  expect(app.shows("text:Value: first")).toBe(true);
  expect(server.documents.test.state.value).toBe("first");
});

test("a failed optimistic save rolls back only its own change and keeps later edits", async () => {
  const { server, app } = await layer();
  server.delayNext("test", 1000);
  server.failNext("test");
  await app.press("role:button[First]");
  await app.press("role:button[Second]");
  await app.waitFor("text:Value: second");
  await elapse(app, 1500);
  await app.waitFor("Saved");
  expect(server.patches.map((p) => [p.changes.value, p.status])).toEqual([
    ["first", 500],
    ["second", 200],
  ]);
  expect(app.shows("text:Value: second")).toBe(true);
  expect(app.shows(SAVE_FAILED)).toBe(true);
  expect(server.documents.test.state.value).toBe("second");
});

test("rapid changes coalesce into the latest value with one save in flight", async () => {
  const { server, app } = await layer();
  server.delayNext("test", 1000);
  await app.press("role:button[First]");
  await app.press("role:button[Second]");
  await app.press("role:button[Third]");
  expect(server.patches.length).toBe(1);
  await elapse(app, 1500);
  await app.waitFor("Saved");
  expect(server.patches.map((p) => [p.changes.value, p.status])).toEqual([
    ["first", 200],
    ["third", 200],
  ]);
  expect(server.documents.test.state.value).toBe("third");
});

test("a pessimistic create shows its pending state, refuses a second press and appears once confirmed", async () => {
  const { server, app } = await layer();
  server.delayNext("test", 1000);
  await app.press("role:button[Add item]");
  await app.waitFor("role:button[Adding…]");
  expect(app.enabled("role:button[Adding…]")).toBe(false);
  await expect(app.press("role:button[Adding…]")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  expect(app.shows("text:Items: added")).toBe(false);
  expect(server.patches.length).toBe(1);
  await elapse(app, 1500);
  await app.waitFor("text:Items: added");
  await app.waitFor("role:button[Add item]");
  expect(app.enabled("role:button[Add item]")).toBe(true);
  expect(server.patches.length).toBe(1);
});

test("a failed pessimistic create shows its error and Try again persists it", async () => {
  const { server, app } = await layer();
  server.failNext("test");
  await app.press("role:button[Add item]");
  await app.waitFor(SAVE_FAILED);
  expect(app.shows("text:Items: added")).toBe(false);
  await app.press("role:button[Try again]");
  await app.waitFor("text:Items: added");
  expect(server.patches.map((p) => p.status)).toEqual([500, 200]);
  expect(server.documents.test.state.items).toEqual(["added"]);
  expect(app.shows(SAVE_FAILED)).toBe(false);
});

test("a 409 rebases pending changes over another device's change", async () => {
  const { server, app } = await layer();
  server.edit("test", { items: ["b"] });
  server.delayNext("test", 1000);
  server.delayNext("test", 1000);
  await app.press("role:button[Add item]");
  await elapse(app, 1500);
  // The server's state is the confirmed state before the rebased save arrives.
  await app.waitFor("text:Items: b");
  // The rebased save is sent once the 409 was adopted, a moment after the app shows the server's items.
  await app.waitUntil(() => server.patches.length === 2);
  expect(server.patches.map((p) => p.status)).toEqual([409, 200]);
  await elapse(app, 1500);
  await app.waitFor("text:Items: b,added");
  expect(server.documents.test.state.items).toEqual(["b", "added"]);
});

test("a snapshot that answers after a newer save is ignored", async () => {
  const { server, app } = await layer();
  server.delayBootstrap(3000);
  server.delayNext("test", 1000);
  await app.press("role:button[Refresh]");
  await app.press("role:button[First]");
  await elapse(app, 1500);
  await app.waitFor("Saved");
  await elapse(app, 2000);
  expect(app.shows("text:Value: first")).toBe(true);
  expect(server.documents.test.state.value).toBe("first");
});

test("sign-out discards queued operations and rejects them", async () => {
  const { server, app } = await layer();
  server.delayNext("test", 1000);
  await app.press("role:button[First]");
  await app.waitFor("Saving");
  await app.press("role:button[Sign out]");
  await app.waitFor("Saved");
  await elapse(app, 1500);
  expect(app.shows("text:Value: first")).toBe(false);
  expect(app.shows("Saved")).toBe(true);
});
