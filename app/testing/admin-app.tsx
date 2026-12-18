// The admin page with answers the test can hold (answer-gate.ts).
import "./answer-gate";
import "../App";
import { host } from "nsh";
import { openAdminAt } from "../src/features/admin";

host.on<string>("open-address", (path) => openAdminAt(path));
