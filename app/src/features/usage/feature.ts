import type { SettingsSection } from "../settings";
import { UsageSettings } from "./pages/Usage";

/** The Usage page of settings. */
export const usageSettings: SettingsSection = {
  id: "usage",
  order: 90,
  label: "Usage",
  icon: "gauge",
  fullWidth: true,
  page: UsageSettings,
};
