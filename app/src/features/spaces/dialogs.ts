// Which space dialog is open.
import { signal } from "nsh";

export const newSpaceOpen = signal(false);
/** The space whose settings are open, or null. */
export const spaceSettingsId = signal<string | null>(null);
