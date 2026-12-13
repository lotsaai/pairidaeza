import type { SettingsSection } from "../settings";
import { ModelsSettings } from "./pages/Models";

/** The Models page of settings. */
export const modelsSettings: SettingsSection = {
  id: "models",
  order: 20,
  label: "Models",
  icon: "cpu",
  description: "Which LLMs your bots use.",
  closeLabel: "Close model settings",
  page: ModelsSettings,
  // The reference's lists span the content area (operator's screenshot), not the 2xl column.
  fullWidth: true,
};
