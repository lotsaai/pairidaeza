// Navigation and surface state: one stack records what is open on every width; the wide layout derives from it.
// The shell knows no other feature: the app's entry composes each feature's routes (`Routes`, by declaration merging) and how
// they show (`RouteDef`), and `Root` hands them here.
import { type Accessor, computed, effect, type JSX, LayoutAnimation, reduceMotion, signal, untracked, windowSize } from "nsh";
import { createNavStack } from "nsh/base";
import { Kept } from "pairidaeza/native";
import { sessionUser } from "../../lib/auth";
import { keep, readKept, userKey } from "../../lib/persisted";

/** Every route by name. The shell's own is `home`, the first page; a feature adds its routes by declaration merging:
 * `declare module "…/shell/nav" { interface Routes { chat: { name: "chat"; id: string } } }`. */
export interface Routes {
  home: { name: "home" };
}
export type Route = Routes[keyof Routes];

/** How a route shows. */
export interface RouteDef<R extends Route> {
  /** Sits beside the main column on wide windows; a page on phones like every route. */
  panel?: boolean;
  /** Its page's title on phones. */
  title(route: R): string;
  /** Its page on phones; on wide windows its main column or panel, unless `wide` draws that. */
  page(route: R): JSX.Element;
  wide?(route: R): JSX.Element;
  /** Whether what it names still exists: a route that does not leaves the stack, with every route above it. */
  exists?(route: R): boolean;
  /** Escape pressed in its panel. */
  onEscape?(route: R): void;
}

/** The home route: the sidebar on wide windows, the first page on phones. */
export interface HomeDef extends RouteDef<Routes["home"]> {
  /** The main column on wide windows while the stack holds no route of its own for it. */
  main?(): Route | null;
}

export type RouteDefs = { home?: HomeDef } & { [K in Exclude<keyof Routes, "home">]?: RouteDef<Routes[K]> };

/** Every feature's routes, as the app's entry composed them. */
const routeDefs = signal<RouteDefs>({});

/** Takes the app's routes: `Root` calls it once, as it is made. */
export const useRouteDefs = (defs: RouteDefs) => routeDefs.set(defs);

/** How `route` shows. */
export const defOf = (route: Route): RouteDef<Route> | undefined =>
  (routeDefs() as Record<string, RouteDef<Route> | undefined>)[route.name];
/** The home route's definition. */
export const homeDef = () => routeDefs().home;

export const nav = createNavStack<Route>([{ name: "home" }]);

/** Wide windows show the sidebar, the main column and the panel side by side. */
export const wide = computed(() => windowSize().width >= 768);

export const topOf = (routes: readonly Route[]): Route | undefined => routes[routes.length - 1];
const isPanel = (route: Route | undefined) => route !== undefined && defOf(route)?.panel === true;
const withoutPanel = (routes: readonly Route[]) => (isPanel(topOf(routes)) ? routes.slice(0, -1) : routes);
const sameRoute = (a: Route | undefined, b: Route | undefined) => JSON.stringify(a) === JSON.stringify(b);
const isNamed = <K extends keyof Routes>(route: Route, name: K): route is Routes[K] => route.name === name;

/** The last route named `name` in `routes`. */
export function lastRoute<K extends keyof Routes>(routes: readonly Route[], name: K): Routes[K] | undefined {
  for (let i = routes.length - 1; i >= 0; i -= 1) {
    const route = routes[i];
    if (route && isNamed(route, name)) return route;
  }
  return undefined;
}

/** The stack's routes that still exist: the first one whose feature says it does not, and every route above it, are left out. */
export const liveRoutes = computed((): readonly Route[] => {
  const routes = nav.routes();
  const stale = routes.findIndex((route) => defOf(route)?.exists?.(route) === false);
  return stale === -1 ? routes : routes.slice(0, stale);
});

/** Keeps the stack to the routes that still exist, for as long as the calling component lives: one rule for every deletion, from
 * any device. */
export function useLiveRoutes() {
  effect(() => {
    const live = liveRoutes();
    untracked(() => {
      if (live.length !== nav.routes().length) nav.setRoutes([...live]);
    });
  });
}

/** Moves the stack to `next`: no change is no write; one route more or less on top is a push or a pop, so phones animate it; anything else replaces the stack. */
export function go(next: readonly Route[]) {
  const now = nav.routes();
  const last = topOf(next);
  if (next.length === now.length && next.every((route, i) => sameRoute(route, now[i]))) return;
  if (last && next.length === now.length + 1 && now.every((route, i) => sameRoute(route, next[i]))) nav.push(last);
  else if (next.length === now.length - 1 && next.every((route, i) => sameRoute(route, now[i]))) nav.pop();
  else nav.setRoutes([...next]);
}

/** What the wide layout's main column shows: the top route under the panel, or what the home route puts there. */
export const mainRoute = computed((): Route | null => {
  const top = topOf(withoutPanel(liveRoutes()));
  return top && top.name !== "home" ? top : (homeDef()?.main?.() ?? null);
});

/** The open panel: the top route when its feature shows it as one; else null. */
export const panel = computed((): Route | null => {
  const top = topOf(liveRoutes());
  return top && isPanel(top) ? top : null;
});

/** Animates the next layout change on wide windows: 200 ms for the sidebar folding, 150 ms for the panel. */
export function glide(ms: 150 | 200) {
  if (wide() && !reduceMotion()) LayoutAnimation.configureNext({ duration: ms, update: { type: "easeOut" } });
}

/** Shows `route` in the main column over what is there (a page on phones); an open panel closes. */
export function pushMain(route: Route) {
  const base = withoutPanel(nav.routes());
  go(sameRoute(topOf(base), route) ? base : [...base, route]);
}

/** Opens `route` in the panel (a page on phones), in place of the open one. */
export function openPanel(route: Route) {
  if (!panel()) glide(150);
  go([...withoutPanel(nav.routes()), route]);
}

/** Closes the panel (on phones, its page). */
export function closePanel() {
  const routes = nav.routes();
  if (!isPanel(topOf(routes))) return;
  glide(150);
  go(routes.slice(0, -1));
}

/** Leaves `route`: it goes, with every route above it. */
export function leave(route: Route) {
  const routes = nav.routes();
  const at = routes.findIndex((r) => sameRoute(r, route));
  if (at !== -1) go(routes.slice(0, at));
}

const SIDEBAR_COLLAPSED = "pairidaeza.sidebarCollapsed";
const collapsed = signal(false);
/** The sidebar folded to the 72pt rail on wide windows: the user's choice, kept per user (tracked where read). */
export const sidebarCollapsed = () => collapsed();
/** Folds or unfolds the sidebar, and keeps the choice for the signed-in user. */
export function setSidebarCollapsed(next: boolean) {
  collapsed.set(next);
  const user = sessionUser();
  if (user) keep(userKey(SIDEBAR_COLLAPSED, user.id), next);
}
/** Reads the signed-in user's choice. */
export async function loadSidebarCollapsed(userId: string) {
  collapsed.set((await readKept(userKey(SIDEBAR_COLLAPSED, userId), (text) => Kept.flag(text))) ?? false);
}
/** While the sidebar's edge is dragged: whether it shows as the rail, as `Workspace` reports it; null otherwise. */
export const sidebarPreview = signal<boolean | null>(null);
/** The sidebar shows as the rail: dragged there, or folded. Phones never show the rail. */
export const sidebarRail = computed(() => wide() && (sidebarPreview() ?? collapsed()));

/** A full-screen overlay a feature owns. */
export interface Overlay {
  readonly shown: Accessor<boolean>;
  open(): void;
  /** Closes it while it is the one open. */
  close(): void;
}

const openOverlay = signal<Overlay | null>(null);

/** A new overlay: one shows at a time, so opening one replaces another. */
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
