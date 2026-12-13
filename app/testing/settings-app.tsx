// Test entries only. The app, with a way for a test to open settings at a section as a deep link does, and to say a section's work
// is running as a section's page does.
import { host } from "nsh";
import { openSettings, setSettingsBusy } from "../src/features/settings";
import "../App";

host.on<string>("open-settings", (id) => openSettings(id));
host.on<boolean>("settings-busy", (busy) => setSettingsBusy(busy));
