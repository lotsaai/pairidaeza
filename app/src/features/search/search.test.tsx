import { test } from "nsh/test";
import noResults from "../../../testing/recordings/search-no-results.recording.json";
import wordForm from "../../../testing/recordings/search-word-form.recording.json";
import { open } from "../../../testing/test-app";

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
