import type { SettingsSection } from "../settings";
import { GeneralSettings } from "./General";
import { LabsSettings } from "./Labs";

/** The General page of settings. */
export const preferencesSettings: SettingsSection = { id: "general", order: 10, label: "General", icon: "settings", page: GeneralSettings };

/** The Labs page of settings, after Usage (rakazo settings-nav.ts:109). rakazo hides it when its deployment turns every feature on for
 * everyone (`labsAvailable`, routes/shared.ts:63-67); this server turns none on, so every feature is the person's choice. */
export const labsSettings: SettingsSection = { id: "labs", order: 95, label: "Labs", icon: "flask-conical", page: LabsSettings };
