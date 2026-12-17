import { host } from "nsh";
import { openSettings, setSettingsBusy } from "../src/features/settings";
import "../App";

host.on<string>("open-settings", (id) => openSettings(id));
host.on<boolean>("settings-busy", (busy) => setSettingsBusy(busy));
