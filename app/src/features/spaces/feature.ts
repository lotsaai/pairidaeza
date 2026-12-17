import { platform } from "nsh";
import { openSettings, type SettingsSection } from "../settings";
import { settingsSpaceId } from "./dialogs";
import { NewSpaceDialog } from "./NewSpace";
import { SpacesSettings, spacesSubpage } from "./pages/SpacesSettings";

export const spacesLayers = [NewSpaceDialog];

export const spacesSettings: SettingsSection = {
  id: "spaces",
  order: 65,
  label: "Spaces",
  icon: "layers",
  description: "Spaces keep work apart. Bots, chats, memory and computers never cross between them.",
  page: SpacesSettings,
  subpage: spacesSubpage,
};

export function openSpaceSettings(id: string) {
  settingsSpaceId.set(id);
  openSettings("spaces");
}

let addressRead = false;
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
