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
