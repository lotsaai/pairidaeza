import type { SettingsSection } from "../settings";
import { ComputerSettings } from "./pages/Computer";

/** The Computers page of settings. */
export const computerSettings: SettingsSection = { id: "computer", order: 70, label: "Computers", icon: "monitor", page: ComputerSettings };
