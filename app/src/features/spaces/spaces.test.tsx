import { expect, test } from "nsh/test";
import spacesPage from "../../../testing/recordings/spaces-page.recording.json";
import { open } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

test("a space's page copies an invite link, cancels the open invites and exports the space's bots", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: spacesPage });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Spaces]");
  await app.press("id:settings-spaces >> role:button[Manage Personal]");
  // Policies show only once someone else belongs; the members section shows on every space's page.
  await app.waitFor("id:space-settings >> id:space-members-settings");

  await app.press("id:space-members-settings >> role:button[Invite]");
  await app.press("text:Copy invite link");
  await app.waitUntil(() => app.requests().some(({ method, url }) => method === "POST" && url.endsWith("/invites")));
  await app.press("id:space-members-settings >> role:button[More]");
  await app.press("text:Cancel open invites");
  await app.waitUntil(() => app.requests().some(({ method, url }) => method === "DELETE" && url.endsWith("/invites")));

  await app.press("id:space-settings >> role:button[Export bots]");
  await app.press("role:button[/^Export \\d+ bots?$/]");
  await app.waitUntil(() => app.openedUrls().some((url) => url.includes("/api/v1/bots/export?token=")));
  expect(app.requests().some(({ method, url }) => method === "POST" && url.endsWith("/bots/export-token"))).toBe(true);
});
