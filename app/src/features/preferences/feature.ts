import type { SettingsSection } from "../settings";
import { GeneralSettings } from "./General";
import { LabsSettings } from "./Labs";

/** The General page of settings. */
export const preferencesSettings: SettingsSection = { id: "general", order: 10, label: "General", icon: "settings", page: GeneralSettings };

/** The Labs page of settings, after Usage. This server turns no feature on for everyone, so every feature is the person's choice. */
export const labsSettings: SettingsSection = { id: "labs", order: 95, label: "Labs", icon: "flask-conical", page: LabsSettings };
