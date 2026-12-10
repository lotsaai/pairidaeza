import type { SettingsSection } from "../settings";
import { GeneralSettings } from "./General";

/** The General page of settings. */
export const preferencesSettings: SettingsSection = { id: "general", order: 10, label: "General", icon: "settings", page: GeneralSettings };
