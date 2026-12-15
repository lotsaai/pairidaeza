import { expect, test } from "nsh/test";
import activity from "./testing/recordings/app-activity.recording.json";
import freshQuoter from "./testing/recordings/app-fresh-quoter.recording.json";
import freshReactor from "./testing/recordings/app-fresh-reactor.recording.json";
import integrationsCount from "./testing/recordings/app-integrations-count.recording.json";
import newBotName from "./testing/recordings/app-new-bot-name.recording.json";
import optionQuestion from "./testing/recordings/app-option-question.recording.json";
import phoneBotDetails from "./testing/recordings/app-phone-bot-details.recording.json";
import phoneSettings from "./testing/recordings/app-phone-settings.recording.json";
import quoted from "./testing/recordings/app-quoted.recording.json";
import reacted from "./testing/recordings/app-reacted.recording.json";
import recruiter from "./testing/recordings/app-recruiter.recording.json";
import routineLifecycle from "./testing/recordings/app-routine-lifecycle.recording.json";
import routineRun from "./testing/recordings/app-routine-run.recording.json";
import searchOpens from "./testing/recordings/app-search-opens.recording.json";
import sender from "./testing/recordings/app-sender.recording.json";
import settingsDialog from "./testing/recordings/app-settings-dialog.recording.json";
import template from "./testing/recordings/app-template.recording.json";
import { createBot, open, openChat, routineZone } from "./testing/test-app";

// A bot's reply comes from the real test model, so waiting for it allows the model's time.
const REPLY = { timeout: 30_000 };

test("sending a message shows it, a reply arrives, and both are there in a fresh session", async () => {
  const app = await open("./App.tsx", { recording: sender });
  await openChat(app, "Sender");
  await app.type("text:Message Sender", "tighten the intro");
  await app.press("role:button[Send]");
  await app.waitFor("tighten the intro");
  expect(app.value("text:Message Sender")).toBe("");
  await app.waitFor("id:bot-reply", REPLY);
  app.dispose();
  const fresh = await open("./App.tsx", { recording: sender });
  await openChat(fresh, "Sender");
  await fresh.waitFor("tighten the intro");
  await fresh.waitFor("id:bot-reply");
}, 90_000);

test("an option question keeps its options once answered", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, recording: optionQuestion });
  await app.press("role:button[Chief of Staff]");
  await app.waitFor("role:button[Plan and prioritize]");
  expect(app.enabled("role:button[Research and explain]")).toBe(false);
});

test("a reply is quoted above the message it sends", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, platform: "macos", recording: quoted });
  await openChat(app, "Quoted");
  await app.hover("text:can the offsite move a day?");
  await app.waitFor("role:button[Reply]");
  await app.press("role:button[Reply]");
  await app.waitFor("role:button[Cancel reply]");
  await app.type("text:Message Quoted", "move it to Friday");
  await app.press("role:button[Send]");
  await app.waitFor("↩ You: can the offsite move a day?");
  await app.waitFor("role:button[Cancel reply]", { state: "gone" });
});

test("a reaction shows under its message", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, platform: "macos", recording: reacted });
  await openChat(app, "Reacted");
  await app.hover("text:did the board deck go out?");
  await app.waitFor("role:button[React]");
  // The pointer leaves the bubble for the actions beside it, and they stay.
  await app.hover("role:button[React]");
  await app.press("role:button[React]");
  await app.press("role:button[🎉]");
  await app.waitFor("role:button[🎉]", { state: "gone" });
  await app.waitFor("🎉");
});

// Each of these makes a bot, so its chat holds only its introduction and the messages the test sent. A reply arriving re-renders the
// transcript and ends the hover, so each waits for the introduction and for the reply before hovering.
test("in a new bot's chat, a reply is quoted above the message it sends", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, platform: "macos", recording: freshQuoter });
  const name = "Fresh quoter";
  await createBot(app, name);
  await app.waitFor("id:bot-reply", REPLY);
  const words = "what does next week look like?";
  await app.type(`text:Message ${name}`, words);
  await app.press("role:button[Send]");
  await app.waitFor("text:Sending…", { state: "gone" });
  await app.waitUntil(() => app.count("id:bot-reply") >= 2, REPLY);
  await app.hover(`text:${words}`);
  await app.waitFor("role:button[Reply]");
  await app.press("role:button[Reply]");
  await app.waitFor("role:button[Cancel reply]");
  await app.type(`text:Message ${name}`, "move it to Friday");
  await app.press("role:button[Send]");
  await app.waitFor(`↩ You: ${words}`);
  await app.waitFor("role:button[Cancel reply]", { state: "gone" });
}, 90_000);

test("in a new bot's chat, a reaction shows under its message", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, platform: "macos", recording: freshReactor });
  const name = "Fresh reactor";
  await createBot(app, name);
  await app.waitFor("id:bot-reply", REPLY);
  const words = "what does next month look like?";
  await app.type(`text:Message ${name}`, words);
  await app.press("role:button[Send]");
  await app.waitFor("text:Sending…", { state: "gone" });
  await app.waitUntil(() => app.count("id:bot-reply") >= 2, REPLY);
  await app.hover(`text:${words}`);
  await app.waitFor("role:button[React]");
  await app.press("role:button[React]");
  await app.press("role:button[🎉]");
  await app.waitFor("role:button[🎉]", { state: "gone" });
  await app.waitFor("🎉");
}, 90_000);

test("a new bot gets its own chat, where it introduces itself", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, recording: recruiter });
  const name = "Recruiter";
  await app.press("role:button[Create]");
  await app.press("id:bot-create-picker >> text:New bot");
  await app.type("label:Bot name", name);
  await app.press("role:button[Create bot]");
  await app.waitFor(`role:button[${name}]`);
  await app.waitFor("id:bot-reply", REPLY);
}, 60_000);

test("a new bot needs a name", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, recording: newBotName });
  await app.press("role:button[Create]");
  await app.press("id:bot-create-picker >> text:New bot");
  expect(app.enabled("role:button[Create bot]")).toBe(false);
  await app.waitFor("role:button[Cancel]");
});

test("search opens a chat", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, recording: searchOpens });
  await app.keyboard.press("mod+k");
  await app.type("text:Search chats, bots and pages", "finance");
  await app.keyboard.press("enter");
  await app.waitFor("text:Message Finance");
});

test("a routine is created, edited and deleted from the bot panel", async () => {
  const app = await open("./App.tsx", { width: 1400, height: 900, ...routineZone, recording: routineLifecycle });
  await openChat(app, "Routine keeper");
  await app.press("role:button[Routine keeper details]");
  await app.press("role:tab[Routines]");
  await app.waitFor("text:No routines yet. A routine runs an instruction on a schedule.");
  await app.press("role:button[New routine]");
  await app.type("label:Routine name", "Weekly review");
  await app.type("label:Routine instruction", "Sum up what this chat decided this week.");
  await app.press("role:button[Create routine]");
  await app.waitFor("role:button[Run now]");
  await app.press("label:Repeats");
  await app.press("Weekdays");
  await app.press("role:button[Save]");
  await app.press("role:button[Routines]");
  await app.waitFor("text:Weekdays at 09:00");
  await app.press("text:Weekly review");
  await app.press("label:Active");
  await app.press("role:button[Routines]");
  await app.waitFor("text:Paused");
  await app.press("text:Weekly review");
  app.onDialog(() => "Delete");
  await app.press("role:button[Delete routine]");
  await app.waitFor("text:No routines yet. A routine runs an instruction on a schedule.");
});

test("on a phone, bot details are a page with a way back", async () => {
  const app = await open("./App.tsx", { width: 390, height: 844, recording: phoneBotDetails });
  await app.press("role:button[Writer]");
  await app.press("role:button[Writer details]");
  await app.waitFor("role:tab[Settings]");
  await app.press("role:button[Back]");
  await app.waitFor("text:Message Writer");
});

test("settings open as a dialog with sections beside the page", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, recording: settingsDialog });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.waitFor("text:Send with Enter");
  await app.press("role:button[Usage]");
  await app.waitFor("text:Send with Enter", { state: "gone" });
  await app.press("role:button[Close user settings]");
  await app.waitFor("role:button[Close user settings]", { state: "gone" });
});

test("on a phone, settings sections are tabs above the page with a way back", async () => {
  const app = await open("./App.tsx", { width: 390, height: 844, recording: phoneSettings });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("label:Settings >> role:button[Organization]");
  await app.waitFor("text:Members");
  await app.press("label:Settings >> role:button[General]");
  await app.waitFor("text:Send with Enter");
  await app.press("role:button[Close user settings]");
  await app.waitFor("role:button[Account]");
});

test("connecting and removing an app updates the sidebar count", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, recording: integrationsCount });
  const connected = Number(
    app
      .texts()
      .find((text) => text.endsWith(" apps connected"))
      ?.split(" ")[0],
  );
  await app.press("text:Connect apps");
  await app.press("role:button[Add Notion]");
  await app.press("id:close-integrations");
  await app.waitFor(`text:${connected + 1} apps connected`);
  await app.press("text:Connect apps");
  await app.press(`role:button[${connected + 1} connected]`);
  await app.press("role:button[Open Notion]");
  app.onDialog((dialog) => {
    expect(dialog.title).toBe("Remove from every space?");
    return "Remove";
  });
  await app.press("role:button[Uninstall]");
  await app.press("id:close-integrations");
  await app.waitFor(`text:${connected} apps connected`);
});

test("a template makes a bot with its prompt and opens its chat", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, recording: template });
  await app.press("text:Connect apps");
  await app.press("role:button[Templates]");
  await app.press("role:button[Productivity]");
  await app.press("role:button[Open Claude Proxy]");
  await app.waitFor("text:It becomes the bot's instructions.");
  await app.press("role:button[Create bot]");
  await app.waitFor("text:Message Claude Proxy");
  // Its introduction lands before the test ends, so no run of it reorders the activity list the next test presses in.
  await app.waitFor("id:bot-reply", REPLY);
}, 60_000);

test("activity lists what needs an answer and opens its chat", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 800, recording: activity });
  await app.press("role:button[Activity]");
  await app.waitFor("text:Needs attention");
  await app.press("role:button[Chief of Staff, Needs input]");
  await app.waitFor("text:Message Chief of Staff");
  await app.press("role:button[Activity]");
  await app.waitFor("text:Needs attention", { state: "gone" });
});

test("running a routine logs the run, which opens the message it posted", async () => {
  const app = await open("./App.tsx", { width: 1400, height: 900, ...routineZone, recording: routineRun });
  await openChat(app, "Routine runner");
  await app.press("role:button[Routine runner details]");
  await app.press("role:tab[Routines]");
  await app.waitFor("text:Morning digest");
  await app.press("text:Morning digest");
  await app.press("role:button[Run now]");
  await app.waitFor("role:button[/^Open message/]", REPLY);
  await app.press("role:button[/^Open message/]");
  await app.waitFor("text:Message Routine runner");
  await app.waitFor("id:bot-reply");
}, 90_000);
