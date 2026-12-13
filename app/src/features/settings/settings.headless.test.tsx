import { type App, expect, test } from "nsh/test";
import { open } from "../../../testing/test-app";

const entry = "../../../testing/settings-app.tsx";

async function openFromAccount(app: App) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.waitFor("text:Send with Enter");
}

test("on a narrow window the sections scroll sideways with Previous and Next", async () => {
  const app = await open(entry, { width: 390, height: 844 });
  await openFromAccount(app);
  expect(app.enabled("role:button[Previous settings sections]")).toBe(false);
  expect(app.enabled("role:button[Next settings sections]")).toBe(true);
  await app.press("role:button[Next settings sections]");
  await app.waitFor("role:button[Previous settings sections]");
  expect(app.enabled("role:button[Previous settings sections]")).toBe(true);
  await app.press("label:Settings >> role:button[Usage]");
  await app.waitFor("text:Send with Enter", { state: "gone" });
  await app.waitFor("role:header[Usage]");
  await app.press("role:button[Close user settings]");
  await app.waitFor("role:button[Close user settings]", { state: "gone" });
});

test("while a section's work runs, settings can't be switched or closed", async () => {
  const app = await open(entry, { width: 1280, height: 800 });
  await openFromAccount(app);
  app.host.send("settings-busy", true);
  await app.keyboard.press("escape");
  await app.waitFor("text:Send with Enter");
  expect(app.enabled("label:Settings >> role:button[Usage]")).toBe(false);
  expect(app.enabled("role:button[Close user settings]")).toBe(false);
  app.host.send("settings-busy", false);
  await app.press("label:Settings >> role:button[Usage]");
  await app.waitFor("text:Send with Enter", { state: "gone" });
});

test("a link to a section opens it, and to a section this app does not offer opens General", async () => {
  const app = await open(entry, { platform: "ios", width: 1280, height: 800 });
  app.host.send("open-settings", "usage");
  await app.waitFor("role:header[Usage]");
  await app.press("role:button[Close user settings]");
  // Only the desktop app updates itself.
  app.host.send("open-settings", "updates");
  await app.waitFor("text:Send with Enter");
  expect(app.shows("label:Settings >> role:button[Updates]")).toBe(false);
});
