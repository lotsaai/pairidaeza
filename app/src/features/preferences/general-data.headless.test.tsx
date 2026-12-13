import { expect, test } from "nsh/test";
import { exportArchive } from "../../../testing/export-archive";
import { open, showInChats } from "../../../testing/test-app";

test("Export opens a one-time download, and an export imports back as new spaces", async () => {
  const app = await open("../../../App.tsx", { width: 1280, height: 800 });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.waitFor("text:Send with Enter");
  await app.press("role:button[Export data]");
  await app.waitUntil(() => app.openedUrls().some((url) => url.includes("/api/v1/me/export?token=")));

  app.onPick((pick) => {
    expect(pick.kind).toBe("files");
    return [{ name: "pairidaeza-export.zip", type: "application/zip", data: exportArchive() }];
  });
  await app.press("role:button[Import data]");
  await app.waitFor("text:Imported", { timeout: 30_000 });

  // Deletes the imported space, so the files after this one see the test user's spaces only.
  await app.press("role:button[Close user settings]");
  await showInChats(app, "role:button[Actions for Imported notes]");
  app.onDialog(() => "Delete space");
  await app.press("role:button[Actions for Imported notes]");
  await app.press("text:Delete space");
  await app.waitFor("role:button[Actions for Imported notes]", { state: "gone" });
});
