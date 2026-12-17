import type { SettingsSection } from "../settings";
import { ComputerSettings } from "./pages/Computer";
import { computerSettingsEnabled, devices, devicesReadFailed, phones, showComputerSetup } from "./state";

export const computerSettings: SettingsSection = {
  id: "computer",
  order: 50,
  label: "Computers",
  icon: "monitor",
  available: () => computerSettingsEnabled() || showComputerSetup() || devices().length > 0 || phones().length > 0 || devicesReadFailed(),
  page: ComputerSettings,
};
