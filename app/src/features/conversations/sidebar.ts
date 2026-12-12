// What the sidebar remembers while it is on screen: its modes, search, folds and the drag in progress.
import { batch, signal } from "nsh";
import { Kept } from "pairidaeza/native";
import { openChat } from "./navigation";
import { keep, readKept } from "../../lib/persisted";
import { chatById } from "./state";
import { setCurrentSpace } from "../spaces";
import { type ActivityFilters, emptyFilters } from "./sidebar-logic";

const ACTIVITY_MODE = "pairidaeza.activityMode";
const mode = signal(false);
/** Activity replaces the chat list while on; kept across launches (tracked where read). */
export const activityMode = () => mode();
/** Reads whether Activity was on when the app last ran. */
export async function loadActivityMode(): Promise<void> {
  mode.set((await readKept(ACTIVITY_MODE, (text) => Kept.flag(text))) ?? false);
}
/** The search field is open (Activity also shows it while filters apply). */
export const searchOpen = signal(false);
/** The chat search text. */
export const query = signal("");
/** Activity's search text, status and dates. */
export const activityFilters = signal<ActivityFilters>(emptyFilters());
/** The filter fields under the search field. */
export const filtersExpanded = signal(false);

/** Turns Activity on or off; either way its search and filters start empty and the filter fields close. */
export function setActivityMode(on: boolean) {
  batch(() => {
    mode.set(on);
    activityFilters.set(emptyFilters());
    filtersExpanded.set(false);
    searchOpen.set(false);
  });
  keep(ACTIVITY_MODE, on);
}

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
