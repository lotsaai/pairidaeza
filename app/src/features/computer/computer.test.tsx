import { expect, test } from "nsh/test";
import settingsRecording from "../../../testing/recordings/computer-settings.recording.json";
import { open } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

// The test stack shows computer settings and runs no sandbox provider (crates/api-acceptance/src/scenarios/computers.rs).
test("computers say they are off on this server, check again, and say how to add a device", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: settingsRecording });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Computers]");
  await app.waitFor("text:Computers are off on this server.");
  await app.waitFor("text:Sign in to the desktop app on a computer to let your bots use it.");
  expect(app.shows("role:button[Setup help]")).toBe(true);

  await app.press("role:button[Check again]");
  await app.waitUntil(
    () => app.requests().filter(({ method, url }) => method === "GET" && url.endsWith("/api/v1/me/computers")).length === 2,
  );
  await app.waitFor("text:Computers are off on this server.");
  expect(app.shows("text:Computers are available. Reload or open a bot to continue.")).toBe(false);
});
