import { expect, test } from "nsh/test";
import { open } from "../../../testing/test-app";

const csv = [
  "name,url,username,password",
  "Import journey,https://import-journey.example.com/login,ada,first-secret",
  "Plain,http://plain-journey.example.com,ada,second-secret",
  "Again,import-journey.example.com,ada,third-secret",
].join("\n");

test("a CSV export is reviewed on the device, its HTTPS logins imported, and the rest named", async () => {
  const app = await open("../../../App.tsx", { width: 1280, height: 800 });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Vault]");
  await app.waitFor("text:Items");
  app.onPick((pick) => {
    expect(pick.kind).toBe("files");
    return [{ name: "passwords.csv", type: "text/csv", data: new TextEncoder().encode(csv) }];
  });
  await app.press("id:vault-new");
  await app.press("id:vault-import");
  await app.waitFor("id:vault-import-page >> text:To add");
  await app.waitFor("id:vault-import-problems >> text:Row 3 · Plain · Not on an HTTPS site");
  await app.waitFor("id:vault-import-problems >> text:Row 4 · Again · Repeated in the file");
  await app.press("role:button[Import]");
  await app.waitFor("text:Delete the exported file now. It holds your passwords unencrypted.");
  const imports = app.requests().filter(({ method, url }) => method === "POST" && url.endsWith("/api/v1/me/vault/import"));
  expect(imports.map(({ body }) => JSON.parse(body ?? "null"))).toEqual([
    { rows: [{ title: "Import journey", origin: "https://import-journey.example.com", username: "ada", password: "first-secret" }] }, // betterleaks:allow
  ]);
  await app.press("role:button[Done]");
  await app.waitFor("role:button[Import journey]");

  // Removes it, so the test user's vault keeps nothing of this test.
  await app.press("role:button[Import journey]");
  await app.press("role:button[Remove]");
  await app.press("role:button[Remove]");
  await app.waitFor("role:button[Import journey]", { state: "gone" });
});
