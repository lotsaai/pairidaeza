import { type App, expect, test } from "nsh/test";
import bootstrap from "../../testing/recordings/api-bootstrap.recording.json";
import optimistic from "../../testing/recordings/api-optimistic.recording.json";
import pessimistic from "../../testing/recordings/api-pessimistic.recording.json";
import rapid from "../../testing/recordings/api-rapid.recording.json";
import signOut from "../../testing/recordings/api-sign-out.recording.json";
import snapshot from "../../testing/recordings/api-snapshot.recording.json";
import type { Recording } from "../../testing/replay";
import { hold, release, start } from "../../testing/test-app";

// The tests share this file's API (.mise/lib/test-api.sh) and run in order; each puts back what it saved with Reset. The test user
// starts with the language `en` (no value chosen) and no trusted site.

// A save answered after sign-out leaves `third` saved; the next test's Reset puts the language back.

async function layer(recording: Recording) {
  const app = await start("../../testing/api-test-app.tsx", { recording });
  await app.waitFor("ready");
  return app;
}

/** How many requests of `method` the app sent. */
const sent = (app: App, method: string) => app.requests().filter((request) => request.method === method).length;

/** Puts back what the test saved, and waits for it. */
async function reset(app: App) {
  await app.press("role:button[Reset]");
  await app.waitFor("text:Value: ");
  await app.waitFor("text:Items: none");
  await app.waitFor("Saved");
}

test("bootstrap reaches the configured route from the app origin", async () => {
  const app = await layer(bootstrap);
  await app.waitFor("text:Items: none");
  expect(app.requests().map(({ method, url }) => `${method} ${new URL(url).pathname.replace(/spaces\/[^/]+/u, "spaces/:id")}`)).toEqual([
    "GET /api/v1/data/bootstrap",
    "GET /api/v1/me/trusted-sites",
    "GET /api/v1/spaces/:id/memory",
  ]);
});

test("a save answered after sign-out changes nothing on screen", async () => {
  const app = await start("../../testing/api-test-app.tsx", { recording: signOut });
  await app.waitFor("text:Note: original");
  await hold(app);
  await app.press("role:button[Third]");
  await app.waitFor("Saving");
  await app.press("role:button[Sign out]");
  // Signing out clears what the workspace showed: the space's note.
  await app.waitFor("text:Note: none");
  await release(app);
  await app.waitFor("Saved");
  expect(app.shows("text:Value: third")).toBe(false);
  expect(app.shows("text:Note: none")).toBe(true);
});

test("an optimistic change shows at once while its save is held", async () => {
  const app = await layer(optimistic);
  await hold(app);
  await app.press("role:button[Second]");
  await app.waitFor("text:Value: second");
  await app.waitFor("Saving");
  expect(sent(app, "PATCH")).toBe(1);
  await release(app);
  await app.waitFor("Saved");
  const fresh = await layer(optimistic);
  await fresh.waitFor("text:Value: second");
  await reset(fresh);
});

test("rapid changes save in order and end with the latest value", async () => {
  const app = await layer(rapid);
  await hold(app);
  await app.press("role:button[First]");
  await app.press("role:button[Second]");
  await app.press("role:button[Third]");
  await app.waitFor("text:Value: third");
  expect(sent(app, "PATCH")).toBe(1);
  await release(app);
  await app.waitUntil(() => sent(app, "PATCH") === 3);
  await app.waitFor("Saved");
  const fresh = await layer(rapid);
  await fresh.waitFor("text:Value: third");
  await reset(fresh);
});

test("a pessimistic create shows its pending state, refuses a second press and appears once confirmed", async () => {
  const app = await layer(pessimistic);
  await hold(app);
  await app.press("role:button[Add item]");
  await app.waitFor("role:button[Adding…]");
  expect(app.enabled("role:button[Adding…]")).toBe(false);
  await expect(app.press("role:button[Adding…]")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  expect(app.shows("text:Items: added.example")).toBe(false);
  expect(sent(app, "POST")).toBe(1);
  await release(app);
  await app.waitFor("text:Items: added.example");
  await app.waitFor("role:button[Add item]");
  expect(app.enabled("role:button[Add item]")).toBe(true);
  expect(sent(app, "POST")).toBe(1);
  await reset(app);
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
  await reset(app);
});
