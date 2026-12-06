import { expect, test } from "nsh/test";
import { createBot, open, unique } from "./testing/test-app";

test("the panel sits beside the chat at 1000pt", async () => {
  const app = await open("./App.tsx", { width: 1000, height: 800 });
  await app.press("role:button[Writer]");
  await app.press("role:button[Writer details]");
  await app.waitFor("role:tab[Settings]");
  await app.waitFor("text:Message Writer");
});

test("each chat keeps its own panel", async () => {
  const app = await open("./App.tsx", { width: 1400, height: 900 });
  await app.press("role:button[Writer]");
  await app.press("role:button[Writer details]");
  await app.waitFor("role:tab[Settings]");
  await app.press("role:button[Researcher]");
  await app.waitFor("role:tab[Settings]", { state: "gone" });
  await app.press("role:button[Writer]");
  await app.waitFor("role:tab[Settings]");
});

test("bot details replace New group", async () => {
  const app = await open("./App.tsx", { width: 1400, height: 900 });
  await app.press("role:button[Chief of Staff]");
  await app.press("role:button[Create]");
  await app.press("text:New group chat");
  await app.waitFor("text:Members (0)");
  await app.press("role:button[Chief of Staff details]");
  await app.waitFor("role:tab[Settings]");
  await app.waitFor("text:Members (0)", { state: "gone" });
});

test("deleting the open chat closes its panel", async () => {
  const app = await open("./App.tsx", { width: 1400, height: 900 });
  const name = unique("Doomed");
  await createBot(app, name);
  await app.press(`role:button[${name} details]`);
  await app.waitFor("role:tab[Settings]");
  app.onDialog(() => "Delete");
  await app.rightClick(`role:button[${name}]`);
  await app.press("text:Delete…");
  await app.waitFor("role:tab[Settings]", { state: "gone" });
  await app.waitFor(`text:Message ${name}`, { state: "gone" });
  expect(app.shows(`role:button[${name}]`)).toBe(false);
});
