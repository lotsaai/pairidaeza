// Where Integrations is: its stack of views, shared by the header and the pages.
import { effect, untracked } from "nsh";
import { createNavStack } from "nsh/base";
import { overlay } from "../../nav";
import { isConnected, type Preset, type SourceKind } from "./catalog";

export type Route =
  | { name: "browse" }
  | { name: "manage" }
  | { name: "templates" }
  | { name: "template"; slug: string }
  | { name: "connector"; id: string }
  | { name: "plugin"; source: string }
  | { name: "github" }
  | { name: "source"; kind: SourceKind; preset?: Preset }
  /** Browse MCP servers, searching `query` once on open. */
  | { name: "mcp"; query?: string };

export const stack = createNavStack<Route>([{ name: "browse" }]);
export const go = (route: Route) => stack.push(route);
export const top = () => stack.routes()[stack.routes().length - 1];
/** Your apps, one step from browse. */
export const showManage = () => stack.setRoutes([{ name: "browse" }, { name: "manage" }]);
export const close = () => {
  if (overlay() === "integrations") overlay.set(null);
};

// A connector's page leaves once its app is no longer connected (uninstalled, or its last account removed).
effect(() => {
  const route = top();
  if (route?.name === "connector" && !isConnected(route.id)) untracked(() => stack.pop());
});
