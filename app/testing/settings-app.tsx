// The app with answers the test can hold (answer-gate.ts), and a host message that opens a settings section.
import { host } from "nsh";
import { openSettings } from "../src/features/settings";
import "./answer-gate";
import "../App";

host.on<string>("open-settings", (id) => openSettings(id));
