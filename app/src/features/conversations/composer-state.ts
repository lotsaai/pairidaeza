// What a chat's screen keeps while the user looks elsewhere: unsent text, the message being replied to, which reply is "spoken".
import { batch, signal } from "nsh";
import { type Quote, quoteOfMessage, sendMessage, type ThreadMessage } from "./state";
import { spokenText } from "./transcript";

/** Each chat's unsent text. */
const drafts = signal<Record<string, string>>({});
export const draftOf = (chatId: string) => drafts()[chatId] ?? "";
export const setDraft = (chatId: string, text: string) => drafts.update((all) => ({ ...all, [chatId]: text }));

/** The message each chat's composer is replying to. */
const replies = signal<Record<string, Quote | undefined>>({});
export const replyOf = (chatId: string) => replies()[chatId];
export const setReply = (chatId: string, reply: Quote | undefined) => replies.update((all) => ({ ...all, [chatId]: reply }));

/** The file names each chat's composer will send with its next message. */
const attachments = signal<Record<string, string[]>>({});
export const attachmentsOf = (chatId: string) => attachments()[chatId] ?? [];
export const setAttachments = (chatId: string, names: string[]) => attachments.update((all) => ({ ...all, [chatId]: names }));

/** Sends the chat's draft with its attachments and quoted reply, then empties them: the message is in the transcript as "Sending…" from here on. */
export function sendDraft(chatId: string) {
  const text = [...attachmentsOf(chatId).map((name) => `📎 ${name}`), draftOf(chatId)].filter((s) => s.trim()).join("\n");
  if (!text) return;
  const reply = replyOf(chatId);
  batch(() => {
    setDraft(chatId, "");
    setReply(chatId, undefined);
    setAttachments(chatId, []);
  });
  void sendMessage(chatId, text, reply).catch(() => {});
}

/** Starts a reply to `message` in its chat's composer. */
export const replyTo = (chatId: string, message: ThreadMessage) => setReply(chatId, quoteOfMessage(message));

/** The reply being read aloud, or null. No audio plays: Speak only shows the state a voice would. */
export const speakingId = signal<string | null>(null);
let speakTimer: number | undefined;

/** Starts or stops reading a reply; a long one takes longer to finish. */
export function toggleSpeak(message: ThreadMessage) {
  clearTimeout(speakTimer);
  if (speakingId() === message.id) return speakingId.set(null);
  speakingId.set(message.id);
  speakTimer = setTimeout(() => speakingId.set(null), Math.min(8000, 1500 + spokenText(message).length * 25));
}
