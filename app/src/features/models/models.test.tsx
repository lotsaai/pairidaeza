import { type App, expect, test } from "nsh/test";
import ollamaCloud from "../../../testing/recordings/models-ollama-cloud.recording.json";
import botPick from "../../../testing/recordings/models-bot-pick.recording.json";
import composerPick from "../../../testing/recordings/models-composer-pick.recording.json";
import organizationRow from "../../../testing/recordings/models-organization-row.recording.json";
import thinkingPill from "../../../testing/recordings/models-thinking-pill.recording.json";
import chooseModel from "../../../testing/recordings/models-choose-model.recording.json";
import routinePick from "../../../testing/recordings/models-routine-pick.recording.json";
import roleRefused from "../../../testing/recordings/models-role-refused.recording.json";
import roleLate from "../../../testing/recordings/models-role-late.recording.json";
import onboarding from "../../../testing/recordings/models-onboarding.recording.json";
import { hold, open, openChat, release, routineZone, showInChats } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

async function openSettings(app: App, section: string) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press(`label:Settings >> role:button[${section}]`);
}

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
  await app.waitFor("role:button[Choose a model]");
  await app.press("role:button[Choose a model]");
  await app.waitFor("id:bot-model");
  expect(app.accessibility("id:bot-settings-advanced >> role:button[Settings]")?.expanded).toBe(true);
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
  expect(app.shows("label:Thinking")).toBe(false);
  await app.press("label:Model");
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
  await app.host.send("open-onboarding", "/onboarding");
  expect(app.shows("role:header[Connect a model]")).toBe(false);
  await showInChats(app, "role:button[Open Unmodelled]");
  await app.press("role:button[Open Unmodelled]");
  await app.host.send("open-onboarding", "/onboarding");
  await app.waitFor("role:header[Connect a model]");
  await app.press("text:ChatGPT subscription");
  await app.press("role:button[Open settings]");
  expect(app.openedUrls()).toEqual(["https://chatgpt.com/#settings/Security"]);
  await app.press("role:button[More providers]");
  await app.press("label:Provider");
  await app.type("label:Search providers", "OpenAI-compatible");
  await app.press("role:listbox >> text:OpenAI-compatible");
  await app.paste("label:OpenAI-compatible server URL", { text: "http://127.0.0.1:9/v1" });
  await app.waitFor("text:Could not reach this model server");
  await app.press("role:button[API key]");
  await app.type("label:API key", "fake-local-key");
  await app.type("label:Model id", "local-model");
  await app.waitUntil(() => app.enabled("role:button[Continue]"));
  await app.press("role:button[Continue]");
  await app.waitFor("role:header[Connect a model]", { state: "gone" });
  expect(app.requests().some(({ method, url }) => method === "PUT" && /\/api\/v1\/spaces\/[^/]+\/models\/main$/u.test(url))).toBe(true);

  await openSettings(app, "Models");
  await app.press("role:button[OpenAI-compatible]");
  app.onDialog(() => "Disconnect");
  await app.press("role:button[Disconnect]");
  await app.waitFor("role:button[OpenAI-compatible]", { state: "gone" });
});

async function signInWithChatGpt(app: App) {
  await app.press("role:button[Sign in with ChatGPT]");
  await app.waitFor("text:WXYZ-2345");
  await app.waitFor("text:Enter this code at auth.openai.com/codex/device");
  expect(app.shows("role:button[Copy code and open]")).toBe(true);
  expect(app.shows("text:/^Couldn't save/")).toBe(false);
}

test("a ChatGPT subscription sign-in started from Settings shows its code", async () => {
  const app = await open("../../../testing/subscription-sign-in-app.tsx", { ...wide, recording: onboarding });
  await openSettings(app, "Models");
  await app.press("role:button[Add provider]");
  await app.type("text:Search", "ChatGPT");
  await app.press("label:Add provider >> text:/^ChatGPT/");
  await signInWithChatGpt(app);
});

test("a ChatGPT subscription sign-in started from onboarding shows its code, as from Settings", async () => {
  const app = await open("../../../testing/subscription-sign-in-app.tsx", { ...wide, recording: onboarding });
  await app.host.send("open-onboarding", "/onboarding/model");
  await app.waitFor("role:header[Connect a model]");
  await app.press("text:ChatGPT subscription");
  await signInWithChatGpt(app);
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
  await app.press("role:button[High]");
  await app.waitFor("label:Model options", { state: "gone" });
  expect(savedModel(app)).toEqual({ model: "minimax-m3", thinking: "high", saves: 2 });
  await openChat(app, "Launch team");
  expect(app.shows("id:composer-model")).toBe(false);
  await openSettings(app, "General");
  await app.press("label:Model picker in chat");
  await app.press("role:button[Close user settings]");
});

async function connectOllama(app: App) {
  await openSettings(app, "Models");
  await app.press("role:button[Add provider]");
  await app.type("text:Search", "Ollama");
  await app.press("text:Ollama Cloud");
  await app.type("label:Model id", "model-a");
  await app.type("id:model-connection >> label:API key", "fake-ollama-key");
}

async function disconnectOllama(app: App) {
  await app.press("role:button[Ollama Cloud]");
  await app.waitFor("role:button[Disconnect]");
  app.onDialog(() => "Disconnect");
  await app.press("role:button[Disconnect]");
  await app.waitFor("role:button[Ollama Cloud]", { state: "gone" });
}

test("a connected Ollama Cloud key shows as connected and Disconnect removes it", async () => {
  const app = await open("../../../testing/gated-app.tsx", { ...wide, recording: ollamaCloud });
  await connectOllama(app);
  await hold(app, "PUT");
  await app.press("id:model-connection >> role:button[Save]");
  await app.waitFor("id:model-connection >> role:button[Saving…]");
  expect(app.enabled("id:model-connection >> role:button[Saving…]")).toBe(false);
  expect(app.shows("text:Saved")).toBe(false);
  await release(app, "PUT");
  await app.waitFor("text:Saved");
  await app.waitFor("text:Saved", { state: "gone" });
  expect(app.requests().some(({ method, url }) => method === "PUT" && url.includes("/api/v1/me/credentials/"))).toBe(true);

  await disconnectOllama(app);
  expect(app.requests().some(({ method, url }) => method === "DELETE" && url.includes("/api/v1/me/credentials/"))).toBe(true);
});

test("a fallback on a connection removed elsewhere shows at once, then goes back and says why", async () => {
  const other = await open("../../../App.tsx", { ...wide, recording: roleRefused });
  await connectOllama(other);
  await other.press("id:model-connection >> role:button[Save]");
  await other.waitFor("text:Saved");
  await other.waitFor("text:Saved", { state: "gone" });

  const stale = await open("../../../testing/gated-app.tsx", { ...wide, recording: roleRefused });
  await openSettings(stale, "Models");
  await stale.waitFor("role:button[Ollama Cloud]");
  await disconnectOllama(other);

  const fallback = "id:model-role-main >> text:model-a";
  await hold(stale, "PUT");
  await stale.press("id:model-role-main >> role:button[Add fallback]");
  await stale.type("label:Search models", "model-a");
  await stale.press("label:Model options >> text:model-a");
  await stale.waitFor(fallback);
  await release(stale, "PUT");
  await stale.waitFor("text:Connect that model provider first");
  expect(stale.shows(fallback)).toBe(false);
});

test("a fallback refused after a newer approval choice goes back alone, and the approval choice stays", async () => {
  const other = await open("../../../App.tsx", { ...wide, recording: roleLate });
  await connectOllama(other);
  await other.press("id:model-connection >> role:button[Save]");
  await other.waitFor("text:Saved");
  await other.waitFor("text:Saved", { state: "gone" });

  const stale = await open("../../../testing/gated-app.tsx", { ...wide, recording: roleLate });
  await openSettings(stale, "Models");
  await stale.waitFor("role:button[Ollama Cloud]");
  await disconnectOllama(other);

  const fallback = "id:model-role-main >> text:model-a";
  const model = "deepseek-v4.1-flash";
  const approval = `id:model-role-approval >> role:button[Change ${model}]`;
  await hold(stale, "PUT");
  await hold(stale, "PUT");
  await stale.press("id:model-role-main >> role:button[Add fallback]");
  await stale.type("label:Search models", "model-a");
  await stale.press("label:Model options >> text:model-a");
  await stale.waitFor(fallback);
  await stale.press("id:model-role-approval >> role:button[/^Change /]");
  await stale.type("label:Search models", model);
  await stale.waitFor(`label:Model options >> text:${model}`, { timeout: 30_000 });
  await stale.press(`label:Model options >> text:${model}`);
  await stale.waitFor(approval);
  await release(stale, "PUT", true);
  await release(stale, "PUT");
  await stale.waitFor("text:Connect that model provider first");
  expect(stale.shows(fallback)).toBe(false);
  expect(stale.shows(approval)).toBe(true);

  await stale.press(`id:model-role-approval >> role:button[${model} options]`);
  await stale.press("text:Remove");
  await stale.waitFor(approval, { state: "gone" });
});

test("a model that thinks shows its effort as a pill, and the pill picks another", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: thinkingPill });
  await openSettings(app, "Models");
  await app.press("id:model-role-main >> role:button[Add fallback]");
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
  await app.type("label:Search models", "Team Sonnet");
  await app.press("label:Model options >> text:Team Sonnet");
  await app.waitFor("id:model-role-organization >> text:Organization");
  await app.waitFor("id:model-role-main >> role:button[Change deepseek-v4.1-flash]", { state: "gone" });

  await app.press("role:button[Team Sonnet options]");
  await app.press("text:Remove");
  await app.waitFor("id:model-role-main >> role:button[Change deepseek-v4.1-flash]");
  await app.waitFor("id:model-role-organization", { state: "gone" });
});
