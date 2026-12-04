import { settingsSections } from "../settings";
import { GeneralSettings } from "./General";

settingsSections.add("preferences", [{ id: "general", order: 10, label: "General", icon: "settings", page: GeneralSettings }]);
