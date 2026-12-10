import { type App, expect, test } from "nsh/test";
import answer from "../../testing/recordings/async-answer.recording.json";
import createBot from "../../testing/recordings/async-create-bot.recording.json";
import deleteBot from "../../testing/recordings/async-delete-bot.recording.json";
import logoutPin from "../../testing/recordings/async-logout-pin.recording.json";
import pin from "../../testing/recordings/async-pin.recording.json";
import rename from "../../testing/recordings/async-rename.recording.json";
import sending from "../../testing/recordings/async-sending.recording.json";
import type { Recording } from "../../testing/replay";
import { hold, open, openChat, release, showChat, showChatsTop } from "../../testing/test-app";

// Every test acts on a bot of its own: one the seed gives it, or the one it creates.

const wide = { width: 1280, height: 800 };
/** How many workspace document saves the app sent. */
const saves = (app: App) =>
  app.requests().filter(({ method, url }) => method === "PATCH" && url.endsWith("/data/documents/workspace")).length;

const opened = (recording: Recording) => open("../../testing/gated-app.tsx", { ...wide, recording });

/** Whether `title`'s row is listed between the headers `from` and `to`, whichever way the list's texts run. */
function listedBetween(app: App, title: string, from: string, to: string) {
  const texts = app.texts();
  const [a, b] = [texts.indexOf(from), texts.indexOf(to)].sort((x, y) => x - y);
  const at = texts.indexOf(title);
  return at > a && at < b;
}

const pinned = (app: App, title: string) => listedBetween(app, title, "Pinned", "Operations");

test("typing a bot name writes only the bot, and its chat shows the new name", async () => {
  const app = await opened(rename);
  const name = "Renamed";
  await openChat(app, name);
  await app.press(`role:button[${name} details]`);
  await app.waitFor("role:tab[Settings]");
  const before = saves(app);
  await hold(app);
  // The panel's first input is the bot's name.
  await app.type("role:region[Side panel]", " Pro");
  // The bot's PUT is held: its chat already shows the new name.
  await app.waitFor(`role:button[${name} Pro]`);
  await release(app, "PUT");
  expect(saves(app)).toBe(before);
  // The letters typed while the first PUT was held ride a second one: the account menu says Saving… until it is answered.
  await app.press("role:button[Account]");
  await app.waitFor("text:Saving…", { state: "gone" });
  const fresh = await opened(rename);
  await showChat(fresh, `${name} Pro`);
});

test("pinning a chat moves its row at once and saves only the chat's own state", async () => {
  const app = await opened(pin);
  const mine = "Pin here";
  await showChat(app, mine);
  const before = saves(app);
  await hold(app);
  expect(pinned(app, mine)).toBe(false);
  await app.rightClick(`role:button[${mine}]`);
  await app.press("role:menuitem[Pin]");
  await showChatsTop(app);
  await app.waitUntil(() => pinned(app, mine));
  await release(app, "PUT");
  expect(saves(app)).toBe(before);
  const fresh = await opened(pin);
  await fresh.waitFor(`role:button[${mine}]`);
  expect(pinned(fresh, mine)).toBe(true);
});

test("Create bot keeps the dialog, dims Create and opens the chat only after the save", async () => {
  const app = await opened(createBot);
  const name = "Gated analyst";
  await app.press("role:button[Create]");
  await app.press("id:bot-create-picker >> text:New bot");
  await app.type("text:Name", name);
  await hold(app);
  await app.press("text:Create");
  await app.waitFor("role:button[Creating…]");
  expect(app.enabled("role:button[Creating…]")).toBe(false);
  expect(app.accessibility("role:button[Creating…]")?.busy).toBe(true);
  expect(app.enabled("label:Bot name")).toBe(false);
  expect(app.shows(`text:Message ${name}`)).toBe(false);
  await release(app);
  await app.waitFor(`text:Message ${name}`);
  await app.waitFor("label:Bot name", { state: "gone" });
});

test("deleting a bot dims its row until the server answers and removes its chat after", async () => {
  const app = await opened(deleteBot);
  const name = "Dimmed";
  app.onDialog((dialog) => {
    expect(dialog.title).toBe(`Delete ${name}?`);
    return "Delete";
  });
  expect(app.viewStyle(`role:button[${name}]`)?.effectiveOpacity).toBe(1);
  await hold(app);
  await app.rightClick(`role:button[${name}]`);
  await app.press("role:menuitem[Delete…]");
  await app.waitUntil(() => (app.viewStyle(`role:button[${name}]`)?.effectiveOpacity ?? 1) < 1);
  expect(app.shows(`role:button[${name}]`)).toBe(true);
  await release(app);
  await app.waitFor(`role:button[${name}]`, { state: "gone" });
  const fresh = await opened(deleteBot);
  expect(fresh.shows(`role:button[${name}]`)).toBe(false);
});

test("an answer waits for the save: the buttons are disabled, then the card shows the answer", async () => {
  const app = await opened(answer);
  await openChat(app, "Card holder");
  const card = "id:message-019af000-0000-7000-8000-000000011601";
  await app.waitFor(`${card} >> role:button[Apply]`);
  await hold(app);
  await app.press(`${card} >> role:button[Apply]`);
  await app.waitUntil(() => app.accessibility(`${card} >> role:button[Apply]`)?.busy === true);
  expect(app.enabled(`${card} >> role:button[Apply]`)).toBe(false);
  expect(app.enabled(`${card} >> role:button[Dismiss]`)).toBe(false);
  expect(app.shows(`${card} >> text:Allowed once`)).toBe(false);
  await release(app);
  await app.waitFor(`${card} >> text:Allowed once`);
  await app.waitFor(`${card} >> role:button[Dismiss]`, { state: "gone" });
});

test("a message shows Sending… until saved, and the reply arrives after the save", async () => {
  const app = await opened(sending);
  const name = "Listener";
  await openChat(app, name);
  await app.type(`text:Message ${name}`, "draft the release note");
  await hold(app);
  await app.press("role:button[Send]");
  await app.waitFor("text:Sending…");
  expect(app.shows("text:draft the release note")).toBe(true);
  expect(app.value(`text:Message ${name}`)).toBe("");
  expect(app.shows("id:bot-reply")).toBe(false);
  await release(app);
  await app.waitFor("text:Sending…", { state: "gone" });
  // The reply comes from the real test model.
  await app.waitFor("id:bot-reply", { timeout: 30_000 });
}, 60_000);

test("Log out waits while a save is pending", async () => {
  const app = await opened(logoutPin);
  const name = "Logout pin";
  await showChat(app, name);
  await hold(app);
  await app.rightClick(`role:button[${name}]`);
  await app.press("role:menuitem[Pin]");
  await app.press("role:button[Account]");
  await app.waitFor("text:Saving…");
  expect(app.enabled("text:Log out")).toBe(false);
  await expect(app.press("text:Log out")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  expect(app.requests().some((r) => r.method === "POST" && r.url.endsWith("/auth/logout"))).toBe(false);
  // The open menu follows the ledger: once the save is answered Log out is available again.
  await release(app);
  await app.waitFor("text:Saving…", { state: "gone" });
  expect(app.enabled("text:Log out")).toBe(true);
});
