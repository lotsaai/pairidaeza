import { type Accessor, computed, effect, type JSX, LayoutAnimation, reduceMotion, signal, untracked, windowSize } from "nsh";
import { createNavStack } from "../../components/nav";
import { Kept } from "pairidaeza/native";
import { sessionUser } from "../../lib/auth";
import { keep, readKept, userKey } from "../../lib/persisted";

export interface Routes {
  home: { name: "home" };
}
export type Route = Routes[keyof Routes];

export interface RouteDef<R extends Route> {
  panel?: boolean;
  title(route: R): string;
  page(route: R): JSX.Element;
  wide?(route: R): JSX.Element;
  exists?(route: R): boolean;
  onEscape?(route: R): void;
}

export interface HomeDef extends RouteDef<Routes["home"]> {
  main?(): Route | null;
}

export type RouteDefs = { home?: HomeDef } & { [K in Exclude<keyof Routes, "home">]?: RouteDef<Routes[K]> };

// The app's routes, which its entry defines once before it mounts.
let routeDefs: RouteDefs = {};

export function defineRoutes(defs: RouteDefs): void {
  routeDefs = defs;
}

export const defOf = (route: Route): RouteDef<Route> | undefined => (routeDefs as Record<string, RouteDef<Route> | undefined>)[route.name];
export const homeDef = () => routeDefs.home;

export const nav = createNavStack<Route>([{ name: "home" }]);

export const wide = computed(() => windowSize().width >= 768);

export const topOf = (routes: readonly Route[]): Route | undefined => routes[routes.length - 1];
const isPanel = (route: Route | undefined) => route !== undefined && defOf(route)?.panel === true;
const withoutPanel = (routes: readonly Route[]) => (isPanel(topOf(routes)) ? routes.slice(0, -1) : routes);
const sameRoute = (a: Route | undefined, b: Route | undefined) => JSON.stringify(a) === JSON.stringify(b);
const isNamed = <K extends keyof Routes>(route: Route, name: K): route is Routes[K] => route.name === name;

export function lastRoute<K extends keyof Routes>(routes: readonly Route[], name: K): Routes[K] | undefined {
  for (let i = routes.length - 1; i >= 0; i -= 1) {
    const route = routes[i];
    if (route && isNamed(route, name)) return route;
  }
  return undefined;
}

export const liveRoutes = computed((): readonly Route[] => {
  const routes = nav.routes();
  const stale = routes.findIndex((route) => defOf(route)?.exists?.(route) === false);
  return stale === -1 ? routes : routes.slice(0, stale);
});

export function useLiveRoutes() {
  effect(() => {
    const live = liveRoutes();
    untracked(() => {
      if (live.length !== nav.routes().length) nav.setRoutes([...live]);
    });
  });
}

export function go(next: readonly Route[]) {
  const now = nav.routes();
  const last = topOf(next);
  if (next.length === now.length && next.every((route, i) => sameRoute(route, now[i]))) return;
  if (last && next.length === now.length + 1 && now.every((route, i) => sameRoute(route, next[i]))) nav.push(last);
  else if (next.length === now.length - 1 && next.every((route, i) => sameRoute(route, now[i]))) nav.pop();
  else nav.setRoutes([...next]);
}

export const mainRoute = computed((): Route | null => {
  const top = topOf(withoutPanel(liveRoutes()));
  return top && top.name !== "home" ? top : (homeDef()?.main?.() ?? null);
});

export const panel = computed((): Route | null => {
  const top = topOf(liveRoutes());
  return top && isPanel(top) ? top : null;
});

export function glide(ms: 150 | 200) {
  if (wide() && !reduceMotion()) LayoutAnimation.configureNext({ duration: ms, update: { type: "easeOut" } });
}

export function pushMain(route: Route) {
  const base = withoutPanel(nav.routes());
  go(sameRoute(topOf(base), route) ? base : [...base, route]);
}

export function openPanel(route: Route) {
  if (!panel()) glide(150);
  go([...withoutPanel(nav.routes()), route]);
}

export function closePanel() {
  const routes = nav.routes();
  if (!isPanel(topOf(routes))) return;
  glide(150);
  go(routes.slice(0, -1));
}

export function leave(route: Route) {
  const routes = nav.routes();
  const at = routes.findIndex((r) => sameRoute(r, route));
  if (at !== -1) go(routes.slice(0, at));
}

const SIDEBAR_COLLAPSED = "pairidaeza.sidebarCollapsed";
const collapsed = signal(false);
export const sidebarCollapsed = () => collapsed();
export function setSidebarCollapsed(next: boolean) {
  collapsed.set(next);
  const user = sessionUser();
  if (user) keep(userKey(SIDEBAR_COLLAPSED, user.id), next);
}
export async function loadSidebarCollapsed(userId: string) {
  collapsed.set((await readKept(userKey(SIDEBAR_COLLAPSED, userId), (text) => Kept.flag(text))) ?? false);
}
export const sidebarPreview = signal<boolean | null>(null);
export const sidebarRail = computed(() => wide() && (sidebarPreview() ?? collapsed()));

export interface Overlay {
  readonly shown: Accessor<boolean>;
  open(): void;
  close(): void;
}

const openOverlay = signal<Overlay | null>(null);

export function createOverlay(): Overlay {
  const overlay: Overlay = {
    shown: () => openOverlay() === overlay,
    open: () => openOverlay.set(overlay),
    close: () => {
      if (openOverlay() === overlay) openOverlay.set(null);
    },
  };
  return overlay;
}
