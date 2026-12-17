import { batch, signal } from "nsh";
import { Kept } from "pairidaeza/native";
import { openChat } from "./navigation";
import { keep, readKept } from "../../lib/persisted";
import { chatById } from "./state";
import { setCurrentSpace } from "../spaces";
import { type ActivityFilters, emptyFilters } from "./sidebar-logic";

const ACTIVITY_MODE = "pairidaeza.activityMode";
const mode = signal(false);
export const activityMode = () => mode();
export async function loadActivityMode(): Promise<void> {
  mode.set((await readKept(ACTIVITY_MODE, (text) => Kept.flag(text))) ?? false);
}
export const searchOpen = signal(false);
export const query = signal("");
export const activityFilters = signal<ActivityFilters>(emptyFilters());
export const filtersExpanded = signal(false);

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
const folds = signal<string[]>([]);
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

export const draggedId = signal<string | null>(null);
export const dropKey = signal<string | null>(null);
export const focusedRowId = signal<string | null>(null);

export function openSpaceChat(id: string) {
  const chat = chatById(id);
  if (chat) setCurrentSpace(chat.spaceId);
  openChat(id);
}
