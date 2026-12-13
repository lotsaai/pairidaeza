// Test entries only. The app, with a way for a test to open it at an address as the browser does: the harness has no address bar.
import { host } from "nsh";
import { openAdminAt } from "../src/features/admin";
import "../App";

host.on<string>("open-address", (path) => openAdminAt(path));
