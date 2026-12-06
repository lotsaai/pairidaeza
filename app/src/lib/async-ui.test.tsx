import { type App, expect, test } from "nsh/test";
import { createBot, hold, open, release, unique } from "../../testing/test-app";

// Every test acts on what it makes itself (its own bots, its own copy of a conversation), so tests never depend on each other.

const wide = { width: 1280, height: 800 };
/** How many workspace document saves the app sent. */
const saves = (app: App) =>
  app.requests().filter(({ method, url }) => method === "PATCH" && url.endsWith("/data/documents/workspace")).length;

const opened = () => open("../../testing/gated-app.tsx", wide);

/** Whether `title`'s row is listed between the headers `from` and `to`, whichever way the list's texts run. */
function listedBetween(app: App, title: string, from: string, to: string) {
  const texts = app.texts();
  const [a, b] = [texts.indexOf(from), texts.indexOf(to)].sort((x, y) => x - y);
  const at = texts.indexOf(title);
  return at > a && at < b;
}

const pinned = (app: App, title: string) => listedBetween(app, title, "Pinned", "Operations");

test("typing a bot name writes only the bot, and its chat shows the new name", async () => {
  const app = await opened();
  const name = unique("Renamed");
  await createBot(app, name);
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
  const fresh = await opened();
  await fresh.waitFor(`role:button[${name} Pro]`);
});

test("pinning a chat moves its row at once and a 409 shows another device's pin and fails this one", async () => {
  const app = await opened();
  const mine = unique("Pin here");
  const theirs = unique("Pin there");
  await createBot(app, mine);
  await createBot(app, theirs);
  const other = await opened();
  await other.rightClick(`role:button[${theirs}]`);
  await other.press("role:menuitem[Pin]");
  await other.waitUntil(() => saves(other) === 1);
  await hold(app);
  expect(pinned(app, mine)).toBe(false);
  await app.rightClick(`role:button[${mine}]`);
  await app.press("role:menuitem[Pin]");
  await app.waitUntil(() => pinned(app, mine));
  await release(app);
  await app.waitFor("This changed on another device. Try again.");
  await app.waitUntil(() => pinned(app, theirs));
  expect(pinned(app, mine)).toBe(false);
});

test("Create bot keeps the dialog, dims Create and opens the chat only after the save", async () => {
  const app = await opened();
  const name = unique("Recruiter");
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
  const app = await opened();
  const name = unique("Doomed");
  await createBot(app, name);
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
  const fresh = await opened();
  expect(fresh.shows(`role:button[${name}]`)).toBe(false);
});

test("an answer waits for the save: the buttons are disabled, then the card shows the answer", async () => {
  const app = await opened();
  await app.press("role:button[Chief of Staff]");
  // The instructions card: the approval card is the one the mobile journey answers.
  await app.waitFor("id:message-c6 >> role:button[Apply]");
  await hold(app);
  await app.press("id:message-c6 >> role:button[Apply]");
  await app.waitUntil(() => app.accessibility("id:message-c6 >> role:button[Apply]")?.busy === true);
  expect(app.enabled("id:message-c6 >> role:button[Apply]")).toBe(false);
  expect(app.enabled("id:message-c6 >> role:button[Dismiss]")).toBe(false);
  expect(app.shows("id:message-c6 >> text:Allowed once")).toBe(false);
  await release(app);
  await app.waitFor("id:message-c6 >> text:Allowed once");
  await app.waitFor("id:message-c6 >> role:button[Dismiss]", { state: "gone" });
});

test("a message shows Sending… until saved, and the reply arrives after the save", async () => {
  const app = await opened();
  const name = unique("Listener");
  await createBot(app, name);
  await app.type(`text:Message ${name}`, "tighten the intro");
  await hold(app);
  await app.press("role:button[Send]");
  await app.waitFor("text:Sending…");
  expect(app.shows("text:tighten the intro")).toBe(true);
  expect(app.value(`text:Message ${name}`)).toBe("");
  expect(app.shows("text:on it. I'll report back here when it's done.")).toBe(false);
  await release(app);
  await app.waitFor("text:Sending…", { state: "gone" });
  await app.waitFor("on it. I'll report back here when it's done.");
});

test("Log out waits while a save is pending", async () => {
  const app = await opened();
  const name = unique("Pinned on logout");
  await createBot(app, name);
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
