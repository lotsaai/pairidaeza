import type { SettingsSection } from "../settings";
import { UpdatesSettings } from "./Updates";

/** The Updates page of settings. */
export const updatesSettings: SettingsSection = {
  id: "updates",
  order: 100,
  label: "Updates",
  icon: "cloud-download",
  page: UpdatesSettings,
};
