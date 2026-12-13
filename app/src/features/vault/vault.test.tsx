import { type App, expect, test } from "nsh/test";
import loginRecording from "../../../testing/recordings/vault-login.recording.json";
import variableRecording from "../../../testing/recordings/vault-variable.recording.json";
import { open } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };
const items = "/api/v1/me/vault/items";

async function openVault(app: App) {
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Vault]");
  await app.waitFor("text:Items");
}

const sent = (app: App, method: string, path: string) =>
  app
    .requests()
    .filter((request) => request.method === method && request.url.endsWith(path))
    .map(({ body }) => JSON.parse(body ?? "null"));

test("a login is saved under its site, shown on request, and removed", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: loginRecording });
  await openVault(app);
  await app.press("id:vault-new");
  await app.press("id:vault-new-login");
  await app.type("id:vault-editor-site", "https://login-journey.example.com/sign-in");
  await app.type("label:Username", "ada");
  await app.type("label:Password", "correct horse");
  await app.press("role:button[Save]");
  await app.waitFor("role:button[login-journey.example.com]");
  expect(sent(app, "PUT", items)).toEqual([
    {
      destination: { origin: "https://login-journey.example.com/sign-in", auth: { type: "login" } },
      value: {
        fields: [
          { label: "Username", value: "ada", hidden: false },
          { label: "Password", value: "correct horse", hidden: true },
        ],
      },
    },
  ]);

  await app.press("role:button[login-journey.example.com]");
  await app.waitFor("id:vault-item-detail >> text:ada");
  expect(app.shows("text:correct horse")).toBe(false);
  await app.press("id:vault-item-show");
  await app.waitFor("id:vault-item-field >> text:correct horse");

  // Removes it, so the test user's vault keeps nothing of this test.
  await app.press("role:button[Remove]");
  await app.waitFor("text:Remove login-journey.example.com? Bots will no longer be able to use it.");
  await app.press("role:button[Remove]");
  await app.waitFor("text:Items");
  await app.waitFor("role:button[login-journey.example.com]", { state: "gone" });
  expect(app.requests().some(({ method, url }) => method === "DELETE" && url.endsWith(`${items}/login-journey-example-com`))).toBe(true);
});

test("a command variable is named as exported, keeps its value when its note changes, and is removed", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: variableRecording });
  await openVault(app);
  await app.press("id:vault-new");
  await app.press("id:vault-new-variable");
  await app.type("id:vault-editor-variable", "journey-token");
  await app.waitFor("text:Available to shell commands as $JOURNEY_TOKEN");
  expect(app.shows("id:vault-editor-variable-hint")).toBe(true);
  await app.type("id:vault-editor-value", "t0ken-value");
  await app.press("role:button[Save]");
  await app.waitFor("role:button[journey-token]");
  await app.waitFor("text:$JOURNEY_TOKEN");

  await app.press("role:button[journey-token]");
  await app.press("role:button[Edit]");
  await app.press("role:button[Add a note]");
  await app.type("label:When to use", "For deploys");
  await app.press("role:button[Save]");
  await app.waitFor("id:vault-item-detail >> text:For deploys");
  // The value field was left empty, so the save sends none and the saved value stays.
  expect(sent(app, "PUT", items)[1]).toEqual({
    destination: { name: "journey-token", origin: "", auth: { type: "command" } },
    note: "For deploys",
  });
  await app.press("id:vault-item-show");
  await app.waitFor("id:vault-item-value >> text:t0ken-value");

  await app.press("role:button[Remove]");
  await app.press("role:button[Remove]");
  await app.waitFor("role:button[journey-token]", { state: "gone" });
});
