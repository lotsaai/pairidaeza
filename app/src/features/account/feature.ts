import { settingsHeaders, settingsSections } from "../settings";
import { layers, signedOutPages } from "../shell";
import { AccountSettingsHeader } from "./components/SettingsHeader";
import { InviteDialog, MobileAppDialog } from "./pages/AccountDialogs";
import { OrganizationSettings } from "./pages/Organization";
import { SignedOut } from "./pages/SignedOut";

settingsSections.add("account", [{ id: "organization", order: 90, label: "Organization", icon: "building-2", page: OrganizationSettings }]);
settingsHeaders.add("account", [AccountSettingsHeader]);
layers.add("account", [InviteDialog, MobileAppDialog]);
signedOutPages.add("account", [SignedOut]);
