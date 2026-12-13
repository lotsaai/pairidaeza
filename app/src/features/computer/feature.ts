import type { SettingsSection } from "../settings";
import { ComputerSettings } from "./pages/Computer";
import { computerSettingsEnabled, devices, devicesReadFailed, phones, showComputerSetup } from "./state";

/** The Computers page of settings: offered with computer settings on, or anything to show (rakazo SettingsOverlay.tsx:146-156,
 * settings-nav.ts:70-79). No desktop app here grants phone access, so it is never "Computers & phones". */
export const computerSettings: SettingsSection = {
  id: "computer",
  order: 50,
  label: "Computers",
  icon: "monitor",
  available: () => computerSettingsEnabled() || showComputerSetup() || devices().length > 0 || phones().length > 0 || devicesReadFailed(),
  page: ComputerSettings,
};
