// The shell: the Workspace row on wide windows, a navigation stack on phones; both render one navigation record (nav.ts)
// through the routes features define.
import { View } from "nsh";
import { NavPage, NavStack } from "nsh/base";
import { Workspace } from "pairidaeza/native";
import { Toaster } from "../../components/Toast";
import { defOf, homeDef, layers, mainRoute, nav, panel, type Route, sidebarCollapsed, sidebarPreview, wide } from "./nav";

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

export function Shell(props: { userId: string }) {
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
          onCollapsedChange={({ collapsed }) => sidebarCollapsed.set(collapsed)}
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
      <Each of={layers.items()}>{(draw) => draw()()}</Each>
      <Toaster />
    </View>
  );
}
