import { type App, expect, test } from "nsh/test";
import labsRecording from "../../../testing/recordings/labs-settings.recording.json";
import { open } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

const sent = (app: App) =>
  app
    .requests()
    .filter((request) => request.method === "PATCH" && request.url.endsWith("/api/v1/me/preferences"))
    .map(({ body }) => JSON.parse(body ?? "null"));

test("labs lists its features and turns one on and back off", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: labsRecording });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Labs]");
  for (const [title, description] of [
    ["Mail", "Read, reply to, and approve your bots' email conversations"],
    ["Calendar", "A unified calendar of dated records, routines, and meetings"],
    ["Tasks", "A shared task list and kanban board your bots can work on"],
    ["CRM", "Track contacts, deals, projects, and custom lists your bots keep up to date"],
    ["Short texts", "A bot setting to reply in a few short messages, like texting, with its working kept out of the chat"],
  ]) {
    await app.waitFor(`label:${title}`);
    await app.waitFor(`text:${description}`);
  }

  // On, then back off, so the test user keeps none.
  await app.press("label:Mail");
  await app.waitUntil(() => sent(app).length === 1);
  await app.waitUntil(() => app.accessibility("label:Mail")?.checked === "true");
  await app.press("label:Mail");
  await app.waitUntil(() => sent(app).length === 2);
  expect(sent(app)).toEqual([{ labToggle: { feature: "mail", enabled: true } }, { labToggle: { feature: "mail", enabled: false } }]);
});
