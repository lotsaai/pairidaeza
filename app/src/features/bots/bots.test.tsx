import { expect, test } from "nsh/test";
import { fixtureApps, fixtureData } from "../../../testing/test-app";
import type { Bot } from "./definition";

test("created bot survives a new session", async () => {
  const open = await fixtureApps();
  const app = await open("../../../App.tsx", { width: 1280, height: 800 });
  await app.press("role:button[Create]");
  await app.press("text:New bot");
  await app.type("label:Bot name", "Durable bot");
  await app.press("role:button[Create bot]");
  await app.waitFor("role:button[Durable bot]");
  const fresh = await open("../../../App.tsx", { width: 1280, height: 800 });
  await fresh.waitFor("role:button[Durable bot]");
  expect(fresh.texts()).toContain("Durable bot");
});

test("failed creation keeps the draft for retry", async () => {
  const open = await fixtureApps();
  const app = await open("../../../App.tsx", { width: 1280, height: 800, network: { "POST */api/v1/bots": { status: 500 } } });
  await app.press("role:button[Create]");
  await app.press("text:New bot");
  await app.type("label:Bot name", "Retry bot");
  await app.press("role:button[Create bot]");
  await app.waitFor("Couldn't save. Try again.");
  expect(app.shows("role:button[Cancel]")).toBe(true);
  expect(await app.value("label:Bot name")).toBe("Retry bot");
});

test("a conflicting edit remains visible and reports the conflict", async () => {
  const open = await fixtureApps();
  const app = await open("../../../App.tsx", { width: 1280, height: 800, network: { "PUT */api/v1/bots/*": { status: 409 } } });
  await app.press("role:button[Writer]");
  await app.press("role:button[Writer details]");
  await app.type("label:Bot instructions", " Local draft");
  await app.waitFor("Bot changed elsewhere. Reload to resolve the conflict; your edits remain here.");
  expect(await app.value("label:Bot instructions")).toContain("Local draft");
});

test("instruction edits persist on reload", async () => {
  const open = await fixtureApps();
  const app = await open("../../../App.tsx", { width: 1280, height: 800 });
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
  const fresh = await open("../../../App.tsx", { width: 1280, height: 800 });
  await fresh.press("role:button[Writer]");
  await fresh.press("role:button[Writer details]");
  await fresh.waitFor("text:Persist this instruction");
  expect(fresh.shows("text:Persist this instruction")).toBe(true);
});

test("failed bot save retries without discarding unexposed settings", async () => {
  const fixture = await fixtureData();
  const bot = fixture.documents.workspace.state.bots.find((item) => item.name === "Writer");
  if (!bot) throw new Error("fixture has no Writer bot");
  bot.teamChatRules = "Keep this policy";
  bot.disabledBuiltinTools = ["browser"];
  let offline = true;
  let saved = bot;
  const open = await fixtureApps();
  const app = await open("../../../App.tsx", {
    width: 1280,
    height: 800,
    network: {
      "GET */api/v1/data/bootstrap": { body: fixture },
      "PUT */api/v1/bots/*": (request) => {
        if (offline) return { status: 500 };
        const input = JSON.parse(request.body ?? "{}") as { revision: number; definition: Bot };
        saved = { ...saved, ...input.definition, revision: input.revision + 1 };
        return { body: saved };
      },
    },
  });
  await app.press("role:button[Writer]");
  await app.press("role:button[Writer details]");
  await app.clear("label:Bot instructions");
  await app.type("label:Bot instructions", "Retry this draft");
  await app.waitFor("Couldn't save. Try again.");
  offline = false;
  await app.press("role:button[Try again]");
  await app.waitUntil(() => saved.instructions === "Retry this draft");
  expect(saved.teamChatRules).toBe("Keep this policy");
  expect(saved.disabledBuiltinTools).toEqual(["browser"]);
});

test("the default bot offers no Delete", async () => {
  const open = await fixtureApps();
  const app = await open("../../../App.tsx", { width: 1280, height: 800 });
  await app.rightClick("role:button[Chief of Staff]");
  await app.waitFor("role:menuitem[Archive]");
  expect(app.shows("role:menuitem[Delete…]")).toBe(false);
});
