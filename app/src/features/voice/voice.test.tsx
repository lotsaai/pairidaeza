import { type App, expect, test } from "nsh/test";
import settingsRecording from "../../../testing/recordings/voice-settings.recording.json";
import { hold, open, release } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };
const unreachable = "http://127.0.0.1:9/v1";

const sent = (app: App, method: string, suffix: string) =>
  app
    .requests()
    .filter((request) => request.method === method && request.url.endsWith(suffix))
    .map(({ body }) => JSON.parse(body ?? "null"));

test("voice lists its providers, refuses a server it cannot reach after Connecting…, and turns automatic call language on and off", async () => {
  const app = await open("../../../testing/gated-app.tsx", { ...wide, recording: settingsRecording });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Voice]");
  await app.waitFor("text:Provider");

  await app.press("label:Provider");
  await app.press("Self-hosted");
  await app.waitFor("label:Server URL");
  await app.waitFor("label:Transcription model");
  await app.type("label:Server URL", unreachable);
  await hold(app, "PUT", "/providers/openai-compatible");
  await app.press("role:button[Connect]");
  await app.waitFor("role:button[Connecting…]");
  expect(app.enabled("role:button[Connecting…]")).toBe(false);
  expect(app.shows("text:Couldn't reach the speech server at http://127.0.0.1:9.")).toBe(false);
  await release(app, "PUT");
  await app.waitFor("text:Couldn't reach the speech server at http://127.0.0.1:9.");
  expect(sent(app, "PUT", "/api/v1/me/voice/providers/openai-compatible")).toEqual([
    { apiKey: "", baseUrl: unreachable, sttBaseUrl: "", sttApiKey: "" },
  ]);
  expect(app.shows("role:button[Disconnect]")).toBe(false);

  await app.press("label:Detect call language automatically");
  await app.waitUntil(() => sent(app, "PATCH", "/api/v1/me/preferences").length === 1);
  await app.press("label:Detect call language automatically");
  await app.waitUntil(() => sent(app, "PATCH", "/api/v1/me/preferences").length === 2);
  expect(sent(app, "PATCH", "/api/v1/me/preferences")).toEqual([{ callAutoLanguage: true }, { callAutoLanguage: false }]);
});
