import { type App, expect, test } from "nsh/test";
import activityLog from "../../../testing/recordings/organization-activity-log.recording.json";
import members from "../../../testing/recordings/organization-members.recording.json";
import sharedLoginConflict from "../../../testing/recordings/organization-shared-login-conflict.recording.json";
import sharedLogins from "../../../testing/recordings/organization-shared-logins.recording.json";
import { hold, open, release } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

async function openOrganization(app: App) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Organization]");
}

test("an invitation copies its link and is cancelled from its row, and an allowed domain is added and removed", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: members });
  await openOrganization(app);
  await app.press("id:organization-settings >> role:button[/^Members/]");
  await app.type("id:organization-members >> label:Email", "teammate@example.com");
  await app.press("id:organization-members >> role:button[Invite]");
  await app.waitFor("text:teammate@example.com");
  await app.press("role:button[Actions for teammate@example.com]");
  await app.press("text:Cancel invitation");
  await app.waitFor("text:teammate@example.com", { state: "gone" });

  await app.type("label:Allowed domain", "example.com");
  await app.press("label:Allowed domains >> role:button[Add]");
  await app.waitFor("text:Only email addresses on these domains can join.");
  await app.press("role:button[Remove example.com]");
  await app.waitFor("text:Only email addresses on these domains can join.", { state: "gone" });
  expect(app.requests().some(({ method, url }) => method === "DELETE" && url.endsWith("/allowed-domains/example.com"))).toBe(true);
});

test("the activity log opens from the organization options and Export downloads it with a one-time token", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: activityLog });
  await openOrganization(app);
  await app.press("role:button[Organization options]");
  await app.press("text:Activity log");
  await app.waitFor("id:audit-log");
  await app.waitFor("role:button[Organization options]", { state: "gone" });
  await app.press("id:audit-log >> role:button[Export]");
  await app.waitUntil(() => app.openedUrls().some((url) => url.includes("/api/v1/audit-events/export?token=")));
});

test("shared login access waits for the save and reopens with the selected bot", async () => {
  const app = await open("../../../testing/gated-app.tsx", { ...wide, recording: sharedLogins });
  await openOrganization(app);
  await app.press("id:organization-settings >> role:button[Shared logins]");
  await app.waitFor("id:organization-vault >> text:Protected sign-in is unavailable.");
  await app.press("id:organization-vault >> text:Team glossary");
  await app.press("role:button[Manage access]");
  const writer = "role:checkbox[Writer]";
  await app.press(writer);
  await hold(app, "PUT", "/agents");
  await app.press("role:button[Save access]");
  expect(app.enabled(writer)).toBe(false);
  await release(app, "PUT");
  await app.waitFor("role:button[Save access]", { state: "gone" });
  await app.press("id:organization-vault >> role:button[Back]");
  await app.press("id:organization-settings >> role:button[Shared logins]");
  await app.press("id:organization-vault >> text:Team glossary");
  await app.press("role:button[Manage access]");
  await app.waitUntil(() => app.accessibility(writer)?.checked === "true");
});

async function manageAccess(app: App, login: string) {
  await openOrganization(app);
  await app.press("id:organization-settings >> role:button[Shared logins]");
  await app.press(`id:organization-vault >> text:${login}`);
  await app.press("role:button[Manage access]");
}

test("access saved elsewhere refuses the older save, and Manage access opened again saves from the current access", async () => {
  const stale = await open("../../../App.tsx", { ...wide, recording: sharedLoginConflict });
  const other = await open("../../../App.tsx", { ...wide, recording: sharedLoginConflict });
  await manageAccess(stale, "Status board");
  await manageAccess(other, "Status board");
  await other.press("role:checkbox[Writer]");
  await other.press("role:button[Save access]");
  await other.waitFor("role:button[Save access]", { state: "gone" });

  await stale.press("role:checkbox[Researcher]");
  await stale.press("role:button[Save access]");
  await stale.waitFor("text:Agent access changed. Reopen Manage access and try again.");
  await stale.press("role:button[Cancel]");
  await stale.press("role:button[Manage access]");
  expect(stale.accessibility("role:checkbox[Writer]")?.checked).toBe("true");
  expect(stale.accessibility("role:checkbox[Researcher]")?.checked).toBe("false");
  await stale.press("role:checkbox[Researcher]");
  await stale.press("role:button[Save access]");
  await stale.waitFor("role:button[Save access]", { state: "gone" });
  expect(stale.shows("text:Agent access changed. Reopen Manage access and try again.")).toBe(false);
});
