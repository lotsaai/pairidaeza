import { searchSources } from "../search";
import { layers } from "../shell";
import { openSettings, SettingsModal } from "./Settings";

layers.add("settings", [SettingsModal]);
searchSources.add("settings", [
  { order: 1000, entries: () => [{ item: { id: "action:settings", label: "Settings", group: "Actions" }, choose: () => openSettings() }] },
]);
