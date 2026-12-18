import { type App, expect, test } from "nsh/test";
import renameConflict from "../../../testing/recordings/spaces-rename-conflict.recording.json";
import spacesPage from "../../../testing/recordings/spaces-page.recording.json";
import { hold, open, release } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };
const name = "id:space-settings >> label:Name";

async function openSpace(app: App, space: string) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Spaces]");
  await app.press(`id:settings-spaces >> role:button[Manage ${space}]`);
  await app.waitFor(name);
}

async function rename(app: App, next: string) {
  await app.clear(name);
  await app.type(name, next);
  await app.submit(name);
  await app.waitUntil(() => app.enabled(name));
}

test("a space's page copies an invite link, cancels the open invites and exports the space's bots", async () => {
  const app = await open("../../../testing/gated-app.tsx", { ...wide, recording: spacesPage });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Spaces]");
  await app.press("id:settings-spaces >> role:button[Manage Personal]");
  await app.waitFor("id:space-settings >> id:space-members-settings");

  await app.press("id:space-members-settings >> role:button[Invite]");
  await app.press("text:Copy invite link");
  await app.waitUntil(() => app.requests().some(({ method, url }) => method === "POST" && url.endsWith("/invites")));
  await app.press("id:space-members-settings >> role:button[More]");
  await app.press("text:Cancel open invites");
  await app.waitUntil(() => app.requests().some(({ method, url }) => method === "DELETE" && url.endsWith("/invites")));

  await app.press("id:space-settings >> role:button[Export bots]");
  const researcher = "id:export-019b0a00-0000-7000-8000-000000000003";
  const launchTeam = "id:export-019b0a00-0000-7000-8000-000000000008";
  await app.press(researcher);
  expect(app.accessibility(launchTeam)?.checked).toBe("mixed");
  await app.press(researcher);
  await hold(app, "POST", "/bots/export-token");
  const exportButton = "role:alertdialog >> role:button[/^Export \\d+ bots?$/]";
  await app.press(exportButton);
  expect(app.enabled(exportButton)).toBe(false);
  expect(app.openedUrls().some((url) => url.includes("/api/v1/bots/export?token="))).toBe(false);
  await release(app, "POST");
  await app.waitUntil(() => app.openedUrls().some((url) => url.includes("/api/v1/bots/export?token=")));
  expect(app.requests().some(({ method, url }) => method === "POST" && url.endsWith("/bots/export-token"))).toBe(true);
});

test("a rename made elsewhere refuses the older one, shows the current name, and renaming again saves", async () => {
  const stale = await open("../../../App.tsx", { ...wide, recording: renameConflict });
  const other = await open("../../../App.tsx", { ...wide, recording: renameConflict });
  await openSpace(stale, "Stale name");
  await openSpace(other, "Stale name");
  await rename(other, "Named elsewhere");
  expect(other.value(name)).toBe("Named elsewhere");

  await rename(stale, "Named here");
  await stale.waitFor("text:Could not rename space");
  expect(stale.value(name)).toBe("Named elsewhere");
  await rename(stale, "Named here");
  await stale.waitFor("text:Could not rename space", { state: "gone" });
  expect(stale.value(name)).toBe("Named here");

  const fresh = await open("../../../App.tsx", { ...wide, recording: renameConflict });
  await fresh.press("role:button[Account]");
  await fresh.press("text:Settings");
  await fresh.press("label:Settings >> role:button[Spaces]");
  await fresh.waitFor("id:settings-spaces >> role:button[Manage Named here]");
});
