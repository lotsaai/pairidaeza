import { type App, expect, open, test } from "nsh/test";

function required(name: string) {
  const value = process.env[name];
  if (!value) throw new Error(`${name} is missing: run the tests through their mise task`);
  return value;
}

const user = required("TEST_USER");
const password = required("TEST_PASSWORD");
const email = required("TEST_USER_EMAIL");
const chrome = required("PAIRIDAEZA_TEST_CHROME");

function expectSignedOut(app: App) {
  expect(app.shows("Sign in to Pairidaeza")).toBe(true);
  expect(app.shows("role:button[Sign in]")).toBe(true);
  expect(app.shows("role:button[Account]")).toBe(false);
  expect(app.shows("role:button[Writer]")).toBe(false);
  expect(app.shows("Complete sign-in in your browser.")).toBe(false);
  expect(app.storage()["pairidaeza.tokens"]).toBe(undefined);
}

async function signIn(app: App) {
  const opened = app.openedUrls().length;
  await app.press("role:button[Sign in]");
  await app.waitFor("Complete sign-in in your browser.", { timeout: 20_000 });
  expect(app.shows("role:button[Cancel]")).toBe(true);
  expect(app.shows("role:button[Account]")).toBe(false);
  await app.waitUntil(() => app.openedUrls().length === opened + 1, { timeout: 20_000 });
  const authorizeUrl = app.openedUrls()[opened];
  await app.host.send("sign-in-at-provider", { authorizeUrl, user, password, chrome });
  await app.waitUntil(() => Boolean(app.storage()["test.callback"] ?? app.storage()["test.callback-failed"]), { timeout: 60_000 });
  expect(app.storage()["test.callback-failed"]).toBe(undefined);
  await app.openWithUrl(app.storage()["test.callback"]);
  await app.waitFor("role:button[Account]", { timeout: 20_000 });
  await app.waitFor("role:button[Writer]");
  expect(app.shows("Sign in to Pairidaeza")).toBe(false);
  expect(app.shows("Complete sign-in in your browser.")).toBe(false);
  expect(app.shows("Authentication failed. Try again.")).toBe(false);
  expect(app.storage()["pairidaeza.tokens"]).not.toBe(undefined);
  await app.press("role:button[Account]");
  expect(app.texts()).toContain(email);
}

async function signOut(app: App) {
  await app.press("text:Log out");
  await app.waitFor("Sign in to Pairidaeza");
  expectSignedOut(app);
}

test("signing in, out, in, out and in again through the identity provider shows the workspace only while signed in", async () => {
  const app = await open("../../../testing/live-sign-in-app.tsx", { width: 1280, height: 800, network: "live", storage: {} });
  await app.waitFor("Sign in to Pairidaeza");
  expectSignedOut(app);
  await signIn(app);
  await signOut(app);
  await signIn(app);
  await signOut(app);
  await signIn(app);
}, 600_000);
