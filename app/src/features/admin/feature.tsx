import { platform } from "nsh";
import { go, type RouteDefs } from "../shell";
import { AdminDefaultsPage, AdminPage } from "./Admin";

declare module "../shell/nav" {
  interface Routes {
    admin: { name: "admin" };
    adminDefaults: { name: "adminDefaults" };
  }
}

export const adminRoutes: RouteDefs = {
  admin: { title: () => "Admin", page: () => <AdminPage /> },
  adminDefaults: { title: () => "Server defaults", page: () => <AdminDefaultsPage /> },
};

export function openAdminAt(path: string) {
  if (path === "/admin") go([{ name: "home" }, { name: "admin" }]);
  else if (path === "/admin/defaults") go([{ name: "home" }, { name: "admin" }, { name: "adminDefaults" }]);
}

let addressRead = false;
export function openAdminFromAddress() {
  if (addressRead || platform.os !== "web") return;
  addressRead = true;
  openAdminAt(globalThis.top?.location.pathname ?? "");
}
