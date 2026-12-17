import { signal } from "nsh";

export const newSpaceOpen = signal(false);
export const settingsSpaceId = signal<string | null>(null);
