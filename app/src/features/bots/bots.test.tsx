import { type App, expect, test } from "nsh/test";
import conflict from "../../../testing/recordings/bots-conflict.recording.json";
import defaultNoDelete from "../../../testing/recordings/bots-default-no-delete.recording.json";
import durable from "../../../testing/recordings/bots-durable.recording.json";
import instructions from "../../../testing/recordings/bots-instructions.recording.json";
import { createBot, hold, open, openChat, release } from "../../../testing/test-app";

const wide = { width: 1280, height: 800 };
/** The app with answers a test can hold: the first key's save is held, so the rest of the typed text rides a second save, whatever the
 * keys' timing. */
const gated = "../../../testing/gated-app.tsx";

/** Opens the bot `name`'s details and unfolds its Settings, which start folded. */
async function openSettings(app: App, name: string) {
  await app.press(`role:button[${name} details]`);
  await app.press("id:bot-settings-advanced >> role:button[Settings]");
}

/** Types `text` into the open bot's instructions and waits until every save is answered. */
async function typeInstructions(app: App, text: string) {
  await hold(app);
  await app.type("label:Bot instructions", text);
  await release(app, "PUT");
  // The account menu says Saving… until every save is answered.
  await app.press("role:button[Account]");
  await app.waitFor("text:Saving…", { state: "gone" });
}

test("created bot survives a new session", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: durable });
  const name = "Durable";
  await createBot(app, name);
  const fresh = await open("../../../App.tsx", { ...wide, recording: durable });
  await fresh.waitFor(`role:button[${name}]`);
});

test("an edit made on another device shows the conflict and keeps the local draft", async () => {
  const other = await open(gated, { ...wide, recording: conflict });
  const name = "Contested";
  await openChat(other, name);
  const stale = await open("../../../App.tsx", { ...wide, recording: conflict });
  await openSettings(other, name);
  await typeInstructions(other, "Changed elsewhere");
  await openChat(stale, name);
  await openSettings(stale, name);
  await stale.type("label:Bot instructions", " Local draft");
  await stale.waitFor("Bot changed elsewhere. Reload to resolve the conflict; your edits remain here.");
  expect(stale.value("label:Bot instructions")).toContain("Local draft");
});

test("instruction edits persist on reload", async () => {
  const app = await open(gated, { ...wide, recording: instructions });
  const name = "Instructed";
  await openChat(app, name);
  await openSettings(app, name);
  await typeInstructions(app, "Persist this instruction");
  const fresh = await open("../../../App.tsx", { ...wide, recording: instructions });
  await openChat(fresh, name);
  await openSettings(fresh, name);
  await fresh.waitFor("text:Persist this instruction");
});

test("the default bot offers no Delete", async () => {
  const app = await open("../../../App.tsx", { ...wide, recording: defaultNoDelete });
  await app.rightClick("role:button[Assistant]");
  await app.waitFor("role:menuitem[Archive]");
  expect(app.shows("role:menuitem[Delete…]")).toBe(false);
});
