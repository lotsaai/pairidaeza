import { type App, expect, test } from "nsh/test";
import bootstrap from "../../testing/recordings/api-bootstrap.recording.json";
import optimistic from "../../testing/recordings/api-optimistic.recording.json";
import pessimistic from "../../testing/recordings/api-pessimistic.recording.json";
import rapid from "../../testing/recordings/api-rapid.recording.json";
import signOut from "../../testing/recordings/api-sign-out.recording.json";
import snapshot from "../../testing/recordings/api-snapshot.recording.json";
import type { Recording } from "../../testing/replay";
import { hold, release, start } from "../../testing/test-app";

// The tests share this file's API (.mise/lib/test-api.sh) and run in order: each starts from what the ones before it saved.
// The seeded `voice` document starts with no `serverUrl` and `openai` connected.

async function layer(recording: Recording) {
  const app = await start("../../testing/api-test-app.tsx", { recording });
  await app.waitFor("ready");
  return app;
}

/** How many `voice` saves the app sent. */
const patches = (app: App) => app.requests().filter(({ method }) => method === "PATCH").length;

test("bootstrap reaches the configured route from the app origin", async () => {
  const app = await layer(bootstrap);
  await app.waitFor("text:Items: openai");
  expect(app.requests().map(({ method, url }) => `${method} ${new URL(url).pathname}`)).toEqual(["GET /api/v1/data/bootstrap"]);
});

test("a save answered after sign-out changes nothing on screen", async () => {
  const app = await start("../../testing/api-test-app.tsx", { recording: signOut });
  await app.waitFor("ready");
  await hold(app);
  await app.press("role:button[Third]");
  await app.waitFor("Saving");
  await app.press("role:button[Sign out]");
  await app.waitFor("text:Items: openai", { state: "gone" });
  await release(app);
  await app.waitFor("Saved");
  expect(app.shows("text:Value: third")).toBe(false);
  expect(app.shows("text:Items: openai")).toBe(false);
});

test("an optimistic change shows at once while its save is held", async () => {
  const app = await layer(optimistic);
  await hold(app);
  await app.press("role:button[Second]");
  await app.waitFor("text:Value: second");
  await app.waitFor("Saving");
  expect(patches(app)).toBe(1);
  await release(app);
  await app.waitFor("Saved");
  const fresh = await layer(optimistic);
  await fresh.waitFor("text:Value: second");
});

test("rapid changes save in order and end with the latest value", async () => {
  const app = await layer(rapid);
  await hold(app);
  await app.press("role:button[First]");
  await app.press("role:button[Second]");
  await app.press("role:button[Third]");
  await app.waitFor("text:Value: third");
  expect(patches(app)).toBe(1);
  await release(app);
  await app.waitUntil(() => patches(app) === 3);
  await app.waitFor("Saved");
  const fresh = await layer(rapid);
  await fresh.waitFor("text:Value: third");
});

test("a pessimistic create shows its pending state, refuses a second press and appears once confirmed", async () => {
  const app = await layer(pessimistic);
  await hold(app);
  await app.press("role:button[Add item]");
  await app.waitFor("role:button[Adding…]");
  expect(app.enabled("role:button[Adding…]")).toBe(false);
  await expect(app.press("role:button[Adding…]")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  expect(app.shows("text:Items: openai,added")).toBe(false);
  expect(patches(app)).toBe(1);
  await release(app);
  await app.waitFor("text:Items: openai,added");
  await app.waitFor("role:button[Add item]");
  expect(app.enabled("role:button[Add item]")).toBe(true);
  expect(patches(app)).toBe(1);
});

test("a snapshot that answers after a newer save is ignored", async () => {
  const app = await layer(snapshot);
  await hold(app);
  await hold(app);
  await app.press("role:button[Refresh]");
  await app.press("role:button[Second]");
  await release(app, "PATCH");
  await app.waitFor("Saved");
  await release(app, "GET");
  expect(app.shows("text:Value: second")).toBe(true);
});
