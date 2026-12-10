import type { SettingsSection } from "../settings";
import { UsageSettings } from "./pages/Usage";

/** The Usage page of settings. */
export const usageSettings: SettingsSection = {
  id: "usage",
  order: 80,
  label: "Usage",
  icon: "gauge",
  fullWidth: true,
  page: UsageSettings,
};
