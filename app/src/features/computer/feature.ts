import { settingsSections } from "../settings";
import { ComputerSettings } from "./pages/Computer";

settingsSections.add("computer", [{ id: "computer", order: 70, label: "Computers", icon: "monitor", page: ComputerSettings }]);
