import { type JSX, View } from "nsh";
import { NavPage, NavStack } from "../../components/nav";
import { Workspace } from "pairidaeza/native";
import { Toaster } from "../../components/Toast";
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

function WideView(props: { route: Route }) {
  const def = defOf(props.route);
  return def?.wide?.(props.route) ?? def?.page(props.route);
}

function Slot(props: { route: Route | null }) {
  return (
    <Each of={props.route ? [props.route] : []} key={(route) => JSON.stringify(route)}>
      {(route) => <WideView route={route()} />}
    </Each>
  );
}

export function Shell(props: { userId: string; layers: readonly (() => JSX.Element)[] }) {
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
          userId={props.userId}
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
