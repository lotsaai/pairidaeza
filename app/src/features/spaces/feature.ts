import { platform } from "nsh";
import { openSettings, type SettingsSection } from "../settings";
import { settingsSpaceId } from "./dialogs";
import { NewSpaceDialog } from "./NewSpace";
import { SpacesSettings, spacesSubpage } from "./pages/SpacesSettings";

/** The dialogs spaces draw above the shell. */
export const spacesLayers = [NewSpaceDialog];

/** The Spaces page of settings (settings-nav.ts:80-85); a space's own page opens from it. */
export const spacesSettings: SettingsSection = {
  id: "spaces",
  order: 65,
  label: "Spaces",
  icon: "layers",
  description: "Spaces keep work apart. Bots, chats, memory and computers never cross between them.",
  page: SpacesSettings,
  subpage: spacesSubpage,
};

/** Opens settings at space `id`'s page (the sidebar's Settings, and `?settings=spaces&space=`). */
export function openSpaceSettings(id: string) {
  settingsSpaceId.set(id);
  openSettings("spaces");
}

let addressRead = false;
/** In the browser, opens the settings its address names (`?settings=<section>`, with `&space=<id>` for a space's page), once per
 * page load. */
export function openSettingsFromAddress() {
  if (addressRead || platform.os !== "web") return;
  addressRead = true;
  const query = new URLSearchParams(globalThis.top?.location.search ?? "");
  const section = query.get("settings");
  if (!section) return;
  const space = query.get("space");
  if (section === "spaces" && space) openSpaceSettings(space);
  else openSettings(section);
}
