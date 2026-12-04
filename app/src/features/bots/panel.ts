// What the bot details panel and the New bot dialog show, and what follows their confirmed operations.
import { signal } from "nsh";
import type { PanelTab } from "pairidaeza/native";
import { onConfirmed } from "../../lib/ops";
import type { Routine } from "./state";

export type { PanelTab };

/** The tab the bot details show. */
export const panelTab = signal<PanelTab>("settings");
/** The routine open in the panel's Routines tab, or null for the list. */
export const panelRoutineId = signal<string | null>(null);
/** The page open in the panel's Pages tab, or null for the list. */
export const panelPageId = signal<string | null>(null);

export const newBotOpen = signal(false);

onConfirmed("bots", "bot.create", () => newBotOpen.set(false));
onConfirmed<Routine>("bots", "routine.add", (routine) => panelRoutineId.set(routine.id));
