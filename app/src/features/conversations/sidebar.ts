// What the sidebar remembers while it is on screen: its modes, search, folds and the drag in progress.
import { signal } from "nsh";
import { Kept } from "pairidaeza/native";
import { openChat } from "./navigation";
import { keep, readKept } from "../../lib/persisted";
import { chatById } from "./state";
import { setCurrentSpace } from "../spaces";
import { type ActivityFilters, emptyFilters } from "./sidebar-logic";

/** Activity replaces the chat list while on. */
export const activityMode = signal(false);
/** The search field is open (Activity also shows it while filters apply). */
export const searchOpen = signal(false);
/** The chat search text. */
export const query = signal("");
/** Activity's search text, status and dates. */
export const activityFilters = signal<ActivityFilters>(emptyFilters());
/** The filter fields under the search field. */
export const filtersExpanded = signal(false);

const SIDEBAR_FOLDS = "pairidaeza.sidebarFolds";
/** Group keys folded against their default (open, unless a header says otherwise); kept across launches. */
const folds = signal<string[]>([]);
/** Reads the folds kept on this device. */
export async function loadSidebarFolds(): Promise<void> {
  folds.set((await readKept(SIDEBAR_FOLDS, (text) => Kept.keys(text))) ?? []);
}
export const isOpen = (key: string, defaultOpen = true) => defaultOpen !== folds().includes(key);
export function toggle(key: string) {
  const keys = folds();
  const next = keys.includes(key) ? keys.filter((k) => k !== key) : [...keys, key];
  folds.set(next);
  keep(SIDEBAR_FOLDS, next);
}

/** The bot row being dragged, and the row or header it would land on. */
export const draggedId = signal<string | null>(null);
export const dropKey = signal<string | null>(null);
/** The chat row holding the keyboard focus. */
export const focusedRowId = signal<string | null>(null);

/** Opens a chat in its space, which becomes the current one. */
export function openSpaceChat(id: string) {
  const chat = chatById(id);
  if (chat) setCurrentSpace(chat.spaceId);
  openChat(id);
}
