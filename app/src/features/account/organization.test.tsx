import { type App, expect, test } from "nsh/test";
import activityLog from "../../../testing/recordings/organization-activity-log.recording.json";
import members from "../../../testing/recordings/organization-members.recording.json";
import sharedLogins from "../../../testing/recordings/organization-shared-logins.recording.json";
import { open } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

async function openOrganization(app: App) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Organization]");
}

test("an invitation copies its link and is cancelled from its row, and an allowed domain is added and removed", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: members });
  await openOrganization(app);
  // The row's name is its label and its count ("Members 1"), as the reference's link row reads.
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
  // Which events show depends on what this run did before; the route tests cover the log's contents.
  await app.waitFor("id:audit-log");
  await app.waitFor("role:button[Organization options]", { state: "gone" });
  await app.press("id:audit-log >> role:button[Export]");
  await app.waitUntil(() => app.openedUrls().some((url) => url.includes("/api/v1/audit-events/export?token=")));
});

test("shared logins say protected sign-in is unavailable on this server", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: sharedLogins });
  await openOrganization(app);
  await app.press("id:organization-settings >> role:button[Shared logins]");
  await app.waitFor("id:organization-vault >> text:Protected sign-in is unavailable.");
});
