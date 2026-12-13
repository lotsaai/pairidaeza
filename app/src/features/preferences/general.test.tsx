import { type App, expect, test } from "nsh/test";
import accountName from "../../../testing/recordings/general-account-name.recording.json";
import apiKey from "../../../testing/recordings/general-api-key.recording.json";
import exportData from "../../../testing/recordings/general-export.recording.json";
import preferences from "../../../testing/recordings/general-preferences.recording.json";
import { open } from "../../../testing/test-app";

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
  // Gives the shared test user their name back.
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
  // Stream replies waits for the server before it shows the change.
  await app.waitUntil(() => checked(app, "Stream replies") === !streaming);
  await app.press("label:Language");
  await app.press("text:English");
  await app.waitFor("label:Language >> text:English");
  await app.press("label:Load web images automatically");
  await app.waitUntil(() => checked(app, "Load web images automatically") === images);
  await app.press("label:Stream replies");
  await app.waitUntil(() => checked(app, "Stream replies") === streaming);
  // The 21 app languages are offered, each named in itself.
  await app.press("label:Language");
  for (const language of ["العربية", "Bahasa Indonesia", "Italiano"]) await app.waitFor(`text:${language}`);
  // The menu draws the rows in view; the last ones show once it scrolls to its end.
  await app.scroll("text:Italiano", 2_000);
  for (const language of ["Українська", "Tiếng Việt"]) await app.waitFor(`text:${language}`);
});

test("a new API key shows once with Copy, lists by its start, and Delete asks first", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: apiKey });
  await openGeneral(app);
  await app.press("role:button[Create key]");
  await app.type("label:Key name", "General key journey");
  // The sidebar's Create shares the button's name; the field's return key creates the key as its button does.
  await app.submit("label:Key name");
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
  // The test user connected no MCP client, so the group is hidden (McpClientsSettings.tsx:28).
  expect(app.shows("text:MCP clients")).toBe(false);
});

test("Export opens a one-time download of the person's data in the browser", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: exportData });
  await openGeneral(app);
  await app.press("role:button[Export data]");
  await app.waitUntil(() => app.openedUrls().some((url) => url.includes("/api/v1/me/export?token=")));
});
