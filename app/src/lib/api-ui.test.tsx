import { test } from "nsh/test";
import conflict from "../../testing/recordings/api-ui-conflict.recording.json";
import freshSession from "../../testing/recordings/api-ui-fresh-session.recording.json";
import { createBot, open, start } from "../../testing/test-app";

// Two apps at once, as two devices of one user: the desktops and the web run them side by side, a phone runs one.

test("a UI-created bot and connected app survive a fresh UI session", async () => {
  const app = await open("../../App.tsx", { width: 1280, height: 800, recording: freshSession });
  const name = "Persistence probe";
  await createBot(app, name);
  await app.press("text:Connect apps");
  await app.press("role:button[Add Notion]");
  await app.press("id:close-integrations");
  await app.waitFor("text:5 apps connected");

  const fresh = await open("../../App.tsx", { width: 1280, height: 800, recording: freshSession });
  await fresh.waitFor(`role:button[${name}]`);
  await fresh.waitFor("text:5 apps connected");
});

test("a save refused because another device wrote first fails with a note and changes nothing", async () => {
  const stale = await start("../../testing/api-test-app.tsx", { recording: conflict });
  await stale.waitFor("ready");
  const other = await start("../../testing/api-test-app.tsx", { recording: conflict });
  await other.waitFor("ready");
  await other.press("role:button[First]");
  // "Saved" shows before the press too: wait for the PATCH to go out, then for its answer.
  await other.waitUntil(() => other.requests().some((request) => request.method === "PATCH"));
  await other.waitFor("Saved");
  const items = stale.shows("text:Items: openai,added") ? "text:Items: openai,added" : "text:Items: openai";
  await stale.press("role:button[Add item]");
  await stale.waitFor("This changed on another device. Try again.");
  await stale.waitFor(items);
});
