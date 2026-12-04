import { settingsSections } from "../settings";
import { UpdatesSettings } from "./Updates";

settingsSections.add("updates", [{ id: "updates", order: 100, label: "Updates", icon: "cloud-download", page: UpdatesSettings }]);
