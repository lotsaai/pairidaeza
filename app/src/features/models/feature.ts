import type { SettingsSection } from "../settings";
import { ModelsSettings } from "./pages/Models";

export const modelsSettings: SettingsSection = {
  id: "models",
  order: 20,
  label: "Models",
  icon: "cpu",
  description: "Which LLMs your bots use.",
  closeLabel: "Close model settings",
  page: ModelsSettings,
  fullWidth: true,
};
