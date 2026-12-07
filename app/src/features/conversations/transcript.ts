// What a chat's transcript draws, worked out from its messages when it is drawn and never stored: reactions folded under the
// message they answer, and a divider where a new stretch of time begins.
import type { MessageBlock, ThreadMessage } from "pairidaeza/native";

/** The emoji a reaction is made of. A reaction is a user message whose only block is one of them and which replies to its target. */
export const REACTIONS: readonly string[] = ["👍", "👎", "❤️", "😂", "🎉", "😮"];

/** How many of each emoji answer one message, in the order they first came. */
export type Reactions = Readonly<Record<string, number>>;

/** A day or time divider before the message `at`. Its id derives from that message's, so it keeps its place in the list. */
export interface DividerRow {
  readonly kind: "date";
  readonly id: string;
  /** When the stretch of time the divider opens began: the time of the message after it. */
  readonly at: string;
}

/** One message of the transcript, with the reactions it carries. */
export interface MessageRow {
  readonly kind: "message";
  readonly id: string;
  readonly message: ThreadMessage;
  readonly reactions: Reactions | undefined;
}

export type Row = DividerRow | MessageRow;

/** The emoji a message reacts with: a user message replying to another whose only block is one of `REACTIONS`. */
export function reactionOf(message: ThreadMessage): string | undefined {
  if (message.role !== "user" || !message.replyToMessageId || message.blocks.length !== 1) return undefined;
  const block = message.blocks[0];
  return block?.kind === "text" && REACTIONS.includes(block.text) ? block.text : undefined;
}

/**
 * The messages that are not reactions, and the reactions each of those carries. A reaction stays a message of its own when the message
 * it answers is not held (an older page may bring it), when that message is itself a reaction, or when an ask recorded it as the answer.
 */
export function foldReactions(messages: readonly ThreadMessage[]): {
  visible: ThreadMessage[];
  reactions: Map<string, Record<string, number>>;
} {
  const parents = new Map(messages.map((m) => [m.id, m]));
  const answers = new Set<string>();
  for (const message of messages) {
    for (const block of message.blocks) {
      if (block.kind === "ask" && block.status === "answered" && block.answerMessageId) answers.add(block.answerMessageId);
    }
  }
  const reactions = new Map<string, Record<string, number>>();
  const visible = messages.filter((message) => {
    if (answers.has(message.id)) return true;
    const emoji = reactionOf(message);
    const parentId = message.replyToMessageId;
    const parent = parentId ? parents.get(parentId) : undefined;
    if (!emoji || !parentId || !parent || (reactionOf(parent) !== undefined && !answers.has(parent.id)) || parentId === message.id)
      return true;
    const counts = reactions.get(parentId) ?? {};
    counts[emoji] = (counts[emoji] ?? 0) + 1;
    reactions.set(parentId, counts);
    return false;
  });
  return { visible, reactions };
}

/** Whether the block is drawn: tool steps and the provider's tool status only when the user asked to see tool activity. */
export const isDrawn = (block: MessageBlock, showTools: boolean): boolean =>
  block.kind === "steps" || (block.kind === "progress" && block.activity) ? showTools : true;

const MINUTE = 60_000;
const DAY = 86_400_000;

/** The calendar day of `date` in the viewer's zone, as a number that counts days. */
const dayNumber = (date: Date) => Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / DAY;

/** A divider opens the transcript, a new calendar day, and any gap of 15 minutes or more. */
export function needsDivider(current: string, previous: string | undefined): boolean {
  const date = new Date(current);
  if (Number.isNaN(date.getTime())) return false;
  if (previous === undefined) return true;
  const before = new Date(previous);
  return !Number.isNaN(before.getTime()) && (dayNumber(date) !== dayNumber(before) || date.getTime() - before.getTime() >= 15 * MINUTE);
}

/**
 * The rows of a transcript, oldest first: its messages (reactions folded under their parent) with a divider before each that
 * starts a new stretch of time. A message with nothing drawn, such as a reply made of tool steps while they are hidden, has no row.
 */
export function buildRows(messages: readonly ThreadMessage[], showTools: boolean): Row[] {
  const { visible, reactions } = foldReactions(messages);
  const rows: Row[] = [];
  let previous: string | undefined;
  for (const message of visible) {
    if (!message.blocks.some((block) => isDrawn(block, showTools))) continue;
    if (needsDivider(message.createdAt, previous)) rows.push({ kind: "date", id: `date:${message.id}`, at: message.createdAt });
    previous = message.createdAt;
    rows.push({ kind: "message", id: message.id, message, reactions: reactions.get(message.id) });
  }
  return rows;
}

/** The divider's words: Today, Yesterday or the weekday with the time, then the date. `now` is when it is drawn, so "Today" ages. */
export function dividerLabel(createdAt: string, locale: string, now: Date = new Date()): string {
  const date = new Date(createdAt);
  if (Number.isNaN(date.getTime())) return "";
  const daysAgo = dayNumber(now) - dayNumber(date);
  const time = date.toLocaleTimeString(locale, { hour: "numeric", minute: "2-digit" });
  if (daysAgo === 0) return `Today ${time}`;
  if (daysAgo === 1) return `Yesterday ${time}`;
  if (daysAgo > 1 && daysAgo < 7) return `${date.toLocaleDateString(locale, { weekday: "long" })} ${time}`;
  const year = date.getFullYear() === now.getFullYear() ? {} : { year: "numeric" as const };
  return date.toLocaleString(locale, { month: "short", day: "numeric", ...year, hour: "numeric", minute: "2-digit" });
}

/** The words a message says: its text blocks and questions, one paragraph each. What Copy puts on the clipboard. */
export const spokenText = (message: ThreadMessage): string =>
  message.blocks.flatMap((block) => (block.kind === "text" || block.kind === "ask" ? [block.text] : [])).join("\n\n");

/** Words as a quote shows them: markdown's marks dropped, on one line. */
export const quoteOf = (text: string): string =>
  text
    .replace(/[*_`>#]/gu, "")
    .replace(/\s+/gu, " ")
    .trim();
