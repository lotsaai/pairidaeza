// The shell: the Workspace row on wide windows, a navigation stack on phones; both render one navigation record (nav.ts)
// through the routes features define.
import { type JSX, View } from "nsh";
import { NavPage, NavStack } from "nsh/base";
import { type Bootstrap, Workspace } from "pairidaeza/native";
import { Toaster } from "../../components/Toast";
import { useSidebar } from "../../lib/sidebar";
import { useOrganizations } from "../account";
import { useBots } from "../bots";
import { useModelSetup } from "../models";
import { useSpaces } from "../spaces";
import {
  defOf,
  homeDef,
  mainRoute,
  nav,
  panel,
  type Route,
  setSidebarCollapsed,
  sidebarCollapsed,
  sidebarPreview,
  useLiveRoutes,
  wide,
} from "./nav";

/** A route as wide windows show it: in the main column or the panel. */
function WideView(props: { route: Route }) {
  const def = defOf(props.route);
  return def?.wide?.(props.route) ?? def?.page(props.route);
}

/** One slot of the wide row: rebuilt when its route changes, so each route starts fresh. */
function Slot(props: { route: Route | null }) {
  return (
    <Each of={props.route ? [props.route] : []} key={(route) => JSON.stringify(route)}>
      {(route) => <WideView route={route()} />}
    </Each>
  );
}

/** The signed-in window. `layers` are the dialogs and overlays the features draw above it, bottom first. */
export function Shell(props: { bootstrap: Bootstrap; layers: readonly (() => JSX.Element)[] }) {
  useOrganizations(props.bootstrap);
  useSpaces(props.bootstrap);
  useModelSetup();
  useSidebar(props.bootstrap);
  useBots(props.bootstrap);
  useLiveRoutes();
  return (
    <View class="flex-1 bg-background">
      <If
        when={wide()}
        else={
          <View class="flex-1 pt-[env(safe-area-inset-top)]">
            <NavStack state={nav} class="flex-1">
              {(route) => (
                <NavPage title={defOf(route)?.title(route) ?? ""} headerVisible={false}>
                  {defOf(route)?.page(route)}
                </NavPage>
              )}
            </NavStack>
          </View>
        }
      >
        <Workspace
          class="flex-1 pt-[env(safe-area-inset-top)]"
          userId={props.bootstrap.user.id}
          collapsed={sidebarCollapsed()}
          panelOpen={panel() !== null}
          onCollapsedChange={({ collapsed }) => setSidebarCollapsed(collapsed)}
          onPreviewChange={({ collapsed }) => sidebarPreview.set(collapsed)}
          onPreviewEnd={() => sidebarPreview.set(null)}
          onPanelEscape={() => {
            const open = panel();
            if (open) defOf(open)?.onEscape?.(open);
          }}
          sidebar={homeDef()?.page({ name: "home" })}
          panel={<Slot route={panel()} />}
        >
          <Slot route={mainRoute()} />
        </Workspace>
      </If>
      <Each of={[...props.layers]}>{(draw) => draw()()}</Each>
      <Toaster />
    </View>
  );
}
