import { type App, expect, test } from "nsh/test";
import modeRecording from "../../../testing/recordings/approvals-mode.recording.json";
import rulesRecording from "../../../testing/recordings/approvals-rules.recording.json";
import spendingRecording from "../../../testing/recordings/approvals-spending.recording.json";
import { open } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

async function openSettings(app: App, section: string) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press(`label:Settings >> role:button[${section}]`);
}

test("Auto is offered once an approval model is set, and each mode says what it does", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: modeRecording });
  await openSettings(app, "Models");
  // The seeded connection's provider lists the test model, deepseek-v4.1-flash, live; it becomes the approval model.
  await app.press("id:model-role-approval >> role:button[/^Change /]");
  // The provider lists many models live; the picker draws the rows in view, so search finds the one this test picks.
  await app.type("label:Search models", "deepseek-v4.1-flash");
  await app.waitFor("label:Model options >> text:deepseek-v4.1-flash", { timeout: 30_000 });
  await app.press("label:Model options >> text:deepseek-v4.1-flash");
  await app.waitFor("id:model-role-approval >> role:button[Add fallback]");

  await app.press("label:Settings >> role:button[Approvals]");
  await app.waitFor("text:A model approves routine actions and asks you about the rest.");
  await app.press("id:approval-mode >> text:Never ask");
  await app.waitFor("text:Asks only before purchases and the first use of your computer. Only Block rules apply.");
  await app.press("id:approval-mode >> text:Auto");
  await app.waitFor("text:A model approves routine actions and asks you about the rest.");
  const modes = app.requests().filter(({ method, url }) => method === "PUT" && url.endsWith("/api/v1/me/approvals/mode"));
  expect(modes.map(({ body }) => JSON.parse(body ?? "null")?.mode)).toEqual(["never", "auto"]);

  // The files after this one run without an approval model.
  await app.press("label:Settings >> role:button[Models]");
  await app.press("id:model-role-approval >> role:button[deepseek-v4.1-flash options]");
  await app.press("text:Remove");
  await app.waitFor("id:model-role-approval >> role:button[Change deepseek-v4.1-flash]", { state: "gone" });
});

test("a tool's rule asks, then blocks, and a tool approved every time offers no Allow", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: rulesRecording });
  await openSettings(app, "Approvals");
  await app.waitFor("text:Rules");
  await app.press("role:button[Add rule]");
  await app.type("label:Search tools", "Send email");
  await app.press("label:Tools >> text:Send email");
  await app.waitFor("id:approval-rules-require_approval >> text:Send email");
  await app.press("label:Send email >> text:Block");
  await app.waitFor("id:approval-rules-deny >> text:Send email");
  expect(app.shows("id:approval-rules-require_approval")).toBe(false);

  await app.press("role:button[Add rule]");
  await app.type("label:Search tools", "child instructions");
  await app.press("label:Tools >> text:Set child instructions");
  await app.waitFor("id:approval-rules-require_approval >> text:Set child instructions");
  expect(app.shows("label:Set child instructions >> text:Block")).toBe(true);
  expect(app.shows("label:Set child instructions >> text:Allow")).toBe(false);

  // Removes both, so the test user's account keeps no rules.
  await app.press("role:button[Remove Send email]");
  await app.waitFor("id:approval-rules-deny", { state: "gone" });
  await app.press("role:button[Remove Set child instructions]");
  await app.waitFor("id:approval-rules-require_approval", { state: "gone" });
});

test("a spending limit is set from its form and removed again, beside the payments bots made", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: spendingRecording });
  await openSettings(app, "Approvals");
  // The seed's payment by Finance makes the setting relevant.
  await app.waitFor("id:spending-payments >> text:groceries.example.com");
  await app.waitFor("id:spending-payments >> text:$23.40");
  await app.waitFor("id:spending-limit >> text:None");
  await app.press("id:spending-limit >> role:button[Set]");
  await app.type("label:Amount", "50");
  await app.press("id:spending-limit >> role:button[Save]");
  await app.waitFor("text:$50.00 a month");
  await app.press("id:spending-limit >> role:button[Edit]");
  await app.press("id:spending-limit >> role:button[Remove]");
  await app.waitFor("id:spending-limit >> text:None");
  expect(app.shows("text:$50.00 a month")).toBe(false);
});
