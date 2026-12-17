import { signal } from "nsh";
import type { PanelTab } from "pairidaeza/native";

export type { PanelTab };

export const panelTab = signal<PanelTab>("settings");
export const panelRoutineId = signal<string | null>(null);
export const panelPageId = signal<string | null>(null);
export const panelModelFocus = signal(false);

export const newBotOpen = signal(false);
