import { expect, test } from "nsh/test";
import deploymentModel from "../../../testing/recordings/admin-deployment-model.recording.json";
import { open } from "../../../testing/test-app";

const entry = "../../../testing/admin-app.tsx";

test("an admin opens /admin, then Server defaults, sets the default model with a key, and Default removes it", async () => {
  const app = await open(entry, { width: 1280, height: 800, recording: deploymentModel });
  app.host.send("open-address", "/admin");
  await app.waitFor("role:header[Admin]");
  await app.press("role:button[Server defaults]");
  await app.waitFor("role:header[Server defaults]");
  await app.press("id:deployment-model-settings >> label:Provider");
  await app.press("text:OpenAI");
  await app.type("id:deployment-model-settings >> label:API key", "fake-deployment-key");
  await app.press("id:deployment-model-settings >> role:button[Save]");
  // The key never comes back: the field only says one is saved.
  await app.waitFor("id:deployment-model-settings >> text:Saved");
  const puts = () => app.requests().filter(({ method, url }) => method === "PUT" && url.endsWith("/api/v1/admin/deployment-model"));
  expect(JSON.parse(puts()[0]?.body ?? "null")).toEqual({ provider: "openai", modelId: "chat-latest", apiKey: "fake-deployment-key" });

  // Default goes back to none and removes the key, so later tests run on their own models. The save holds the form until the reads it
  // makes out of date are back; the placeholder above says "Saved" before then.
  await app.waitUntil(() => app.enabled("id:deployment-model-settings >> label:Provider"));
  await app.press("id:deployment-model-settings >> label:Provider");
  await app.press("text:Default");
  await app.press("id:deployment-model-settings >> role:button[Save]");
  await app.waitFor("id:deployment-model-settings >> label:API key", { state: "gone" });
  expect(JSON.parse(puts()[1]?.body ?? "null")).toEqual({ provider: null });
});
