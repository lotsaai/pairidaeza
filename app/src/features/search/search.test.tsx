import { expect, test } from "nsh/test";
import noResults from "../../../testing/recordings/search-no-results.recording.json";
import wordForm from "../../../testing/recordings/search-word-form.recording.json";
import { hold, open, release } from "../../../testing/test-app";

const wideWindow = { width: 1280, height: 800 };

test("search finds a message by another form of its word and opens its chat", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: wordForm });
  await app.keyboard.press("mod+k");
  await app.type("text:Search chats, bots and pages", "confused");
  await app.waitFor("text:Messages");
  await app.keyboard.press("enter");
  await app.waitFor("text:Message Launch team");
});

test("search for a word no message holds shows no results", async () => {
  const app = await open("../../../App.tsx", { ...wideWindow, recording: noResults });
  await app.keyboard.press("mod+k");
  await app.type("text:Search chats, bots and pages", "xylophonic");
  await app.waitFor("text:No results");
});

test("a late search response does not replace the latest results", async () => {
  const app = await open("../../../testing/gated-app.tsx", { ...wideWindow, recording: noResults });
  const input = "text:Search chats, bots and pages";
  await app.keyboard.press("mod+k");
  await hold(app, "GET", "/search?q=confused");
  await app.type(input, "confused");
  await app.waitUntil(() => app.storage()["test.held-response"]?.endsWith("/search?q=confused") === true);
  await app.clear(input);
  await app.type(input, "xylophonic");
  await app.waitUntil(() => app.requests().some(({ url }) => url.endsWith("/search?q=xylophonic")));
  await app.waitFor("text:Searching…", { state: "gone" });
  await app.waitFor("text:No results");
  await release(app, "GET");
  expect(app.shows("text:Messages")).toBe(false);
  expect(app.shows("text:No results")).toBe(true);
});
