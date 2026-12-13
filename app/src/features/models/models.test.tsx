import { type App, expect, test } from "nsh/test";
import ollamaCloud from "../../../testing/recordings/models-ollama-cloud.recording.json";
import organizationRow from "../../../testing/recordings/models-organization-row.recording.json";
import thinkingPill from "../../../testing/recordings/models-thinking-pill.recording.json";
import { open } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

async function openSettings(app: App, section: string) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press(`label:Settings >> role:button[${section}]`);
}

test("a connected Ollama Cloud key shows as connected and Disconnect removes it", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: ollamaCloud });
  await openSettings(app, "Models");
  await app.press("role:button[Add provider]");
  await app.type("text:Search", "Ollama");
  await app.press("text:Ollama Cloud");
  await app.type("label:Model id", "model-a");
  await app.type("id:model-connection >> label:API key", "fake-ollama-key");
  await app.press("id:model-connection >> role:button[Save]");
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
  const saved = app.requests().filter(({ method, url }) => method === "PUT" && url.endsWith("/api/v1/me/models/main"));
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
  await app.press("role:button[Change deepseek-v4.1-flash]");
  // The picker draws the rows in view, from the current model's; search finds the organization's.
  await app.type("label:Search models", "Team Sonnet");
  await app.press("label:Model options >> text:Team Sonnet");
  await app.waitFor("id:model-role-organization >> text:Organization");
  await app.waitFor("role:button[Change deepseek-v4.1-flash]", { state: "gone" });

  await app.press("role:button[Team Sonnet options]");
  await app.press("text:Remove");
  await app.waitFor("role:button[Change deepseek-v4.1-flash]");
  await app.waitFor("id:model-role-organization", { state: "gone" });
});
