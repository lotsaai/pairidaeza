import { expect, open as openApp, test } from "nsh/test";
import { email, open, start } from "../../../testing/test-app";

const wideWindow = { width: 1280, height: 800 };

test("get the mobile app offers both stores", async () => {
  const app = await open("../../../App.tsx", wideWindow);
  await app.press("role:button[Account]");
  await app.press("text:Get the mobile app");
  await app.press("text:App Store");
  expect(app.openedUrls()).toEqual(["https://apps.apple.com/app/pairidaeza/id0000000000"]);
});

test("native logout clears credentials and unrelated callbacks do not sign in", async () => {
  const app = await open("../../../App.tsx", wideWindow);
  await app.press("role:button[Account]");
  await app.press("text:Log out");
  await app.waitFor("Sign in to Pairidaeza");
  await app.openWithUrl("ai.lotsa.pairidaeza:/auth?code=old&state=old");
  expect(app.shows("role:button[Sign in]")).toBe(true);
  expect(app.storage()["pairidaeza.tokens"]).toBe(undefined);
});

test("account shows the provider identity", async () => {
  const app = await open("../../../App.tsx", wideWindow);
  await app.press("role:button[Account]");
  expect(app.texts()).toContain(email);
});

test("a token the API rejects never opens the workspace", async () => {
  const app = await start("../../../App.tsx", {
    storage: { "pairidaeza.tokens": JSON.stringify({ accessToken: "not-a-token", refreshToken: null, expiresAt: null }) },
  });
  await app.waitFor("Sign in to Pairidaeza");
  expect(app.shows("role:button[Account]")).toBe(false);
});

test("cancelling sign-in rejects a later callback and permits retry", async () => {
  const app = await openApp("../../../App.tsx", { network: "live" });
  await app.waitFor("Sign in to Pairidaeza");
  await app.press("role:button[Sign in]");
  await app.waitFor("Complete sign-in in your browser.", { timeout: 20_000 });
  await app.press("role:button[Cancel]");
  await app.openWithUrl("ai.lotsa.pairidaeza:/auth?code=late&state=late");
  expect(app.shows("role:button[Sign in]")).toBe(true);
  expect(app.storage()["pairidaeza.tokens"]).toBe(undefined);
}, 60_000);
