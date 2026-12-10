import type { SearchSource } from "../search";
import { openSettings } from "./Settings";

/** The palette's way into settings. */
export const settingsSearch: SearchSource = {
  order: 1000,
  entries: () => [{ item: { id: "action:settings", label: "Settings", group: "Actions" }, choose: () => openSettings() }],
};
