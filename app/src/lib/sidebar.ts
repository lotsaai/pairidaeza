// The user's chats and sections. The server keeps them per user (/api/v1/chats, /groups, /sections); the app reads them from the
// bootstrap and from `reloadChats`, and writes them through those endpoints, never through the fixture document.
import { effect, signal } from "nsh";
import { type Chat, ChatDecoder, type Section } from "pairidaeza/native";
import { bootstrapped, send } from "./api";
import { sessionUser } from "./auth";

/** Every chat, in the sidebar's order (tracked where read). */
export const chats = signal<Chat[]>([]);
/** Every section (tracked where read). */
export const sections = signal<Section[]>([]);

effect(() => {
  const loaded = bootstrapped();
  if (!loaded) return;
  chats.set(loaded.documents.workspace.state.chats);
  sections.set(loaded.documents.workspace.state.sections);
});
effect(() => {
  if (sessionUser() === null) {
    chats.set([]);
    sections.set([]);
  }
});

/** Takes the server's chats: after a bot is deleted, its own chat and the groups it dissolved are the server's to name. */
export async function reloadChats(): Promise<void> {
  const response = await send("/api/v1/chats", "GET");
  if (!response.ok) throw new Error(`Loading chats failed (HTTP ${response.status})`);
  chats.set(ChatDecoder.chats(await response.text()));
}
