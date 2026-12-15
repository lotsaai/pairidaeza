import { type App, expect, test } from "nsh/test";
import activityFilters from "../../../testing/recordings/sidebar-activity-filters.recording.json";
import activityFolds from "../../../testing/recordings/sidebar-activity-folds.recording.json";
import activityStop from "../../../testing/recordings/sidebar-activity-stop.recording.json";
import altUp from "../../../testing/recordings/sidebar-alt-up.recording.json";
import createMenu from "../../../testing/recordings/sidebar-create-menu.recording.json";
import dragReorder from "../../../testing/recordings/sidebar-drag-reorder.recording.json";
import escapeSearch from "../../../testing/recordings/sidebar-escape-search.recording.json";
import group from "../../../testing/recordings/sidebar-group.recording.json";
import newSpaceDialog from "../../../testing/recordings/sidebar-new-space-dialog.recording.json";
import panelOverChat from "../../../testing/recordings/sidebar-panel-over-chat.recording.json";
import panelResize from "../../../testing/recordings/sidebar-panel-resize.recording.json";
import panelWidest from "../../../testing/recordings/sidebar-panel-widest.recording.json";
import pin from "../../../testing/recordings/sidebar-pin.recording.json";
import railDrag from "../../../testing/recordings/sidebar-rail-drag.recording.json";
import railToggle from "../../../testing/recordings/sidebar-rail-toggle.recording.json";
import sectionRecording from "../../../testing/recordings/sidebar-section.recording.json";
import spaces from "../../../testing/recordings/sidebar-spaces.recording.json";
import { open, openChat, showChat, showChatsTop, showInChats } from "../../../testing/test-app";
import {
  activityAttention,
  activityTime,
  appliedFilters,
  emptyFilters,
  resolveDrop,
  rowAt,
  runMatches,
  searchText,
  sidebarGroups,
  STUCK_AFTER_MS,
} from "./sidebar-logic";

const wideWindow = { width: 1280, height: 800 };

test("the + menu filters bots, and New bot hides unless the query matches it", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: createMenu });
  await app.press("role:button[Create]");
  await app.waitFor("text:New group chat");
  await app.waitFor("text:New private space");
  await app.type("id:bot-create-picker", "zzz");
  await app.waitFor("id:bot-create-picker >> text:New bot", { state: "gone" });
  expect(app.shows("text:New group chat")).toBe(true);
  await app.clear("id:bot-create-picker");
  await app.type("id:bot-create-picker", "new");
  await app.waitFor("id:bot-create-picker >> text:New bot");
});

test("New private space opens its dialog from the + menu", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: newSpaceDialog });
  await app.press("role:button[Create]");
  await app.press("text:New private space");
  await app.waitFor("text:New space");
});

test("Escape closes the search field", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: escapeSearch });
  await app.press("role:button[Search]");
  await app.waitFor("label:Search chats");
  await app.keyboard.press("escape");
  await app.waitFor("label:Search chats", { state: "gone" });
});

test("activity filters show as chips, narrow the runs and reset together", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: activityFilters });
  await app.press("role:button[Activity]");
  await app.press("role:button[Search]");
  await app.press("role:button[Filters]");
  // The 15th of next month: later than every run, so nothing matches.
  const next = new Date();
  next.setDate(1);
  next.setMonth(next.getMonth() + 1);
  const day = `${next.getFullYear()}-${String(next.getMonth() + 1).padStart(2, "0")}-15`;
  await app.press("label:From");
  await app.press("role:button[Next month]");
  // The calendar's day, drawn last: a count in the list behind it may read 15 too.
  await app.press(`text:15 >> nth=${app.count("text:15") - 1}`);
  await app.waitFor(`text:From ${day}`);
  await app.waitFor("text:No runs match these filters.");
  await app.press("text:Reset all");
  await app.waitFor("text:No runs match these filters.", { state: "gone" });
  await app.waitFor("text:Needs attention");
  await app.type("label:Search runs", "sanity");
  await app.waitFor("text:Search: sanity");
  await app.press("role:button[Clear filter Search: sanity]");
  await app.waitFor("text:Search: sanity", { state: "gone" });
});

test("activity opens Needs attention and Recent, folds Working, and its compact rows say no status", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: activityFolds });
  await app.press("role:button[Activity]");
  await app.waitFor("role:button[Chief of Staff, Needs input]");
  expect(app.shows("text:Needs input")).toBe(false);
  await app.waitFor("role:button[Finance, Done]");
  expect(app.shows("role:button[Sales, Launch team, Running]")).toBe(false);
  await app.press("role:button[Working]");
  await app.waitFor("role:button[Sales, Launch team, Running]");
});

test("Stop puts the run in Recent as Cancelled", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: activityStop });
  await openChat(app, "Stopper");
  await app.press("role:button[Stop]");
  await app.waitFor("role:button[Stop]", { state: "gone" });
  await app.press("role:button[Activity]");
  await app.waitFor("role:button[Stopper, Cancelled]");
});

/** Whether row `a` is listed above row `b`; the list's texts may come bottom row first, so the Chats header says which way they run. */
const above = (app: App, a: string, b: string) => {
  const texts = app.texts();
  return texts.indexOf(a) < texts.indexOf(b) === texts.indexOf("Chats") < texts.indexOf("Sales");
};

test("Alt+Up moves a bot row up within its group, and stops at the top", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: altUp });
  const lower = "Keys lower";
  const upper = "Keys upper";
  await app.press(`role:button[${lower}]`);
  expect(above(app, upper, lower)).toBe(true);
  await app.keyboard.press("alt+up");
  await app.waitUntil(() => above(app, lower, upper));
  // The press scrolled the list to the row: from the top it draws every row the row passes on its way up.
  await showChatsTop(app);
  // Up past every row of the group, then once more: the row stays where it is.
  let before: string[] = [];
  while (JSON.stringify(before) !== JSON.stringify(app.texts())) {
    before = app.texts();
    await app.keyboard.press("alt+up");
    await app.wait(100);
  }
  expect(above(app, lower, upper)).toBe(true);
});

test("dragging a bot row above another reorders them", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, platform: "macos", recording: dragReorder });
  const lower = "Drag lower";
  const upper = "Drag upper";
  // The chats above them vary with what the recorded run left, so the list scrolls to the rows first.
  await showChat(app, lower);
  expect(above(app, upper, lower)).toBe(true);
  await app.drag(`role:button[${lower}]`, { y: -64 });
  await app.waitUntil(() => above(app, lower, upper));
});

/** Whether `title`'s row is listed between the headers `from` and `to`, whichever way the list's texts run. */
function listedBetween(app: App, title: string, from: string, to: string) {
  const texts = app.texts();
  const [a, b] = [texts.indexOf(from), texts.indexOf(to)].sort((x, y) => x - y);
  const at = texts.indexOf(title);
  return at > a && at < b;
}

test("a pin survives a new session", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: pin });
  const name = "Pin keeper";
  await showChat(app, name);
  expect(listedBetween(app, name, "Pinned", "Chats")).toBe(false);
  await app.rightClick(`role:button[${name}]`);
  await app.press("role:menuitem[Pin]");
  await showChatsTop(app);
  await app.waitUntil(() => listedBetween(app, name, "Pinned", "Operations"));
  const fresh = await open("../../../App.tsx", { ...wideWindow, recording: pin });
  await fresh.waitFor(`role:button[${name}]`);
  expect(listedBetween(fresh, name, "Pinned", "Operations")).toBe(true);
});

test("a new section holds its chat in a new session", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: sectionRecording });
  const name = "Sectioned";
  const section = "Field notes";
  await showChat(app, name);
  await app.rightClick(`role:button[${name}]`);
  await app.press("role:menuitem[Move to]");
  await app.press("text:New section…");
  await app.type("label:Section name", section);
  await app.keyboard.press("enter");
  await showChatsTop(app);
  await app.waitFor(`role:button[Personal, ${section}]`);
  await app.waitUntil(() => listedBetween(app, name, section, "Chats"));
  const fresh = await open("../../../App.tsx", { ...wideWindow, recording: sectionRecording });
  await fresh.waitFor(`role:button[Personal, ${section}]`);
  expect(listedBetween(fresh, name, section, "Chats")).toBe(true);
});

test("a new group chat is listed in a new session", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: group });
  const name = "Night shift";
  await app.press("role:button[Create]");
  await app.press("text:New group chat");
  await app.type("label:Name", name);
  await app.press("role:checkbox[Add Writer group]");
  await app.press("role:checkbox[Add Researcher group]");
  await app.press("role:button[Create group]");
  await app.waitFor(`text:${name}`);
  const fresh = await open("../../../App.tsx", { ...wideWindow, recording: group });
  await fresh.waitFor(`text:${name}`);
});

test("the toggle folds the sidebar to a rail of tiles and back", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: railToggle });
  // The seed has a second space, so each header names its space too.
  await app.waitFor("role:button[Personal, Operations]");
  await app.press("role:button[Minimize bots]");
  await app.waitFor("role:button[Show bots]");
  await app.waitFor("role:button[Personal, Operations]", { state: "gone" });
  await app.waitFor("role:button[Writer]");
  await app.press("role:button[Show bots]");
  await app.waitFor("role:button[Personal, Operations]");
});

test("dragging the sidebar's edge below the snap width folds it to the rail", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: railDrag });
  await app.drag("label:Resize bots sidebar", { x: -250 });
  await app.waitFor("role:button[Show bots]");
});

test("dragging the details panel's edge resizes it and saves the width", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: panelResize });
  await app.press("role:button[Chief of Staff]");
  await app.press("role:button[Chief of Staff details]");
  await app.drag("label:Resize panel", { x: -100 });
  await app.waitUntil(() => app.storage()["pairidaeza.panelWidth"] === "484");
});

test("dragging the details panel's edge far left widens it to all the room the sidebar leaves", async () => {
  const sidebarWidth = 316;
  const app = await open("../../../App.tsx", { ...wideWindow, recording: panelWidest });
  await app.press("role:button[Chief of Staff]");
  await app.press("role:button[Chief of Staff details]");
  await app.drag("label:Resize panel", { x: -2000 });
  await app.waitUntil(() => app.storage()["pairidaeza.panelWidth"] === String(wideWindow.width - sidebarWidth));
});

test("the details panel keeps its resize edge when it sits over the chat", async () => {
  const app = await open("../../../App.tsx", { width: 800, height: 800, recording: panelOverChat });
  await app.press("role:button[Chief of Staff]");
  await app.press("role:button[Chief of Staff details]");
  await app.waitFor("label:Resize panel");
});

test("with several spaces, headers name the space, and its actions delete it", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: spaces });
  const name = "Support";
  await app.press("role:button[Create]");
  await app.press("text:New private space");
  await app.type("label:Name", name);
  await app.press("role:button[Create space]");
  await app.waitFor("role:button[Personal, Pinned]");
  expect(app.shows("role:button[Actions for Personal]")).toBe(true);
  await showInChats(app, `role:button[Actions for ${name}]`);
  app.onDialog((dialog) => {
    expect(dialog.title).toBe(`Delete "${name}"?`);
    return "Delete space";
  });
  await app.press(`role:button[Actions for ${name}]`);
  await app.press("text:Delete space");
  await app.waitFor(`role:button[Actions for ${name}]`, { state: "gone" });
});

test("activityAttention: failed counts only when unread, queued only once it is old", () => {
  const now = Date.now();
  const at = (ms: number) => new Date(ms).toISOString();
  expect(activityAttention({ status: "failed", updatedAt: at(now) }, false, now)).toBe(null);
  expect(activityAttention({ status: "failed", updatedAt: at(now) }, true, now)).toBe("needs_attention");
  expect(activityAttention({ status: "queued", updatedAt: at(now) }, false, now)).toBe("working");
  expect(activityAttention({ status: "leased", updatedAt: at(now) }, false, now)).toBe("working");
  expect(activityAttention({ status: "queued", updatedAt: at(now - STUCK_AFTER_MS) }, false, now)).toBe("needs_attention");
  expect(activityAttention({ status: "waitingInput", updatedAt: at(now) }, false, now)).toBe("needs_attention");
  expect(activityAttention({ status: "completed", updatedAt: at(now) }, true, now)).toBe("unread");
});

test("filters apply by text, status and dates; From after To reads as the days between; a typed date that is not one filters nothing", () => {
  const run = { status: "completed" as const, updatedAt: new Date(2026, 2, 10, 12).toISOString() };
  const haystack = searchText({ botName: "Inbox", groupName: "Launch team" }, "drafted the reply");
  const f = (patch: object) => appliedFilters({ ...emptyFilters(), ...patch });
  expect(runMatches(run, haystack, f({ query: "DRAFTED" }))).toBe(true);
  expect(runMatches(run, haystack, f({ query: "inbox launch" }))).toBe(true);
  expect(runMatches(run, haystack, f({ status: "failed" }))).toBe(false);
  expect(runMatches(run, haystack, f({ from: "2026-03-10", to: "2026-03-10" }))).toBe(true);
  expect(runMatches(run, haystack, f({ from: "2026-03-12", to: "2026-03-09" }))).toBe(true);
  expect(runMatches(run, haystack, f({ from: "2026-03-11" }))).toBe(false);
  expect(runMatches(run, haystack, f({ to: "2026-03-09" }))).toBe(false);
  expect(f({ from: "2026-03" }).from).toBe("");
});

test("activity times read just now, then minutes, hours and days ago for a week, then a date", () => {
  const now = new Date(2026, 11, 12, 12).getTime();
  const ago = (ms: number) => new Date(now - ms).toISOString();
  expect(activityTime(ago(30_000), "en-US", now)).toBe("just now");
  expect(activityTime(ago(5 * 60_000), "en-US", now)).toBe("5m ago");
  expect(activityTime(ago(3 * 3_600_000), "en-US", now)).toBe("3h ago");
  expect(activityTime(ago(6 * 86_400_000), "en-US", now)).toBe("6d ago");
  expect(activityTime(new Date(2026, 10, 2, 12).toISOString(), "en-US", now)).toBe("Nov 2");
  expect(activityTime(new Date(2025, 10, 2, 12).toISOString(), "en-US", now)).toBe("Nov 2, 2025");
});

test("drops: reorder among siblings, move to a section, join a group, never across pinned or spaces", () => {
  const bot = { id: "a", botId: "a", spaceId: "s", pinned: false, sectionId: null };
  const sibling = { kind: "bot" as const, id: "b", spaceId: "s", pinned: false, sectionId: null };
  expect(resolveDrop(bot, sibling, 10)).toEqual({ action: "reorder", targetId: "b" });
  expect(resolveDrop(bot, { ...sibling, sectionId: "ops" }, 10)).toEqual({ action: "move", sectionId: "ops" });
  expect(resolveDrop(bot, { ...sibling, pinned: true }, 10)).toBe(null);
  expect(resolveDrop(bot, { ...sibling, spaceId: "t" }, 10)).toBe(null);
  expect(resolveDrop(bot, { kind: "section", spaceId: "s", sectionId: "ops" }, 10)).toEqual({ action: "move", sectionId: "ops" });
  expect(resolveDrop({ ...bot, pinned: true }, { kind: "section", spaceId: "s", sectionId: "ops" }, 10)).toBe(null);
  const group = { kind: "group" as const, id: "g", spaceId: "s", memberIds: ["x", "y"] };
  expect(resolveDrop(bot, group, 10)).toEqual({ action: "join", groupId: "g" });
  expect(resolveDrop(bot, group, 2)).toBe(null);
  expect(resolveDrop(bot, { ...group, memberIds: ["a", "y"] }, 10)).toBe(null);
});

test("rowAt finds the row a drag ends over", () => {
  const heights = [36, 64, 64, 64];
  expect(rowAt(heights, 2, 0)).toBe(2);
  expect(rowAt(heights, 2, -64)).toBe(1);
  expect(rowAt(heights, 2, -200)).toBe(0);
  expect(rowAt(heights, 1, 500)).toBe(3);
});

test("with several spaces a group keeps its space name over the section, and an empty space keeps a header", () => {
  const member = { id: "u", name: "A", email: "a@x", role: "owner" as const };
  const spaces = [
    { id: "p", organizationId: "o", name: "Personal", isDefault: true, revision: 0, members: [member], role: "owner" as const },
    { id: "q", organizationId: "o", name: "Support", isDefault: false, revision: 0, members: [member], role: "owner" as const },
  ];
  const chat = { id: "c", botIds: ["c"], title: "C", preview: "", time: "", spaceId: "p" };
  const groups = sidebarGroups({ spaces, chats: [chat], sections: [{ id: "s1", spaceId: "p", name: "Ops" }], query: "" });
  expect(groups.map((g) => [g.title, g.subtitle, g.firstOfSpace])).toEqual([
    ["Personal", "Ops", true],
    ["Personal", "Chats", false],
    ["Support", undefined, true],
  ]);
  expect(groups[2].kind).toBe("empty");
});
