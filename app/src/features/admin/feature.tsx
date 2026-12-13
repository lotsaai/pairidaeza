import { platform } from "nsh";
import { go, type RouteDefs } from "../shell";
import { AdminDefaultsPage, AdminPage } from "./Admin";

declare module "../shell/nav" {
  interface Routes {
    /** `/admin`: in the main column on wide windows, a page on phones. */
    admin: { name: "admin" };
    /** `/admin/defaults`. */
    adminDefaults: { name: "adminDefaults" };
  }
}

/** How the admin routes show. */
export const adminRoutes: RouteDefs = {
  admin: { title: () => "Admin", page: () => <AdminPage /> },
  adminDefaults: { title: () => "Server defaults", page: () => <AdminDefaultsPage /> },
};

/** Opens the admin page `path` names, as the reference reaches them only by their address (App.tsx:457-520); any other path
 * changes nothing. */
export function openAdminAt(path: string) {
  if (path === "/admin") go([{ name: "home" }, { name: "admin" }]);
  else if (path === "/admin/defaults") go([{ name: "home" }, { name: "admin" }, { name: "adminDefaults" }]);
}

let addressRead = false;
/** In the browser, opens the admin page its address names, once per page load. */
export function openAdminFromAddress() {
  if (addressRead || platform.os !== "web") return;
  addressRead = true;
  openAdminAt(globalThis.top?.location.pathname ?? "");
}
