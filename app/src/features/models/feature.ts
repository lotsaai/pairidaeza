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
  // The lists span the content area, not the 2xl column.
  fullWidth: true,
};
