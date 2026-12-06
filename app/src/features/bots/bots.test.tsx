import { expect, test } from "nsh/test";
import { createBot, open, unique } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

test("created bot survives a new session", async () => {
  const app = await open("../../../App.tsx", wide);
  const name = unique("Durable");
  await createBot(app, name);
  const fresh = await open("../../../App.tsx", wide);
  await fresh.waitFor(`role:button[${name}]`);
});

test("an edit made on another device shows the conflict and keeps the local draft", async () => {
  const other = await open("../../../App.tsx", wide);
  const name = unique("Contested");
  await createBot(other, name);
  const stale = await open("../../../App.tsx", wide);
  await other.press(`role:button[${name} details]`);
  await other.type("label:Bot instructions", "Changed elsewhere");
  await other.waitUntil(() => other.requests().some((request) => request.method === "PUT"));
  await stale.press(`role:button[${name}]`);
  await stale.press(`role:button[${name} details]`);
  await stale.type("label:Bot instructions", " Local draft");
  await stale.waitFor("Bot changed elsewhere. Reload to resolve the conflict; your edits remain here.");
  expect(stale.value("label:Bot instructions")).toContain("Local draft");
});

test("instruction edits persist on reload", async () => {
  const app = await open("../../../App.tsx", wide);
  const name = unique("Instructed");
  await createBot(app, name);
  await app.press(`role:button[${name} details]`);
  await app.type("label:Bot instructions", "Persist this instruction");
  // The account menu says Saving… until every save is answered.
  await app.press("role:button[Account]");
  await app.waitFor("text:Saving…", { state: "gone" });
  const fresh = await open("../../../App.tsx", wide);
  await fresh.press(`role:button[${name}]`);
  await fresh.press(`role:button[${name} details]`);
  await fresh.waitFor("text:Persist this instruction");
});

test("the default bot offers no Delete", async () => {
  const app = await open("../../../App.tsx", wide);
  await app.rightClick("role:button[Assistant]");
  await app.waitFor("role:menuitem[Archive]");
  expect(app.shows("role:menuitem[Delete…]")).toBe(false);
});
