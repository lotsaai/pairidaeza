import { platform } from "nsh";
import type { SettingsSection } from "../settings";
import { UpdatesSettings } from "./Updates";

/** The Updates page of settings: only the desktop app updates itself (rakazo SettingsOverlay.tsx:157). */
export const updatesSettings: SettingsSection = {
  id: "updates",
  order: 100,
  label: "Updates",
  icon: "cloud-download",
  available: () => platform.desktop,
  page: UpdatesSettings,
};
