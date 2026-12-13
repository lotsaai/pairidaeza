import { expect, test } from "nsh/test";
import settingsRecording from "../../../testing/recordings/usage-settings.recording.json";
import { open } from "../../../testing/test-app";

const usageRead = (range: string) => (request: { method: string; url: string }) =>
  request.method === "GET" && request.url.endsWith(`/api/v1/me/usage?range=${range}`);

// The test user's usage depends on the runs earlier tests made, so the journey checks what the page reads and shows, not its numbers
// (crates/api-acceptance/src/scenarios/usage.rs).
test("usage reads the server's breakdown for thirty days, then for the date range picked", async () => {
  const app = await open("../../../App.tsx", { width: 1280, height: 800, recording: settingsRecording });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Usage]");
  await app.waitUntil(() => app.requests().some(usageRead("30d")));
  await app.waitFor("text:Runs");
  await app.waitFor("text:Tokens");
  await app.waitFor("text:All bots");
  await app.waitFor("text:All models");

  await app.press("label:Date range >> text:7 days");
  await app.waitUntil(() => app.requests().some(usageRead("7d")));
  await app.waitFor("label:Loading usage…", { state: "gone" });
  expect(app.shows("text:Could not load usage.")).toBe(false);
});
