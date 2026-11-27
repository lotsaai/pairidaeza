import { type App, expect, test } from "nsh/test";
import { type FixtureServer, fixtureServer } from "./test-app";

const wide = { width: 1280, height: 800 };
const SAVE_FAILED = "Couldn't save. Try again.";
const LOAD_FAILED = "Couldn't load your workspace. Check your connection and try again.";
const UUID_V7 = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

interface WorkspaceState {
  bots: { id: string; name: string }[];
  chats: { id: string; title: string; pinned?: boolean | null; botIds: string[] }[];
  messages: Record<string, { kind: string; text?: string }[]>;
  preferences: Record<string, unknown>;
}

/** The workspace document as the server holds it. */
const workspace = (server: FixtureServer) => server.documents.workspace.state as unknown as WorkspaceState;

/** The workspace PATCHes the server got after the first `from`. */
const saves = (server: FixtureServer, from = 0) => server.patches.filter((p) => p.namespace === "workspace").slice(from);

/** Moves app time, so a delayed answer arrives. */
const elapse = (app: App, ms: number) => app.clock!.runFor(ms);

/** The app on a fresh fixture server, with the number of saves it made while opening. */
async function opened() {
  const server = await fixtureServer();
  const app = await server.open("./App.tsx", wide);
  return { server, app, base: saves(server).length };
}

/** Whether `title`'s row is listed between the headers `from` and `to`, whichever way the list's texts run. */
function listedBetween(app: App, title: string, from: string, to: string) {
  const texts = app.texts();
  const [a, b] = [texts.indexOf(from), texts.indexOf(to)].sort((x, y) => x - y);
  const at = texts.indexOf(title);
  return at > a && at < b;
}

test("a preference switch flips at once, rolls back with a note when the save fails", async () => {
  const { server, app, base } = await opened();
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.waitFor("text:Send with Enter");
  expect(app.accessibility("role:switch[Send with Enter]")?.checked).toBe("true");
  server.delayNext("workspace", 1000);
  server.failNext("workspace");
  await app.press("role:switch[Send with Enter]");
  // The save is held: the switch already shows the new value, with no busy state and no note.
  expect(app.accessibility("role:switch[Send with Enter]")?.checked).toBe("false");
  expect(app.accessibility("role:switch[Send with Enter]")?.busy).toBe(false);
  // Settings shows rakazo's own line for a failed chat preference (AccountSettingsOverlay.tsx:562-564).
  expect(app.shows("Could not save")).toBe(false);
  expect(saves(server, base).length).toBe(1);
  await elapse(app, 1500);
  await app.waitFor("Could not save");
  expect(app.accessibility("role:switch[Send with Enter]")?.checked).toBe("true");
  expect(saves(server, base).map((p) => p.status)).toEqual([500]);
  expect(workspace(server).preferences.sendWithEnter).toBe(true);
});

test("typing a bot name saves the latest text once", async () => {
  const { server, app, base } = await opened();
  await app.press("role:button[Researcher]");
  await app.press("role:button[Researcher details]");
  await app.waitFor("role:tab[Settings]");
  server.delayNext("workspace", 1000);
  // The panel's first input is the bot's name.
  await app.type("role:region[Side panel]", " Pro");
  await elapse(app, 1500);
  await app.waitUntil(() => workspace(server).bots.find((b) => b.id === "researcher")?.name === "Researcher Pro");
  expect(saves(server, base).length).toBeLessThanOrEqual(2);
  expect(saves(server, base).every((p) => p.status === 200)).toBe(true);
  await app.waitFor("role:button[Researcher Pro]");
});

test("pinning a chat moves its row at once and a 409 keeps another device's new chat", async () => {
  const { server, app, base } = await opened();
  const chats = workspace(server).chats;
  server.edit("workspace", {
    chats: [...chats, { ...chats[0], id: "remote-chat", title: "Remote chat", pinned: null, botIds: ["inbox"] }],
  });
  // The first answer is the 409, the second the rebased save.
  server.delayNext("workspace", 1000);
  server.delayNext("workspace", 1000);
  expect(listedBetween(app, "Writer", "Pinned", "Operations")).toBe(false);
  await app.rightClick("role:button[Writer]");
  await app.press("role:menuitem[Pin]");
  await app.waitUntil(() => listedBetween(app, "Writer", "Pinned", "Operations"));
  expect(app.shows("text:Remote chat")).toBe(false);
  expect(saves(server, base).length).toBe(1);
  await elapse(app, 1500);
  // The server's state is the confirmed state before the rebased save arrives: its chat shows, the pin stays.
  await app.waitFor("text:Remote chat");
  expect(listedBetween(app, "Writer", "Pinned", "Operations")).toBe(true);
  await app.waitUntil(() => saves(server, base).length === 2);
  await elapse(app, 1500);
  expect(saves(server, base).map((p) => p.status)).toEqual([409, 200]);
  expect(workspace(server).chats.find((c) => c.id === "writer")?.pinned).toBe(true);
  expect(workspace(server).chats.some((c) => c.id === "remote-chat")).toBe(true);
  expect(app.shows("text:Remote chat")).toBe(true);
});

test("Create bot keeps the dialog, dims Create and opens the chat only after the save", async () => {
  const { server, app, base } = await opened();
  await app.press("role:button[Create]");
  await app.press("text:New bot");
  await app.type("text:Name", "Recruiter");
  server.delayNext("workspace", 1000);
  await app.press("text:Create");
  await app.waitFor("role:button[Creating…]");
  expect(app.enabled("role:button[Creating…]")).toBe(false);
  expect(app.accessibility("role:button[Creating…]")?.busy).toBe(true);
  expect(app.enabled("label:Bot name")).toBe(false);
  expect(app.shows("text:Message Recruiter")).toBe(false);
  expect(workspace(server).bots.some((b) => b.name === "Recruiter")).toBe(true);
  expect(saves(server, base).length).toBe(1);
  await elapse(app, 1500);
  await app.waitFor("text:Message Recruiter");
  await app.waitFor("label:Bot name", { state: "gone" });
  expect(saves(server, base).length).toBe(1);
});

test("a failed Create bot keeps the dialog and the typed name and shows a note", async () => {
  const { server, app, base } = await opened();
  await app.press("role:button[Create]");
  await app.press("text:New bot");
  await app.type("text:Name", "Recruiter");
  // The Chief of Staff chat already has a Dismiss button of its own: the note's is the next one.
  const dismisses = app.count("role:button[Dismiss]");
  server.failNext("workspace");
  await app.press("text:Create");
  await app.waitFor(SAVE_FAILED);
  expect(app.shows("label:Bot name")).toBe(true);
  expect(app.value("label:Bot name")).toBe("Recruiter");
  expect(app.enabled("label:Bot name")).toBe(true);
  expect(app.shows("role:button[Create]")).toBe(true);
  expect(app.count("role:button[Dismiss]")).toBe(dismisses + 1);
  expect(app.shows("text:Message Recruiter")).toBe(false);
  expect(saves(server, base).map((p) => p.status)).toEqual([500]);
  expect(workspace(server).bots.some((b) => b.name === "Recruiter")).toBe(false);
  await app.press(`role:button[Dismiss] >> nth=${dismisses}`);
  await app.waitFor(SAVE_FAILED, { state: "gone" });
});

test("deleting a chat dims its row until the save and removes it after", async () => {
  const { server, app, base } = await opened();
  app.onDialog((dialog) => {
    expect(dialog.title).toBe('Delete "Writer"?');
    return "Delete";
  });
  expect(app.viewStyle("role:button[Writer]")?.effectiveOpacity).toBe(1);
  server.delayNext("workspace", 1000);
  await app.rightClick("role:button[Writer]");
  await app.press("role:menuitem[Delete…]");
  await app.waitUntil(() => (app.viewStyle("role:button[Writer]")?.effectiveOpacity ?? 1) < 1);
  expect(app.shows("role:button[Writer]")).toBe(true);
  expect(saves(server, base).length).toBe(1);
  await elapse(app, 1500);
  await app.waitFor("role:button[Writer]", { state: "gone" });
  expect(workspace(server).chats.some((c) => c.id === "writer")).toBe(false);
});

test("an approval answer waits for the save: the buttons are disabled, then the card shows Allowed once", async () => {
  const { server, app } = await opened();
  await app.press("role:button[Chief of Staff]");
  await app.waitFor("role:button[Allow once]");
  // Opening the unread chat saved too: the answer is the save that changes messages.
  const answers = () => saves(server).filter((p) => "messages" in p.changes);
  server.delayNext("workspace", 1000);
  await app.press("role:button[Allow once]");
  await app.waitUntil(() => app.accessibility("role:button[Allow once]")?.busy === true);
  expect(app.enabled("role:button[Allow once]")).toBe(false);
  expect(app.enabled("role:button[Deny]")).toBe(false);
  expect(app.shows("text:Allowed once")).toBe(false);
  expect(answers().length).toBe(1);
  await elapse(app, 1500);
  await app.waitFor("text:Allowed once");
  await app.waitFor("role:button[Deny]", { state: "gone" });
  expect(answers().map((p) => p.status)).toEqual([200]);
});

test("a message shows Sending… until saved, the reply arrives after the save, and a failed one offers Retry that sends it once", async () => {
  const { server, app, base } = await opened();
  await app.press("role:button[Writer]");
  await app.type("text:Message Writer", "tighten the intro");
  server.delayNext("workspace", 1000);
  await app.press("role:button[Send]");
  await app.waitFor("text:Sending…");
  expect(app.shows("text:tighten the intro")).toBe(true);
  expect(app.value("text:Message Writer")).toBe("");
  expect(app.shows("text:on it. I'll report back here when it's done.")).toBe(false);
  expect(saves(server, base).length).toBe(1);
  await elapse(app, 1500);
  await app.waitFor("text:Sending…", { state: "gone" });
  await app.waitFor("on it. I'll report back here when it's done.");

  await app.type("text:Message Writer", "and the ending");
  server.failNext("workspace");
  const before = saves(server).length;
  await app.press("role:button[Send]");
  await app.waitFor("text:Not sent.");
  expect(app.shows("text:and the ending")).toBe(true);
  expect(workspace(server).messages.writer.some((m) => m.text === "and the ending")).toBe(false);
  await app.press("role:button[Retry]");
  await app.waitFor("text:Not sent.", { state: "gone" });
  await app.waitUntil(() => workspace(server).messages.writer.some((m) => m.text === "and the ending"));
  expect(saves(server, before)[0].status).toBe(500);
  expect(saves(server, before)[1].status).toBe(200);
  expect(workspace(server).messages.writer.filter((m) => m.text === "and the ending").length).toBe(1);
  expect(app.count("text:and the ending")).toBe(1);
});

test("Log out waits while a save is pending", async () => {
  const { server, app } = await opened();
  server.delayNext("workspace", 1000);
  await app.rightClick("role:button[Writer]");
  await app.press("role:menuitem[Pin]");
  await app.press("role:button[Account]");
  await app.waitFor("text:Saving…");
  expect(app.enabled("text:Log out")).toBe(false);
  await expect(app.press("text:Log out")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  expect(app.requests().some((r) => r.method === "POST")).toBe(false);
  // The open menu follows the ledger: once the save is answered Log out is available again.
  await elapse(app, 1500);
  await app.waitFor("text:Saving…", { state: "gone" });
  expect(app.enabled("text:Log out")).toBe(true);
});

test("ids the app makes are UUID version 7", async () => {
  const { server, app } = await opened();
  await app.press("role:button[Create]");
  await app.press("text:New bot");
  await app.type("text:Name", "Recruiter");
  await app.press("text:Create");
  await app.waitFor("text:Message Recruiter");
  const bots = workspace(server).bots;
  const created = bots[bots.length - 1];
  expect(created.name).toBe("Recruiter");
  expect(created.id).toMatch(UUID_V7);
  expect(workspace(server).chats[0].id).toBe(created.id);
});

test("a failed bootstrap shows Retry, and Retry opens the workspace", async () => {
  const server = await fixtureServer();
  server.failBootstrap();
  const app = await server.start("./App.tsx", wide);
  await app.waitFor(LOAD_FAILED);
  expect(app.shows("role:button[Account]")).toBe(false);
  server.delayBootstrap(1000);
  await app.press("role:button[Retry]");
  // The error screen gives way to the loading screen while the retry runs.
  await app.waitFor("Loading workspace");
  expect(app.shows(LOAD_FAILED)).toBe(false);
  await elapse(app, 1500);
  await app.waitFor("role:button[Writer]");
  expect(app.shows(LOAD_FAILED)).toBe(false);
  expect(app.requests().filter((r) => r.method === "GET" && r.url.endsWith("/api/data/bootstrap")).length).toBe(2);
});
