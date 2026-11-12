import { expect, test } from "nsh/test";
import { fixtureApps } from "./test-app";

test("created bot survives a new session", async () => {
  const open = await fixtureApps();
  const app = await open("./App.tsx", { width: 1280, height: 800 });
  await app.press("role:button[Create]");
  await app.press("text:New bot");
  await app.type("label:Bot name", "Durable bot");
  await app.press("role:button[Create bot]");
  await app.waitFor("role:button[Durable bot]");
  const fresh = await open("./App.tsx", { width: 1280, height: 800 });
  await fresh.waitFor("role:button[Durable bot]");
  expect(fresh.texts()).toContain("Durable bot");
});

test("failed creation keeps the draft for retry", async () => {
  const open = await fixtureApps();
  const app = await open("./App.tsx", { width: 1280, height: 800, network: { "POST */api/bots": { status: 500 } } });
  await app.press("role:button[Create]");
  await app.press("text:New bot");
  await app.type("label:Bot name", "Retry bot");
  await app.press("role:button[Create bot]");
  await app.waitFor("text:Error: Creating bot failed (HTTP 500)");
  expect(app.shows("role:button[Cancel]")).toBe(true);
  expect(await app.value("label:Bot name")).toBe("Retry bot");
});

test("a conflicting edit remains visible and reports the conflict", async () => {
  const open = await fixtureApps();
  const app = await open("./App.tsx", { width: 1280, height: 800, network: { "PUT */api/bots/*": { status: 409 } } });
  await app.press("role:button[Writer]");
  await app.press("role:button[Writer details]");
  await app.type("label:Bot instructions", " Local draft");
  await app.waitFor("text:Error: Bot changed elsewhere. Reload to resolve the conflict; your edits remain here.");
  expect(app.shows("role:button[Retry saving]")).toBe(true);
});

test("instruction edits persist on reload", async () => {
  const open = await fixtureApps();
  const app = await open("./App.tsx", { width: 1280, height: 800 });
  await app.press("role:button[Writer]");
  await app.press("role:button[Writer details]");
  await app.clear("label:Bot instructions");
  await app.type("label:Bot instructions", "Persist this instruction");
  await app.waitUntil(() =>
    app
      .requests()
      .some(
        (request) => request.method === "PUT" && JSON.parse(request.body ?? "{}").definition?.instructions === "Persist this instruction",
      ),
  );
  const fresh = await open("./App.tsx", { width: 1280, height: 800 });
  await fresh.press("role:button[Writer]");
  await fresh.press("role:button[Writer details]");
  await fresh.waitFor("text:Persist this instruction");
  expect(fresh.shows("text:Persist this instruction")).toBe(true);
});
