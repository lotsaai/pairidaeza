import { host } from "nsh";
import { openAdminAt } from "../src/features/admin";
import "../App";

host.on<string>("open-address", (path) => openAdminAt(path));
