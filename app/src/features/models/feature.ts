import { settingsSections } from "../settings";
import { ModelsSettings } from "./pages/Models";

settingsSections.add("models", [
  {
    id: "models",
    order: 20,
    label: "Models",
    icon: "cpu",
    description: "Which LLMs your bots use.",
    closeLabel: "Close model settings",
    page: ModelsSettings,
  },
]);
