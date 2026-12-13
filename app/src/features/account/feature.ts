import type { SettingsSection } from "../settings";
import { InviteDialog, MobileAppDialog } from "./pages/AccountDialogs";
import { OrganizationOptionsMenu, OrganizationSettings } from "./pages/Organization";

export { SignedOut } from "./pages/SignedOut";

/** The Organization page of settings. */
export const accountSettings: SettingsSection = {
  id: "organization",
  order: 60,
  label: "Organization",
  icon: "building-2",
  page: OrganizationSettings,
  headerAction: OrganizationOptionsMenu,
};
/** The dialogs the account draws above the shell. */
export const accountLayers = [InviteDialog, MobileAppDialog];
