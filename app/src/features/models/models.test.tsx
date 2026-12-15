import { type App, expect, test } from "nsh/test";
import ollamaCloud from "../../../testing/recordings/models-ollama-cloud.recording.json";
import botPick from "../../../testing/recordings/models-bot-pick.recording.json";
import composerPick from "../../../testing/recordings/models-composer-pick.recording.json";
import organizationRow from "../../../testing/recordings/models-organization-row.recording.json";
import thinkingPill from "../../../testing/recordings/models-thinking-pill.recording.json";
import chooseModel from "../../../testing/recordings/models-choose-model.recording.json";
import routinePick from "../../../testing/recordings/models-routine-pick.recording.json";
import onboarding from "../../../testing/recordings/models-onboarding.recording.json";
import { open, openChat, routineZone, showInChats } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

async function openSettings(app: App, section: string) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press(`label:Settings >> role:button[${section}]`);
}

/** What the app last saved of a bot's model and thinking level, and how many saves it sent. */
function savedModel(app: App) {
  const saves = app.requests().filter(({ method, url }) => method === "PUT" && /\/api\/v1\/bots\/[^/]+$/u.test(url));
  const body = JSON.parse(saves.at(-1)?.body ?? "null") as {
    definition?: { model?: { id?: string }; thinkingLevel?: string | null };
  } | null;
  return { model: body?.definition?.model?.id, thinking: body?.definition?.thinkingLevel ?? null, saves: saves.length };
}

test("a bot's model is picked in its panel, and only a model with thinking levels shows Thinking", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: botPick });
  await openChat(app, "Model picker");
  await app.press("role:button[Model picker details]");
  // The bot's settings start folded, the model row among them.
  const settings = "id:bot-settings-advanced >> role:button[Settings]";
  expect(app.accessibility(settings)?.expanded).toBe(false);
  expect(app.shows("id:bot-model")).toBe(false);
  await app.press(settings);
  expect(app.accessibility(settings)?.expanded).toBe(true);
  for (const model of ["kimi-k2.6", "minimax-m3"]) {
    await app.press("id:bot-model");
    await app.type("label:Search models", model);
    await app.waitFor(`label:Model options >> text:${model}`);
    await app.press(`label:Model options >> text:${model}`);
    await app.waitFor("label:Model options", { state: "gone" });
    // A new model starts on its own default level.
    expect(savedModel(app)).toMatchObject({ model, thinking: null });
    if (model === "kimi-k2.6") expect(app.shows("label:Thinking")).toBe(false);
  }
  await app.press("label:Thinking");
  await app.press("text:High");
  expect(savedModel(app)).toEqual({ model: "minimax-m3", thinking: "high", saves: 3 });
});

test("Choose a model on a failed run opens the bot's folded settings with the model row focused", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: chooseModel });
  await openChat(app, "Model chooser");
  await app.press("role:button[Choose a model]");
  await app.waitFor("id:bot-model");
  expect(app.accessibility("id:bot-settings-advanced >> role:button[Settings]")?.expanded).toBe(true);
  // The focus is on the model row, so Enter opens its list.
  await app.keyboard.press("enter");
  await app.waitFor("label:Model options");
  await app.keyboard.press("escape");
  await app.waitFor("label:Model options", { state: "gone" });
});

test("a routine's model and thinking level are picked under Advanced, saved, and shown when it opens again", async () => {
  const app = await open("../../../App.tsx", { width: 1400, height: 900, ...routineZone, recording: routinePick });
  await openChat(app, "Routine model");
  await app.press("role:button[Routine model details]");
  await app.press("role:tab[Routines]");
  await app.press("role:button[New routine]");
  await app.type("label:Routine name", "Model digest");
  await app.type("label:Routine instruction", "List what changed today.");
  await app.press("role:button[Advanced]");
  // A routine follows its bot's model until one is picked; only a model with levels offers Thinking.
  expect(app.shows("label:Thinking")).toBe(false);
  await app.press("label:Model");
  // The list draws the rows near the ones in view: scroll it, as a person does, until the model shows. Its rows name the provider too.
  for (let step = 0; step < 40 && !app.shows("text:minimax-m3 (Ollama)"); step += 1) await app.scroll("role:listbox", 300);
  await app.press("text:minimax-m3 (Ollama)");
  await app.press("label:Thinking");
  await app.press("text:High");
  await app.keyboard.press("escape");
  await app.press("role:button[Create routine]");
  await app.waitFor("role:button[Run now]");
  const created = app.requests().find(({ method, url }) => method === "POST" && url.endsWith("/routines"));
  expect(JSON.parse(created?.body ?? "null")).toMatchObject({ modelId: "minimax-m3", thinkingLevel: "high" });
  await app.press("role:button[Routines]");
  await app.press("text:Model digest");
  await app.press("role:button[Advanced]");
  await app.waitFor("label:Model >> text:minimax-m3 (Ollama)");
  await app.waitFor("label:Thinking >> text:High");
  await app.keyboard.press("escape");
  app.onDialog(() => "Delete");
  await app.press("role:button[Delete routine]");
  await app.waitFor("text:No routines yet. A routine runs an instruction on a schedule.");
});

test("the onboarding step shows only while a model is needed, and leads on to the app once one is connected", async () => {
  const app = await open("../../../testing/onboarding-app.tsx", { ...wide, recording: onboarding });
  // The account's main model runs here, so /onboarding leads straight on.
  await app.host.send("open-onboarding", "/onboarding");
  expect(app.shows("role:header[Connect a model]")).toBe(false);
  // A space with its own models and none chosen: nothing runs a bot there.
  await showInChats(app, "role:button[Open Unmodelled]");
  await app.press("role:button[Open Unmodelled]");
  await app.host.send("open-onboarding", "/onboarding");
  await app.waitFor("role:header[Connect a model]");
  // The sign-in's steps open the provider's pages from the onboarding step too.
  await app.press("text:ChatGPT subscription");
  await app.press("role:button[Open settings]");
  expect(app.openedUrls()).toEqual(["https://chatgpt.com/#settings/Security"]);
  // An OpenAI-compatible server nobody answers at, so no outside provider is contacted; its model is typed.
  await app.press("role:button[More providers]");
  await app.press("label:Provider");
  await app.type("label:Search providers", "OpenAI-compatible");
  await app.press("role:listbox >> text:OpenAI-compatible");
  await app.paste("label:OpenAI-compatible server URL", { text: "http://127.0.0.1:9/v1" });
  await app.waitFor("text:Could not reach this model server");
  // Our server stores no new connection without a key; one typed here goes nowhere.
  // A local server's key is optional, so it stays folded until opened.
  await app.press("role:button[API key]");
  await app.type("label:API key", "fake-local-key");
  await app.type("label:Model id", "local-model");
  // Continue waits until the app has read whether the space has its own models.
  await app.waitUntil(() => app.enabled("role:button[Continue]"));
  await app.press("role:button[Continue]");
  await app.waitFor("role:header[Connect a model]", { state: "gone" });
  // The connection became the space's main model.
  expect(app.requests().some(({ method, url }) => method === "PUT" && /\/api\/v1\/spaces\/[^/]+\/models\/main$/u.test(url))).toBe(true);

  // The files after this one run without the connection.
  await openSettings(app, "Models");
  await app.press("role:button[OpenAI-compatible]");
  app.onDialog(() => "Disconnect");
  await app.press("role:button[Disconnect]");
  await app.waitFor("role:button[OpenAI-compatible]", { state: "gone" });
});

test("the model beside Send shows with its preference on in a one-bot chat, and a pick there saves the bot", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: composerPick });
  await openChat(app, "Composer pick");
  expect(app.shows("id:composer-model")).toBe(false);
  await openSettings(app, "General");
  await app.press("label:Model picker in chat");
  await app.press("role:button[Close user settings]");
  await app.press("id:composer-model");
  await app.type("label:Search models", "minimax-m3");
  await app.waitFor("label:Model options >> text:minimax-m3");
  await app.press("label:Model options >> text:minimax-m3");
  // A model with thinking levels keeps the panel open beside the list, so its level is picked next.
  await app.press("role:button[High]");
  await app.waitFor("label:Model options", { state: "gone" });
  expect(savedModel(app)).toEqual({ model: "minimax-m3", thinking: "high", saves: 2 });
  // A group's members each keep their own model, so its chat shows none.
  await openChat(app, "Launch team");
  expect(app.shows("id:composer-model")).toBe(false);
  await openSettings(app, "General");
  await app.press("label:Model picker in chat");
  await app.press("role:button[Close user settings]");
});

test("a connected Ollama Cloud key shows as connected and Disconnect removes it", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: ollamaCloud });
  await openSettings(app, "Models");
  await app.press("role:button[Add provider]");
  await app.type("text:Search", "Ollama");
  await app.press("text:Ollama Cloud");
  await app.type("label:Model id", "model-a");
  await app.type("id:model-connection >> label:API key", "fake-ollama-key");
  await app.press("id:model-connection >> role:button[Save]");
  // The save confirms with a toast once the account is read again, and the toast goes away by itself.
  await app.waitFor("text:Saved");
  await app.waitFor("text:Saved", { state: "gone" });
  await app.press("role:button[Ollama Cloud]");
  await app.waitFor("role:button[Disconnect]");
  expect(app.requests().some(({ method, url }) => method === "PUT" && url.includes("/api/v1/me/credentials/"))).toBe(true);

  app.onDialog(() => "Disconnect");
  await app.press("role:button[Disconnect]");
  await app.waitFor("role:button[Ollama Cloud]", { state: "gone" });
  expect(app.requests().some(({ method, url }) => method === "DELETE" && url.includes("/api/v1/me/credentials/"))).toBe(true);
});

test("a model that thinks shows its effort as a pill, and the pill picks another", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: thinkingPill });
  await openSettings(app, "Models");
  // The seeded connection's provider lists its models live; main already runs on the test model, deepseek-v4.1-flash, so
  // its fallback is minimax-m3, which thinks at off through max.
  await app.press("id:model-role-main >> role:button[Add fallback]");
  // The provider lists many models live; the picker draws the rows in view, so search finds the one this test picks.
  await app.type("label:Search models", "minimax-m3");
  await app.waitFor("label:Model options >> text:minimax-m3", { timeout: 30_000 });
  await app.press("label:Model options >> text:minimax-m3");
  await app.press("role:button[Thinking: Medium (minimax-m3)]");
  await app.press("text:High");
  await app.waitFor("role:button[Thinking: High (minimax-m3)]");
  await app.press("id:model-role-approval >> role:button[/^Change /]");
  await app.type("label:Search models", "deepseek-v4.1-flash");
  await app.waitFor("label:Model options >> text:deepseek-v4.1-flash", { timeout: 30_000 });
  await app.press("label:Model options >> text:deepseek-v4.1-flash");
  await app.waitFor("id:model-role-approval >> role:button[Add fallback]");
  const saved = app.requests().filter(({ method, url }) => method === "PUT" && url.includes("/api/v1/me/models/main?spaceId="));
  expect(JSON.parse(saved.at(-1)?.body ?? "null")?.backups?.[0]?.thinkingLevel).toBe("high");

  // The files after this one run on the seeded models and connections.
  for (const [role, model] of [
    ["main", "minimax-m3"],
    ["approval", "deepseek-v4.1-flash"],
  ]) {
    await app.press(`id:model-role-${role} >> role:button[${model} options]`);
    await app.press("text:Remove");
    await app.waitFor(`id:model-role-${role} >> role:button[Change ${model}]`, { state: "gone" });
  }
});

test("an organization model chosen as the main model shows as its first row, and Remove goes back to the saved one", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: organizationRow });
  await openSettings(app, "Organization");
  await app.press("id:organization-settings >> role:button[Models]");
  await app.press("role:button[Add model]");
  await app.press("label:Provider");
  await app.press("text:Anthropic");
  await app.type("label:Model ID", "claude-sonnet-5-5");
  await app.type("label:Name", "Team Sonnet");
  await app.type("label:API key", "fake-organization-key");
  await app.press("id:organization-models >> role:button[Add model]");
  await app.waitFor("text:Team Sonnet");

  await app.press("label:Settings >> role:button[Models]");
  await app.press("id:model-role-main >> role:button[Change deepseek-v4.1-flash]");
  // The picker draws the rows in view, from the current model's; search finds the organization's.
  await app.type("label:Search models", "Team Sonnet");
  await app.press("label:Model options >> text:Team Sonnet");
  await app.waitFor("id:model-role-organization >> text:Organization");
  await app.waitFor("id:model-role-main >> role:button[Change deepseek-v4.1-flash]", { state: "gone" });

  await app.press("role:button[Team Sonnet options]");
  await app.press("text:Remove");
  await app.waitFor("id:model-role-main >> role:button[Change deepseek-v4.1-flash]");
  await app.waitFor("id:model-role-organization", { state: "gone" });
});
