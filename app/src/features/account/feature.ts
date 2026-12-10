import type { SettingsSection } from "../settings";
import { AccountSettingsHeader } from "./components/SettingsHeader";
import { InviteDialog, MobileAppDialog } from "./pages/AccountDialogs";
import { OrganizationSettings } from "./pages/Organization";

export { SignedOut } from "./pages/SignedOut";

/** The Organization page of settings. */
export const accountSettings: SettingsSection = {
  id: "organization",
  order: 90,
  label: "Organization",
  icon: "building-2",
  page: OrganizationSettings,
};
/** What shows above the settings list on phones. */
export const accountSettingsHeaders = [AccountSettingsHeader];
/** The dialogs the account draws above the shell. */
export const accountLayers = [InviteDialog, MobileAppDialog];
