import type { SettingsSection } from "../settings";
import { GeneralSettings } from "./General";
import { LabsSettings } from "./Labs";

export const preferencesSettings: SettingsSection = { id: "general", order: 10, label: "General", icon: "settings", page: GeneralSettings };

export const labsSettings: SettingsSection = { id: "labs", order: 95, label: "Labs", icon: "flask-conical", page: LabsSettings };
