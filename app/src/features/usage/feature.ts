import { settingsSections } from "../settings";
import { UsageSettings } from "./pages/Usage";

settingsSections.add("usage", [{ id: "usage", order: 80, label: "Usage", icon: "gauge", fullWidth: true, page: UsageSettings }]);
