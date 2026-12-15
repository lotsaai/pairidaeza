// What the bot details panel and the New bot dialog show.
import { signal } from "nsh";
import type { PanelTab } from "pairidaeza/native";

export type { PanelTab };

/** The tab the bot details show. */
export const panelTab = signal<PanelTab>("settings");
/** The routine open in the panel's Routines tab, or null for the list. */
export const panelRoutineId = signal<string | null>(null);
/** The page open in the panel's Pages tab, or null for the list. */
export const panelPageId = signal<string | null>(null);
/** A model deep link waits here until the Settings tab opens its Settings section and focuses the model row. */
export const panelModelFocus = signal(false);

export const newBotOpen = signal(false);
