import { expect, test } from "nsh/test";
import ollamaCloud from "../../../testing/recordings/models-ollama-cloud.recording.json";
import { open } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };

test("a connected Ollama Cloud key shows as connected and Disconnect removes it", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: ollamaCloud });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("role:button[Models]");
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
