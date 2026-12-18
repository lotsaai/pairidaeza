import { type App, expect, test } from "nsh/test";
import accountName from "../../../testing/recordings/general-account-name.recording.json";
import apiKey from "../../../testing/recordings/general-api-key.recording.json";
import exportData from "../../../testing/recordings/general-export.recording.json";
import languageLate from "../../../testing/recordings/general-language-late.recording.json";
import preferences from "../../../testing/recordings/general-preferences.recording.json";
import { hold, open, release } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

async function openGeneral(app: App) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.waitFor("text:Send with Enter");
}

const checked = (app: App, label: string) => app.accessibility(`label:${label}`)?.checked === "true";

test("the account name saves through the server and the row shows it", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: accountName });
  await openGeneral(app);
  await app.press("role:button[Edit]");
  const original = app.value("label:Name") ?? "";
  await app.clear("label:Name");
  await app.type("label:Name", "Settings Name Tester");
  await app.press("role:button[Save]");
  await app.waitFor("text:Settings Name Tester");
  expect(app.shows("label:Name")).toBe(false);
  await app.press("role:button[Edit]");
  await app.clear("label:Name");
  await app.type("label:Name", original);
  await app.press("role:button[Save]");
  await app.waitFor("text:Settings Name Tester", { state: "gone" });
});

test("Escape cancels a name edit without a save", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: accountName });
  await openGeneral(app);
  await app.press("role:button[Edit]");
  await app.type("label:Name", "Never saved");
  await app.keyboard.press("escape");
  await app.waitFor("label:Name", { state: "gone" });
  expect(app.shows("text:Never saved")).toBe(false);
  await app.waitFor("text:Send with Enter");
});

test("the language and chat switches save, one save per control", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: preferences });
  await openGeneral(app);
  await app.press("label:Language");
  await app.press("text:Deutsch");
  await app.waitFor("label:Language >> text:Deutsch");
  const images = checked(app, "Load web images automatically");
  await app.press("label:Load web images automatically");
  await app.waitUntil(() => checked(app, "Load web images automatically") === !images);
  const streaming = checked(app, "Stream replies");
  await app.press("label:Stream replies");
  await app.waitUntil(() => checked(app, "Stream replies") === !streaming);
  await app.press("label:Language");
  await app.press("text:English");
  await app.waitFor("label:Language >> text:English");
  await app.press("label:Load web images automatically");
  await app.waitUntil(() => checked(app, "Load web images automatically") === images);
  await app.press("label:Stream replies");
  await app.waitUntil(() => checked(app, "Stream replies") === streaming);
  await app.press("label:Language");
  for (const language of ["العربية", "Bahasa Indonesia", "Italiano"]) await app.waitFor(`text:${language}`);
  await app.scroll("text:Italiano", 2_000);
  for (const language of ["Українська", "Tiếng Việt"]) await app.waitFor(`text:${language}`);
});

test("a language's late answer does not replace the language picked after it", async () => {
  const app = await open("../../../testing/gated-app.tsx", { ...wide, recording: languageLate });
  await openGeneral(app);
  const saves = () => app.requests().filter(({ method, url }) => method === "PATCH" && url.endsWith("/api/v1/me/preferences")).length;
  await hold(app, "PATCH", "/api/v1/me/preferences");
  await hold(app, "PATCH", "/api/v1/me/preferences");
  await app.press("label:Language");
  await app.press("text:Deutsch");
  await app.waitFor("label:Language >> text:Deutsch");
  await app.press("label:Language");
  await app.press("text:Français");
  await app.waitFor("label:Language >> text:Français");
  await app.waitUntil(() => saves() === 2);
  await release(app, "PATCH", true);
  await release(app, "PATCH");
  await app.waitFor("text:Send with Enter");
  expect(app.shows("label:Language >> text:Français")).toBe(true);
  await app.press("label:Language");
  await app.press("text:English");
  await app.waitFor("label:Language >> text:English");
});

test("a new API key shows once with Copy, lists by its start, and Delete asks first", async () => {
  const app = await open("../../../testing/gated-app.tsx", { ...wide, recording: apiKey });
  await openGeneral(app);
  await app.press("role:button[Create key]");
  await app.type("label:Key name", "General key journey");
  await hold(app, "POST", "/api/v1/me/api-keys");
  await app.submit("label:Key name");
  expect(app.enabled("id:settings >> role:button[Create]")).toBe(false);
  expect(app.shows("id:api-key-created")).toBe(false);
  await release(app, "POST");
  await app.waitFor("id:api-key-created");
  await app.waitFor("text:Copy it now. It won't be shown again.");
  await app.press("role:button[Copy key]");
  await app.waitFor("role:button[Copied]");
  await app.waitFor("text:Never used");
  await app.press("role:button[Delete General key journey]");
  await app.waitFor('text:Delete "General key journey"?');
  await app.waitFor("text:Anything using this key stops working.");
  await app.press("role:alertdialog >> role:button[Delete]");
  await app.waitFor("role:button[Delete General key journey]", { state: "gone" });
});

test("MCP clients show only once one acts for the person", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: exportData });
  await openGeneral(app);
  await app.waitFor("text:API keys");
  expect(app.shows("text:MCP clients")).toBe(false);
});

test("Export opens a one-time download of the person's data in the browser", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: exportData });
  await openGeneral(app);
  await app.press("role:button[Export data]");
  await app.waitUntil(() => app.openedUrls().some((url) => url.includes("/api/v1/me/export?token=")));
});
