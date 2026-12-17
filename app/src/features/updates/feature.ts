import { platform } from "nsh";
import type { SettingsSection } from "../settings";
import { UpdatesSettings } from "./Updates";

export const updatesSettings: SettingsSection = {
  id: "updates",
  order: 100,
  label: "Updates",
  icon: "cloud-download",
  available: () => platform.desktop,
  page: UpdatesSettings,
};
