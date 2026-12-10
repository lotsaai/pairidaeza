import type { ThreadMessage } from "pairidaeza/native";
import { type App, expect, test } from "nsh/test";
import divider from "../../../testing/recordings/transcript-divider.recording.json";
import olderPages from "../../../testing/recordings/transcript-older-pages.recording.json";
import reaction from "../../../testing/recordings/transcript-reaction.recording.json";
import { open, openChat } from "../../../testing/test-app";
import { buildRows, dividerLabel } from "./transcript";

const wide = { width: 1280, height: 800 };

/** The open chat's messages. The sidebar's rows are other views: each previews its chat's newest message, so a count or a wait on a message's words must stay inside the transcript. */
const transcript = "id:chat-messages";

/** The message reads the app sent, as URLs, in order. */
const reads = (app: App) =>
  app
    .requests()
    .filter((r) => r.method === "GET" && r.url.includes("/messages?"))
    .map((r) => r.url);

/** Scrolls the transcript up until `selector` shows, giving each older page time to arrive. */
async function scrollUpTo(app: App, selector: string) {
  for (let step = 0; step < 12 && !app.shows(selector); step += 1) {
    await app.scroll("id:chat-messages", -2500);
    await app.waitFor(selector, { timeout: 500 }).catch(() => {});
  }
  await app.waitFor(selector);
}

test("older messages load as the reader scrolls up, one page at a time", async () => {
  // One device fills a chat; another opens it, as a second device of the same user would.
  const seeder = await open("../../../testing/transcript-app.tsx", { ...wide, recording: olderPages });
  const name = "Long history";
  await seeder.host.send("seed", { title: name, count: 120, label: "Note" });
  await seeder.waitUntil(() => seeder.requests().some((r) => r.url.endsWith("/messages?limit=1")), { timeout: 60_000 });

  const reader = await open("../../../App.tsx", { ...wide, recording: olderPages });
  // When this chat is the one the app opened by itself, its newest page is read before the press, which then changes nothing.
  await openChat(reader, name);
  // The sidebar's preview already reads "Note 120": wait for the transcript itself.
  await reader.waitFor(`${transcript} >> text:Note 120`);
  const older = () => reads(reader).filter((url) => url.includes("before="));
  expect(reads(reader).some((url) => url.includes("limit=50") && !url.includes("before="))).toBe(true);
  expect(older()).toEqual([]);
  await scrollUpTo(reader, `${transcript} >> text:Note 001`);
  // 120 messages are the newest page of 50 and two older ones, each read once, from the cursor the page before it gave.
  expect(older()).toHaveLength(2);
  expect(new Set(older()).size).toBe(2);
});

test("a divider opens the transcript, and messages sent together share it", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: divider });
  const name = "Dated";
  await openChat(app, name);
  for (const words of ["first line", "second line"]) {
    await app.type(`text:Message ${name}`, words);
    await app.press("role:button[Send]");
    await app.waitFor("text:Sending…", { state: "gone" });
  }
  await app.waitFor("text:second line");
  expect(app.texts().filter((text) => text.startsWith("Today "))).toHaveLength(1);
});

test("a reaction shows under its message, not as a message of its own, and survives a fresh session", async () => {
  const mac = { ...wide, platform: "macos" } as const;
  const app = await open("../../../App.tsx", { ...mac, recording: reaction });
  const name = "Reaction keeper";
  await openChat(app, name);
  const words = "which launch date did we pick?";
  await app.hover(`${transcript} >> text:${words}`);
  await app.press("role:button[React]");
  await app.press("role:button[🎉]");
  await app.waitFor("role:button[🎉]", { state: "gone" });
  await app.waitFor(`${transcript} >> text:🎉`);
  // A reaction that was a bubble too would show its emoji twice in the transcript.
  expect(app.count(`${transcript} >> text:🎉`)).toBe(1);

  const fresh = await open("../../../App.tsx", { ...mac, recording: reaction });
  await openChat(fresh, name);
  await fresh.waitFor(`${transcript} >> text:${words}`);
  await fresh.waitFor(`${transcript} >> text:🎉`);
  // The chat's own row in the sidebar now previews its newest message, the reaction: that is not the transcript.
  expect(fresh.count(`${transcript} >> text:🎉`)).toBe(1);
});

// A message as the server answers it, for the pure rules the transcript draws by.
const at = (day: number, hour = 0, minute = 0) => new Date(2026, 9, day, hour, minute).toISOString();
const say = (id: string, createdAt: string, text: string, more: Partial<ThreadMessage> = {}): ThreadMessage => ({
  id,
  threadId: "t",
  role: "user",
  blocks: [{ kind: "text", text }],
  mine: false,
  createdAt,
  ...more,
});

test("dividers open the transcript, a new day and a gap of fifteen minutes", () => {
  const rows = buildRows(
    [say("a", at(8, 12), "one"), say("b", at(8, 12, 14), "two"), say("c", at(8, 12, 29), "three"), say("d", at(9, 0, 1), "four")],
    true,
  );
  expect(rows.map((row) => (row.kind === "date" ? `divider before ${row.id.slice("date:".length)}` : row.id))).toEqual([
    "divider before a",
    "a",
    "b",
    "divider before c",
    "c",
    "divider before d",
    "d",
  ]);
  const now = new Date(2026, 9, 8, 15);
  expect(dividerLabel(at(8, 14, 20), "en-US", now).startsWith("Today ")).toBe(true);
  expect(dividerLabel(at(7, 9, 14), "en-US", now).startsWith("Yesterday ")).toBe(true);
});

test("reactions fold under the message they answer", () => {
  const rows = buildRows(
    [
      say("a", at(8, 12), "hello", { role: "bot", botId: "x" }),
      say("b", at(8, 12, 1), "🎉", { replyToMessageId: "a" }),
      say("c", at(8, 12, 2), "🎉", { replyToMessageId: "a" }),
      say("d", at(8, 12, 3), "👍", { replyToMessageId: "a" }),
    ],
    true,
  );
  expect(rows.flatMap((row) => (row.kind === "message" ? [row.id] : []))).toEqual(["a"]);
  const parent = rows.find((row) => row.kind === "message");
  expect(parent?.kind === "message" ? parent.reactions : undefined).toEqual({ "🎉": 2, "👍": 1 });
});

test("an emoji reply stays a message when it is not a reaction the transcript can fold", () => {
  const ids = (messages: ThreadMessage[]) => buildRows(messages, true).flatMap((row) => (row.kind === "message" ? [row.id] : []));
  const parent = say("a", at(8, 12), "hello", { role: "bot", botId: "x" });
  // Its target is not held: an older page may bring it.
  expect(ids([say("e", at(8, 12, 1), "🎉", { replyToMessageId: "missing" })])).toEqual(["e"]);
  // Its target is itself a reaction.
  const reaction = say("b", at(8, 12, 1), "🎉", { replyToMessageId: "a" });
  expect(ids([parent, reaction, say("f", at(8, 12, 2), "👍", { replyToMessageId: "b" })])).toEqual(["a", "f"]);
  // Not one of the six emoji, not alone, and not a reply.
  expect(ids([parent, say("g", at(8, 12, 1), "🔥", { replyToMessageId: "a" })])).toEqual(["a", "g"]);
  expect(ids([parent, say("h", at(8, 12, 1), "well done 🎉", { replyToMessageId: "a" })])).toEqual(["a", "h"]);
  expect(ids([parent, say("i", at(8, 12, 1), "🎉")])).toEqual(["a", "i"]);
});
