// Test entries only. The app, with a way for a test to fill a chat through the real API: the chat is named by its title and takes one
// message per request, as a person's sends do. The last request, a read of the newest message, tells the test that every send was answered.
import { host } from "nsh";
import { send } from "../src/lib/auth";
import { newId } from "../src/lib/id";
import { chats } from "../src/lib/sidebar";
import "../App";

host.on<{ title: string; count: number; label: string }>("seed", async ({ title, count, label }) => {
  const chat = chats().find((c) => c.title === title);
  if (!chat) throw new Error(`No chat is titled ${title}`);
  const path = `/api/v1/chats/${encodeURIComponent(chat.id)}/messages`;
  for (let n = 1; n <= count; n += 1) {
    const response = await send(path, "POST", { id: newId(), blocks: [{ kind: "text", text: `${label} ${String(n).padStart(3, "0")}` }] });
    if (!response.ok) throw new Error(`Seeding failed (HTTP ${response.status})`);
  }
  await send(`${path}?limit=1`, "GET");
});
