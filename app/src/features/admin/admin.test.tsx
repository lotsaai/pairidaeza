import { expect, test } from "nsh/test";
import deploymentModel from "../../../testing/recordings/admin-deployment-model.recording.json";
import { hold, open, release } from "../../../testing/test-app";

const entry = "../../../testing/admin-app.tsx";

test("an admin opens /admin, then Server defaults, sets the default model with a key after Saving…, and Default removes it", async () => {
  const app = await open(entry, { width: 1280, height: 800, recording: deploymentModel });
  app.host.send("open-address", "/admin");
  await app.waitFor("role:header[Admin]");
  await app.press("role:button[Server defaults]");
  await app.waitFor("role:header[Server defaults]");
  await app.press("id:deployment-model-settings >> label:Provider");
  await app.press("text:OpenAI");
  await app.type("id:deployment-model-settings >> label:API key", "fake-deployment-key");
  await hold(app, "PUT", "/api/v1/admin/deployment-model");
  await app.press("id:deployment-model-settings >> role:button[Save]");
  await app.waitFor("id:deployment-model-settings >> role:button[Saving…]");
  expect(app.enabled("id:deployment-model-settings >> role:button[Saving…]")).toBe(false);
  expect(app.shows("id:deployment-model-settings >> text:Saved")).toBe(false);
  await release(app, "PUT");
  await app.waitFor("id:deployment-model-settings >> text:Saved");
  const puts = () => app.requests().filter(({ method, url }) => method === "PUT" && url.endsWith("/api/v1/admin/deployment-model"));
  expect(JSON.parse(puts()[0]?.body ?? "null")).toEqual({ provider: "openai", modelId: "chat-latest", apiKey: "fake-deployment-key" });

  await app.waitUntil(() => app.enabled("id:deployment-model-settings >> label:Provider"));
  await app.press("id:deployment-model-settings >> label:Provider");
  await app.press("text:Default");
  await app.press("id:deployment-model-settings >> role:button[Save]");
  await app.waitFor("id:deployment-model-settings >> label:API key", { state: "gone" });
  expect(JSON.parse(puts()[1]?.body ?? "null")).toEqual({ provider: null });
});
