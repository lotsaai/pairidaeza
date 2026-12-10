import type { SettingsSection } from "../settings";
import { VaultSettings } from "./pages/Vault";

/** The Vault page of settings. */
export const vaultSettings: SettingsSection = {
  id: "vault",
  order: 40,
  label: "Vault",
  icon: "key-round",
  description: "Logins and keys your bots can use.",
  page: VaultSettings,
};
