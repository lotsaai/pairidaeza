// Which space dialog or settings page is open.
import { signal } from "nsh";

export const newSpaceOpen = signal(false);
/** The space whose page Settings > Spaces shows, or null for the list. */
export const settingsSpaceId = signal<string | null>(null);
