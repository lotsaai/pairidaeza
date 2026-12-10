import { type App, expect, test } from "nsh/test";
import actions from "./testing/recordings/mobile-actions.recording.json";
import approval from "./testing/recordings/mobile-approval.recording.json";
import botCreation from "./testing/recordings/mobile-bot-creation.recording.json";
import botDetails from "./testing/recordings/mobile-bot-details.recording.json";
import freshActions from "./testing/recordings/mobile-fresh-actions.recording.json";
import integrations from "./testing/recordings/mobile-integrations.recording.json";
import relay from "./testing/recordings/mobile-relay.recording.json";
import search from "./testing/recordings/mobile-search.recording.json";
import settings from "./testing/recordings/mobile-settings.recording.json";
import { open, openChat } from "./testing/test-app";

/** Hovers where the app's platform has a mouse (a desktop, the web); the driver rejects on a phone, where the actions always show. */
async function hoverWhereMouse(app: App, selector: string) {
  try {
    await app.hover(selector);
  } catch (error) {
    if (!String(error).includes("has no mouse")) throw error;
  }
}

/** Creates a bot named `name` the way the phone's picker does, and waits for its chat, which opens once the bot is saved. */
async function createBotOnPhone(app: App, name: string) {
  await app.press("role:button[Create]");
  await app.type("id:bot-create-picker >> text:Search", "new bot");
  await app.press("id:bot-create-picker >> text:New bot");
  await app.waitFor("label:Bot name");
  await app.type("text:Name", name);
  await app.press("text:Create");
  await app.waitFor(`text:Message ${name}`);
}

test("mobile chat sends a message, a reply arrives, and it reopens from the chat list", async () => {
  const app = await open("./App.tsx", { recording: relay });
  await openChat(app, "Pocket relay");
  await app.type("text:Message Pocket relay", "Shorten the summary");
  await app.press("role:button[Send]");
  await app.waitFor("Shorten the summary");
  expect(app.value("text:Message Pocket relay")).toBe("");
  // The reply comes from the real test model.
  await app.waitFor("id:bot-reply", { timeout: 30_000 });
  await app.press("role:button[Back]");
  await app.press("role:button[Pocket relay]");
  await app.waitFor("Shorten the summary");
}, 60_000);

test("mobile approval answers once and answered options stay disabled", async () => {
  const app = await open("./App.tsx", { recording: approval });
  await openChat(app, "Pocket approver");
  await app.press("role:button[Allow once]");
  await app.waitFor("Allowed once");
  await app.waitFor("role:button[Deny]", { state: "gone" });
  await app.waitFor("role:button[Plan and prioritize]");
  expect(app.enabled("role:button[Research and explain]")).toBe(false);
});

test("mobile message actions quote a reply and retain a reaction", async () => {
  const app = await open("./App.tsx", { recording: actions });
  await openChat(app, "Pocket actions");
  await hoverWhereMouse(app, "text:is the hiring loop on track?");
  await app.press("id:message-019af000-0000-7000-8000-000000010301 >> role:button[React]");
  await app.waitFor("role:button[👍]");
  await app.press("role:button[👍]");
  await app.waitFor("role:button[👍]", { state: "gone" });
  await app.waitFor("👍");
  await hoverWhereMouse(app, "text:is the hiring loop on track?");
  await app.press("id:message-019af000-0000-7000-8000-000000010301 >> role:button[Reply]");
  await app.waitFor("role:button[Cancel reply]");
  await app.type("text:Message Pocket actions", "move it to Friday");
  await app.press("role:button[Send]");
  if (app.shows("role:button[Jump to latest]")) await app.press("role:button[Jump to latest]");
  await app.waitFor("↩ You: is the hiring loop on track?");
  await app.waitFor("role:button[Cancel reply]", { state: "gone" });
  await app.press("role:button[Back]");
  await app.press("role:button[Pocket actions]");
  await app.waitFor("👍");
});

test("in a new bot's chat, mobile message actions quote a reply and retain a reaction", async () => {
  const app = await open("./App.tsx", { recording: freshActions });
  const name = "Pocket quoter";
  await createBotOnPhone(app, name);
  const words = "what does tomorrow look like?";
  // The rails above the message about to be sent: a phone and a narrow window show every message's, a wide one only the hovered message's.
  const above = app.count("role:button[React]");
  await app.type(`text:Message ${name}`, words);
  await app.press("role:button[Send]");
  await app.waitFor("text:Sending…", { state: "gone" });
  await hoverWhereMouse(app, `text:${words}`);
  await app.waitFor(`role:button[React] >> nth=${above}`);
  await app.press(`role:button[React] >> nth=${above}`);
  await app.waitFor("role:button[👍]");
  await app.press("role:button[👍]");
  await app.waitFor("role:button[👍]", { state: "gone" });
  await app.waitFor("text:👍");
  await hoverWhereMouse(app, `text:${words}`);
  await app.waitFor(`role:button[Reply] >> nth=${above}`);
  await app.press(`role:button[Reply] >> nth=${above}`);
  await app.waitFor("role:button[Cancel reply]");
  await app.type(`text:Message ${name}`, "move it to Friday");
  await app.press("role:button[Send]");
  if (app.shows("role:button[Jump to latest]")) await app.press("role:button[Jump to latest]");
  await app.waitFor(`↩ You: ${words}`);
  await app.waitFor("role:button[Cancel reply]", { state: "gone" });
  await app.press("role:button[Back]");
  await app.press(`role:button[${name}]`);
  await app.waitFor("text:👍");
});

test("mobile bot creation validates its name and survives a fresh session", async () => {
  const app = await open("./App.tsx", { recording: botCreation });
  const name = "Pocket scout";
  await app.press("role:button[Create]");
  await app.type("id:bot-create-picker >> text:Search", "new bot");
  await app.press("id:bot-create-picker >> text:New bot");
  await app.waitFor("label:Bot name");
  expect(app.enabled("role:button[Create bot]")).toBe(false);
  await app.waitFor("role:button[Cancel]");
  await app.type("text:Name", name);
  await app.press("text:Create");
  await app.waitFor(`text:Message ${name}`);
  await app.press("role:button[Back]");
  await app.waitFor(`role:button[${name}]`);
  app.dispose();
  const fresh = await open("./App.tsx", { recording: botCreation });
  await fresh.press(`role:button[${name}]`);
  await fresh.waitFor(`text:Message ${name}`);
});

test("mobile settings sections return to the list and workspace", async () => {
  const app = await open("./App.tsx", { recording: settings });
  await app.press("role:button[Account]");
  await app.press("text:Settings");
  await app.press("role:button[Organization]");
  await app.waitFor("text:Members");
  await app.back();
  await app.waitFor("role:button[Updates]");
  await app.back();
  await app.waitFor("role:button[Account]");
});

test("mobile bot details return to the conversation", async () => {
  const app = await open("./App.tsx", { recording: botDetails });
  await app.press("role:button[Writer]");
  await app.press("role:button[Writer details]");
  await app.waitFor("role:tab[Settings]");
  await app.press("role:button[Back]");
  await app.waitFor("text:Message Writer");
});

test("mobile sidebar search filters chats, handles no matches and opens Finance", async () => {
  const app = await open("./App.tsx", { recording: search });
  await app.press("role:button[Search]");
  await app.type("label:Search chats", "no-such-chat-verification");
  await app.waitFor("role:button[Writer]", { state: "gone" });
  await app.waitFor("role:button[Finance]", { state: "gone" });
  await app.clear("label:Search chats");
  await app.type("label:Search chats", "finance");
  await app.waitFor("role:button[Finance]");
  await app.press("role:button[Finance]");
  await app.waitFor("text:Message Finance");
});

test("mobile integrations install, remove and create a bot from a template", async () => {
  const app = await open("./App.tsx", { recording: integrations });
  const connected = Number(
    app
      .texts()
      .find((text) => text.endsWith(" apps connected"))
      ?.split(" ")[0],
  );
  await app.press("text:Connect apps");
  await app.press("role:button[Add Notion]");
  // The count changes once the add is saved.
  await app.waitFor(`text:${connected + 1} apps connected`);
  await app.press("id:close-integrations");
  await app.waitFor("id:integrations", { state: "gone" });
  await app.press("text:Connect apps");
  await app.press(`role:button[${connected + 1} connected]`);
  await app.press("role:button[Open Notion]");
  app.onDialog(() => "Remove");
  await app.press("role:button[Uninstall]");
  // The count changes once the removal is saved; on the web a Close pressed before then is not honored.
  await app.waitFor(`text:${connected} apps connected`);
  await app.press("id:close-integrations");
  await app.waitFor("id:integrations", { state: "gone" });
  await app.waitFor(`text:${connected} apps connected`);
  await app.press("text:Connect apps");
  await app.press("role:button[Templates]");
  await app.press("role:button[Productivity]");
  await app.press("role:button[Open Claude Proxy]");
  await app.waitFor("text:It becomes the bot's instructions.");
  await app.press("role:button[Create bot]");
  await app.waitFor("text:Message Claude Proxy");
});
