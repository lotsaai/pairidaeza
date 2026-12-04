# Shell refactor plan

Status: ready for an executing agent. Execute the tasks in order. Check a box only when its evidence exists (a command's output, a log line, a screenshot). Line references were taken on 2026-11-27; re-read each file before editing it.

This plan is the complete specification. Do not consult other projects. Never ask the user a question this plan answers. If the code disagrees with a line reference, follow the code and the intent stated here.

## Requirements

1. The wide layout is a classic three-column flex row: the sidebar, the chat column (`flex-1`, minimum width 0), and one panel slot whose content one value picks.
2. Each fact has exactly one owner, held in a signal. Everything else derives from it or reads it, so a change reaches every reader without extra code. Opening a chat is one navigation write. No action repairs copies of state.
3. The static layout frame is a Rust component, `Workspace`, in `crates/app`. TSX keeps navigation, composition and every runtime dynamic part.
4. Every problem in "Problems to address" is fixed by the task named there.
5. Phones (windows narrower than 768pt) keep the native navigation stack.
6. `mise check` clean, `mise format` clean (each step read), `mise run --force test` passes, and the rendered result is inspected.

## Rules for the executor

- Track progress in `TODO.md` at the repository root (a Tern board): one card per task, each naming this file and its task heading. Resume the card under `## Doing`; with none there, take the first card under `## Todo` and move its line under `## Doing`. When every box of that task is checked, move the line under `## Done` and change `- [ ]` to `- [x]`. Edit the file directly; the board reloads it.
- Follow `AGENTS.md` (repository root): no `allow` attributes; no `unwrap`, `expect`, `panic!`, indexing or unchecked arithmetic in production Rust; no `pub mod`; doc comments on every public item; tests only inside `#[cfg(test)] mod tests`; no banned vocabulary.
- Before any UI edit, read in full: skill `nsh` with every file under its `references/` (including `tsx.md`, `mixed.md`, `coding-guides.md`, `rust-ui.md`), and skill `nsh-design-guides` with `references/design-guides.md`. Exact TSX APIs live in `.nsh/types/nsh/*.d.ts`. Exact Rust APIs live in the NSH 0.7.2 sources: `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nsh-core-0.7.2/src` (`CORE` below) and `.../nsh-base-0.7.2/src` (`BASE` below). Never edit `.nsh/`.
- Code exploration in this repository: codebase-memory commands through bash (`search_graph`, `get_code_snippet`, `trace_path`, `search_code`; project `home-ivan-github-lotsaai-pairidaeza`; run `<command> --help` once first). Read whole files with the `read` tool. Do not use grep, jj or git to explore code when these answer the question.
- Run bash commands bare: never pipe, filter or redirect their output.
- Environment problems (a missing tool, a mise task asking for a secret, a display the desktop suite cannot open): stop and report to the user. Never work around them.
- Run no checks between edits of a task group. Run each checkpoint once, where this plan says.
- Do not commit or push unless the user asks.

## Layout specification

### Sidebar

- Rail width 72. Default width 316. Range 240 to `max(240, min(480, window - 320))`. Each user keeps their own width.
- Dragging the edge: the shown width follows the pointer; the rail (72) shows while the dragged width is below 144 when the drag started unfolded, or below 176 when it started on the rail (snap point 160, band ±16, so the mode does not flicker while the pointer hovers near the snap point). Widths between 72 and 240 never show. Releasing below 160 folds; releasing elsewhere unfolds at the clamped width and saves it.
- A press on the edge that moves less than 4pt folds or unfolds.
- Keys on the focused edge: Right +32, Left −32. A step left that lands below 240 folds; a step right from below 160 opens at 240. Home folds, End widens to the maximum, Enter and Space fold or unfold.
- Accessibility: label "Resize bots sidebar", adjustable, value = shown width (minimum 72, maximum = current maximum); increment = Right, decrement = Left.
- The edge is an 8pt band centered on the sidebar's trailing border. Hover, press and keyboard focus fill it with the sidebar border color at once.

### Panel

- Default width 384, kept across launches. Range 320 to `max(320, min(1000, window - sidebar - 320))`, where `sidebar` is the sidebar's shown width (72 when folded).
- Beside the chat while `window - sidebar >= 640`; over the chat, anchored to the trailing edge, otherwise.
- When less than 48pt of the chat stays visible (`panel open && over the chat && (window - sidebar) - panel width < 48`), the chat column ignores the pointer and is hidden from screen readers, and focus moves into the panel, so Tab never lands on controls the user cannot see.
- The panel's edge exists only while the panel sits beside the chat: an 8pt band inside the panel's leading border. Keys on it: Left +32, Right −32, Home sets 320, End sets the maximum. Label "Resize panel"; increment = Left, decrement = Right. Hover, press and focus fill it with the border color.
- Escape inside the panel closes it only on the bot details' Settings tab; focus returns to the chat header's details button. Other tabs and New group keep the panel open, because they may hold unsaved input.
- Each chat keeps its own panel: switching chats shows the panel that chat was last shown with, closed unless it was left open there. Routines, Pages and Computer reopen on Settings; a routine left open in Routines reopens while it exists. New group is never kept.

### Motion

| Change | Motion | Reduced motion |
| --- | --- | --- |
| Sidebar folds or unfolds (fold button, edge press, keys) | width glides 200ms ease-out | instant |
| Sidebar edge dragged | follows the pointer 1:1; the rail swaps in at once | same |
| Panel opens or closes | width glides 150ms ease-out | instant |
| Panel edge dragged | follows the pointer 1:1 | same |
| Panel edge keys | width glides 150ms ease-out | instant |
| Window resize moves the panel between beside and over | none | none |
| Edge hover, press, focus | fill at once | same |

## Problems to address

1. **Two navigation models across two trees.** `<If when={wide()}>` swaps the phone `NavStack` for the wide row (`app/App.tsx:34-98`), and the trees read different state: wide reads `selectedChatId`, `mainView`, `panelBotId`; phones read `nav` routes (`app/src/app/nav.ts:18`, `:27`, `:70`, `:15`). Crossing 768pt shows a different place. Fixed by Task 1 (one record both trees read). The tree swap itself stays: phones use the native stack, wide windows the row.
2. **Every action checks `wide()` and writes one model** (`app/src/app/nav.ts:35`, `:37`, `:42`, `:83`, `:117`). Close bot details with the system back on a phone and `panelBotId` stays set. Task 1.
3. **The right column is not one slot.** Bot details and New group each have a side panel, a sheet and a phone page with separate state (`BotPanel.tsx:312-337`, `NewGroup.tsx:103-125`, `app/App.tsx:95-96`, `:99`, `:106`). `openBotDetails` never clears `newGroupOpen` (`app/src/app/nav.ts:78-84`), so both panels show and the chat can shrink below 320. Tasks 1 and 4.
4. **Width calculations live in `app/src/app/nav.ts` and depend on each other** (`app/src/app/nav.ts:137-173`). Task 5 moves them into `Workspace`; Task 2 deletes them.
5. **Resizing is hand-built** with `PanResponder` writing a signal per move (`app/src/features/conversations/resize.tsx`, `app/pages/PanelResize.tsx`). The handles claim `role="adjustable"` with no adjust actions. No snap band, press toggle or keyboard. Task 5.
6. **Window width stands in for touch versus mouse** (`app/src/features/conversations/components/message.tsx:28`, `:37-40`, `:102`): a touch tablet at 768pt or wider gets 28pt buttons and hover-only Reply, React and More. Task 8.
7. **One-item `<Each of={[x]}>` rebuilds inside `List` cells**: chat messages (`ChatView.tsx:61`) and roster rows (`app/src/app/roster.tsx:356`). Rows snapshot their item (`message.tsx:221-222`, roster `:358`) and keep row-local signals (`message.tsx:98-101`). The page-level wrappers in `app/App.tsx:87`, `Settings.tsx:314` and `Integrations.tsx:213` remount a whole page when its identity changes on purpose and stay. Task 9.
8. **Opening a chat rewrites `chats` even when nothing changes** (`markOpened`, `app/src/*/state.ts:314-321`, through `patchChat` `:304-306`), so every open recomputes every sidebar group. Task 10.
9. **Copied state breaks on delete.** `confirmDelete` calls `reselect`, which repairs only `selectedChatId` (`app/src/features/conversations/pages/chatActions.tsx:20-22`, `:77-78`); `panelBotId` keeps the deleted id and `BotPanelSide` shows an empty panel. `deleteSpace` never touches the selection; the only repair is `app/App.tsx:31`, once at mount. Task 1 (one rule for every deletion).
10. **Overlays are three booleans** (`settingsOpen`, `integrationsOpen`, `skillsOpen`, `app/src/app/nav.ts:102`, `:123`, `:122`). Task 3.
11. **The 1180 breakpoint and the inspector sheets** (`roomy`, `app/src/app/nav.ts:24`; sheets `BotPanel.tsx:325-337`, `NewGroup.tsx:114-128`) replace the panel's beside/over rule. Tasks 4 and 5.
12. **The panel follows the user across chats** (`app/src/app/nav.ts:33-35`), so chats open with a panel the user never opened there. Task 1.
13. **`wide()` decides navigation, panel placement and touch affordances** (33 call sites, plus 4 `roomy()`). After this plan, navigation reads the stack, panel placement is the frame's rule, touch reads `platform.desktop`; the remaining `wide()` reads are styling. Task 7 lists them.
14. **Template leftovers.** `Badge`, `Format` and `Counter` in `crates/app/src/lib.rs:15-17`, `:21-99` are unused; TSX imports only `NativeAuth` (`app/src/lib/auth.ts:2`). Task 5.

## Target design

### One navigation record

`nav` (a `createNavStack<Route>`) is the only record of what is open, on every width. Phones render it as pages. The wide layout derives from it:

| Value | Kind | Definition |
| --- | --- | --- |
| `nav` | signal (stack) | routes `chats`, `chat{id}`, `bot{id}`, `new-group`, `artifacts`; `chats` is always first |
| `openChatId()` | derived | the last `chat` route's id; the first listed chat when there is none |
| `mainView()` | derived | `"artifacts"` when the top route under any panel route is `artifacts`, else `"chat"` |
| `panel()` | derived | the top route when it is `bot` or `new-group`, else null |
| `panelTab`, `panelRoutineId`, `panelPageId` | signals | the bot details' view: tab, routine and page open in it |
| `chatPanels` | signal, per user, persisted | the panel each chat was last shown with; written when the open chat's panel changes, read only when a chat opens |
| `overlay` | signal | `"settings"`, `"integrations"`, `"skills"` or null |
| `sidebarCollapsed` | signal, per user, persisted | the user's fold choice |
| `sidebarPreview` | signal | the rail state `Workspace` reports during an edge drag; null otherwise |
| `sidebarRail()` | derived | `wide() && (sidebarPreview() ?? sidebarCollapsed())` |

Deleting a chat, a bot or a space needs no call: one effect drops every route that names a chat or bot that no longer exists, with every route above it.

### Frame

`Workspace` (Rust, `crates/app/src/workspace.rs`) owns the sidebar width, the rail snap, the panel width, the beside/over rule, the covered-chat rule and both edges. TSX owns `sidebarCollapsed` and the panel's presence (the stack) and passes them as props; `Workspace` asks for fold changes through events. No TSX code reads a Rust-owned width (`mixed.md`: a Rust value read in JSX never updates).

### Persistence keys

| Key | Owner | Value | Change |
| --- | --- | --- | --- |
| `pairidaeza.sidebarWidth:<user id>` | `Workspace` | width as an integer string | was `pairidaeza.sidebarWidth` (TSX, not per user); the old key is no longer read |
| `pairidaeza.panelWidth` | `Workspace` | width as an integer string | owner moves from TSX to Rust; same key and format |
| `pairidaeza.sidebarCollapsed:<user id>` | `app/src/app/nav.ts` | JSON boolean | was `pairidaeza.sidebarCollapsed`, not per user |
| `pairidaeza.chatPanels:<user id>` | `app/src/app/nav.ts` | JSON object, chat id to kept panel or null | new |

## Tasks

### Task 0: Preflight

- [ ] Read the skills and references named in "Rules for the executor", in full.
- [ ] Read the sources you will edit, whole: `app/src/app/nav.ts`, `app/App.tsx`, `app/src/*/state.ts` (the parts named below), `app/src/features/bots/pages/BotPanel.tsx`, `app/src/features/conversations/pages/NewGroup.tsx`, `app/pages/PanelResize.tsx`, `app/src/features/conversations/resize.tsx`, `app/src/app/ChatList.tsx`, `app/src/features/conversations/pages/ChatView.tsx`, `app/src/features/conversations/components/message.tsx`, `app/src/app/roster.tsx`, `app/src/features/conversations/pages/chatActions.tsx`, `app/src/features/artifacts/Artifacts.tsx`, `app/src/app/Settings.tsx`, `app/src/features/integrations/pages/Integrations.tsx`, `app/src/features/skills/Skills.tsx`, `app/src/features/account/pages/AccountMenu.tsx`, `app/src/app/Search.tsx`, `app/src/features/integrations/route.ts`, `app/src/features/integrations/pages/templates.tsx`, `app/src/features/integrations/pages/plugin.tsx`, `crates/app/src/lib.rs`.
- [ ] Run `mise check` once and record its result as the baseline. A failure here is pre-existing: report it, do not fix it.

### Task 1: One navigation record (`app/src/app/nav.ts`)

Rewrite `app/src/app/nav.ts` so it holds exactly the following, in this order. Keep the existing items this list marks "unchanged" byte for byte.

1. File comment: `// Navigation and surface state: one stack records what is open on every width; the wide layout derives from it.`
2. Imports: from `"nsh"`: `batch, effect, LayoutAnimation, reduceMotion, type Signal, signal, Storage, untracked, windowSize`; from `"nsh/base"`: `createNavStack`; from `"./auth"`: `sessionUser`; from `"./store"`: `allBots, allChats, botById, botsOfChat, chatById, listedChats, markOpened, routineById`.
3. Types and the stack:

```ts
export type PanelTab = "settings" | "routines" | "pages" | "computer";

export type Route =
  | { name: "chats" }
  | { name: "chat"; id: string }
  | { name: "bot"; id: string }
  | { name: "new-group" }
  | { name: "artifacts" };

/** A route the panel shows on wide windows and a page shows on phones. */
export type PanelRoute = Extract<Route, { name: "bot" | "new-group" }>;

export const nav = createNavStack<Route>([{ name: "chats" }]);

/** Wide windows show the sidebar, the chat and the panel side by side. */
export const wide = () => windowSize().width >= 768;
```

4. Route helpers (module-private) and `go`:

```ts
const topOf = (routes: Route[]): Route | undefined => routes[routes.length - 1];
const isPanel = (route: Route | undefined): route is PanelRoute => route?.name === "bot" || route?.name === "new-group";
const withoutPanel = (routes: Route[]) => (isPanel(topOf(routes)) ? routes.slice(0, -1) : routes);
function lastChatId(routes: Route[]): string | null {
  for (let i = routes.length - 1; i >= 0; i -= 1) {
    const route = routes[i];
    if (route?.name === "chat") return route.id;
  }
  return null;
}
const sameRoute = (a: Route | undefined, b: Route | undefined) => JSON.stringify(a) === JSON.stringify(b);

/** Moves the stack to `next`: no change is no write; one route more or less on top is a push or a pop, so phones animate it; anything else replaces the stack. */
function go(next: Route[]) {
  const now = nav.routes();
  const last = topOf(next);
  if (next.length === now.length && next.every((route, i) => sameRoute(route, now[i]))) return;
  if (last && next.length === now.length + 1 && now.every((route, i) => sameRoute(route, next[i]))) nav.push(last);
  else if (next.length === now.length - 1 && next.every((route, i) => sameRoute(route, now[i]))) nav.pop();
  else nav.setRoutes(next);
}
```

5. Derived values:

```ts
/** The chat the wide layout shows: the stack's last chat, or the first listed chat when the stack has none. */
export const openChatId = (): string | null => lastChatId(nav.routes()) ?? listedChats()[0]?.id ?? null;

/** What the wide layout's chat column shows. */
export const mainView = (): "chat" | "artifacts" => (topOf(withoutPanel(nav.routes()))?.name === "artifacts" ? "artifacts" : "chat");

/** The open panel: the stack's top route when it is bot details or New group, else null. */
export const panel = (): PanelRoute | null => {
  const top = topOf(nav.routes());
  return isPanel(top) ? top : null;
};
```

6. Bot details view state, unchanged names and types, with these comments: `panelTab` ("The tab the bot details show."), `panelRoutineId` (unchanged comment), `panelPageId` (unchanged comment).
7. Motion:

```ts
/** Animates the next layout change on wide windows: 200 ms for the sidebar folding, 150 ms for the panel. */
export function glide(ms: 150 | 200) {
  if (wide() && !reduceMotion()) LayoutAnimation.configureNext({ duration: ms, update: { type: "easeOut" } });
}
```

8. `persisted` (unchanged) and a per-user variant:

```ts
/** A signal kept per signed-in user across launches (JSON under `<key>:<user id>`); it reloads when the user changes and keeps nothing while signed out. */
export function persistedPerUser<T>(key: string, initial: T): Signal<T> {
  const value = signal<T>(initial);
  const loadedKey = signal<string | null>(null);
  effect(() => {
    const user = sessionUser();
    const userKey = user ? `${key}:${user.id}` : null;
    untracked(() => {
      loadedKey.set(null);
      value.set(initial);
    });
    if (!userKey) return;
    void Storage.getItem(userKey).then((saved) => {
      if (untracked(() => sessionUser())?.id !== user?.id) return;
      if (saved !== null) value.set(JSON.parse(saved) as T);
      loadedKey.set(userKey);
    });
  });
  effect(() => {
    const v = value();
    const k = loadedKey();
    if (k) void Storage.setItem(k, JSON.stringify(v));
  });
  return value;
}
```

9. Sidebar preferences: `SidebarDensity` and `sidebarDensity` unchanged. Then:

```ts
/** The sidebar folded to the 72pt rail on wide windows: the user's choice, kept per user. */
export const sidebarCollapsed = persistedPerUser("pairidaeza.sidebarCollapsed", false);
/** While the sidebar's edge is dragged: whether it shows as the rail, as `Workspace` reports it; null otherwise. */
export const sidebarPreview = signal<boolean | null>(null);
/** The sidebar shows as the rail: dragged there, or folded. Phones never show the rail. */
export const sidebarRail = () => wide() && (sidebarPreview() ?? sidebarCollapsed());
```

10. The per-chat panel:

```ts
type KeptPanel = { botId: string; tab: PanelTab; routineId: string | null };
/** The panel each chat was last shown with, kept per user; New group is never kept. */
const chatPanels = persistedPerUser<Record<string, KeptPanel | null>>("pairidaeza.chatPanels", {});

// The open chat's panel is written whenever it changes, and read only when a chat opens.
effect(() => {
  const routes = nav.routes();
  const chatId = lastChatId(routes);
  const top = topOf(routes);
  if (!chatId || top?.name === "new-group") return;
  const kept = top?.name === "bot" ? { botId: top.id, tab: panelTab(), routineId: panelRoutineId() } : null;
  untracked(() => chatPanels.update((all) => ({ ...all, [chatId]: kept })));
});

/** Sets up the panel a chat reopens with and returns its route: bot details on Settings, or on the routine left open while it exists. */
function restorePanel(chatId: string): PanelRoute | null {
  const kept = chatPanels()[chatId];
  if (!kept || !botsOfChat(chatId).some((b) => b.id === kept.botId)) return null;
  const routine = kept.tab === "routines" && kept.routineId && routineById(kept.routineId) ? kept.routineId : null;
  panelTab.set(routine ? "routines" : "settings");
  panelRoutineId.set(routine);
  panelPageId.set(null);
  return { name: "bot", id: kept.botId };
}

// One rule for every deletion (a chat, a bot, a space, from any device): a route naming a chat or bot that no longer exists goes, with every route above it.
effect(() => {
  allChats();
  allBots();
  const routes = untracked(() => nav.routes());
  const stale = routes.findIndex((r) => (r.name === "chat" && !chatById(r.id)) || (r.name === "bot" && !botById(r.id)));
  if (stale !== -1) untracked(() => nav.setRoutes(routes.slice(0, stale)));
});
```

11. Actions:

```ts
/** Opens a chat on every width: the stack becomes the chat, with the panel it was last shown with, over the list. Opening it reads it. */
export function openChat(id: string) {
  const current = lastChatId(nav.routes());
  const shown = panel();
  batch(() => {
    const next = current === id && shown ? shown : restorePanel(id);
    if (Boolean(next) !== Boolean(shown)) glide(150);
    go([{ name: "chats" }, { name: "chat", id }, ...(next ? [next] : [])]);
  });
  markOpened(id);
}

/** Leaves a chat the user archived or snoozed: its route goes, with everything above it. */
export function closeChat(id: string) {
  const routes = nav.routes();
  const at = routes.findIndex((r) => r.name === "chat" && r.id === id);
  if (at !== -1) go(routes.slice(0, at));
}

/** The Artifacts page: in the chat column on wide windows, a page on phones. An open panel closes. */
export function openArtifacts() {
  const base = withoutPanel(nav.routes());
  go(topOf(base)?.name === "artifacts" ? base : [...base, { name: "artifacts" }]);
}

/** Leaves Artifacts, back to what is under it. */
export function closeArtifacts() {
  const routes = nav.routes();
  if (topOf(routes)?.name === "artifacts") go(routes.slice(0, -1));
}

/** Shows a bot's details in the panel (a page on phones): in the open chat when the bot is in it, else in the bot's own chat. */
export function openBotDetails(botId: string, tab: PanelTab = "settings", pageId: string | null = null) {
  const current = openChatId();
  const chatId = current && botsOfChat(current).some((b) => b.id === botId) ? current : botId;
  batch(() => {
    if (!panel()) glide(150);
    panelTab.set(tab);
    panelRoutineId.set(null);
    panelPageId.set(pageId);
    go([{ name: "chats" }, { name: "chat", id: chatId }, { name: "bot", id: botId }]);
  });
  if (chatId !== current) markOpened(chatId);
}

/** The New group form: in the panel on wide windows, a page on phones. It replaces bot details. */
export function openNewGroup() {
  if (!panel()) glide(150);
  go([...withoutPanel(nav.routes()), { name: "new-group" }]);
}

/** Closes the panel: bot details or New group (on phones, their page). */
export function closePanel() {
  const routes = nav.routes();
  if (!isPanel(topOf(routes))) return;
  glide(150);
  go(routes.slice(0, -1));
}
```

12. Settings and overlays:
    - `SettingsSection`, `SettingsRoute`, `settingsNav` unchanged.
    - Add:

```ts
export type Overlay = "settings" | "integrations" | "skills";
/** The full-screen overlay: one at a time, so opening one replaces another. */
export const overlay = signal<Overlay | null>(null);
```

    - `openSettings(section?)`: same body, but `overlay.set("settings")` replaces `settingsOpen.set(true)`.
13. Unchanged: `searchOpen`, `newBotOpen`, `newSpaceOpen`, `spaceSettingsId`, `inviteOpen`, `mobileAppOpen`, `sectionDialog`, `sectionName`, `nameSection`.
14. Deleted (no replacement in `app/src/app/nav.ts`): `selectedChatId`, `roomy`, the `mainView` signal (replaced by the derived function above), `panelBotId`, `newGroupOpen`, `settingsOpen`, `skillsOpen`, `integrationsOpen`, `sidebarWidth`, `SIDEBAR_RAIL_WIDTH`, `SIDEBAR_MIN_WIDTH`, `SIDEBAR_MAX_WIDTH`, `SIDEBAR_SNAP_WIDTH`, `sidebarMaxWidth`, `clampSidebarWidth`, `sidebarDragWidth`, `sidebarShownWidth`, `PANEL_MIN_WIDTH`, `panelWidth`, `panelMaxWidth`, `clampPanelWidth`, `panelDragWidth`, `panelShownWidth`.

`openSettings` keeps its callers. `app/src/*/state.ts` must export `allBots`, `allChats`, `botsOfChat`, `listedChats`, `routineById` (it already does: `app/src/*/state.ts:584`, `:268`, `:568`, `:277`, `:578`).

- [ ] `app/src/app/nav.ts` matches items 1-14.

### Task 2: Callers of the old navigation state

Edit each call site. Line numbers are from the review.

| File:line | Today | Change |
| --- | --- | --- |
| `app/App.tsx:31` | repairs `selectedChatId` at mount | delete the line |
| `app/src/app/ChatList.tsx:96` | reads `selectedChatId()` | `openChatId()` |
| `app/src/app/roster.tsx:220`, `:259` | `selectedChatId()` for the selected row | `openChatId()`; keep the `wide()` gate |
| `app/src/features/conversations/pages/chatActions.tsx:20-22` | `reselect(id)` | delete the function |
| `app/src/features/conversations/pages/chatActions.tsx:78` | `reselect(id)` after `deleteChat` | delete the call (Task 1's deletion rule covers it) |
| `app/src/features/conversations/pages/chatActions.tsx:127` (snooze preset), `:142` (archive) | `reselect(id)` | `closeChat(id)` |
| `app/src/features/integrations/pages/plugin.tsx:133` | `botById(selectedChatId())` | `botById(openChatId() ?? "")` (same behavior; see "Noticed, not changed") |
| `app/src/features/artifacts/Artifacts.tsx:257-259` | `back()` writes `mainView` on wide, pops on phones | `back()` calls `closeArtifacts()` |
| `app/src/app/ChatList.tsx:28` (`expand`), `:62` (fold button) | write `sidebarCollapsed` | call `glide(200)` first, then the same write |
| `app/src/app/Search.tsx:18-19` | `openBotDetails(botId)` / with tab `"pages"` | for a page, pass its id as the third argument instead of writing `panelPageId` afterwards |
| `app/src/features/conversations/pages/NewGroup.tsx:22-27` (`create`) | `createGroup`, `openChat(id)`, `onClose()` | unchanged; `onClose` is now `closePanel`, a no-op once `openChat` replaced the stack |

- [ ] Every row of the table is done.
- [ ] `search_code "selectedChatId|panelBotId|newGroupOpen|roomy|sidebarShownWidth|panelShownWidth|reselect" home-ivan-github-lotsaai-pairidaeza --mode files` lists no TSX file outside `docs/`.

### Task 3: One overlay value

| File:line | Change |
| --- | --- |
| `app/src/app/Settings.tsx:50`, `:404`, `:405` | `settingsOpen()` becomes `overlay() === "settings"`; `settingsOpen.set(false)` becomes `overlay.set(null)` |
| `app/src/features/account/pages/AccountMenu.tsx:62`, `:76` | `integrationsOpen.set(true)` becomes `overlay.set("integrations")` |
| `app/src/features/account/pages/AccountMenu.tsx:65` | `skillsOpen.set(true)` becomes `overlay.set("skills")` |
| `app/src/features/integrations/pages/Integrations.tsx:160`, `:169`, `:170` | reads become `overlay() === "integrations"`; closing writes `overlay.set(null)` |
| `app/src/features/integrations/route.ts:23`, `app/src/features/integrations/pages/templates.tsx:86` | same replacement for `integrationsOpen` |
| `app/src/features/skills/Skills.tsx:30`, `:123` | `skillsOpen` becomes `overlay() === "skills"` / `overlay.set(null)` |

A write of `false` to one of the old booleans becomes `overlay.set(null)` only when that overlay is the open one: `if (overlay() === "integrations") overlay.set(null)`.

- [ ] Every row is done; no file imports `settingsOpen`, `integrationsOpen` or `skillsOpen`.

### Task 4: One panel slot (TSX)

1. `app/src/features/bots/pages/BotPanel.tsx`:
   - Delete `closePanel` (`:309`), `BotPanelSide` (`:312-322`) and `BotPanelSheet` (`:325-337`) and their comments, and the imports only they used (`roomy`, `panelBotId`, `Sheet`, `SidePanel`).
   - `BotDetails` keeps its signature `{ botId, onClose }`. Its Back (`:261-263`) and Close (`:268-270`) buttons keep their `wide()` choice: bot details are a page only on phones.
   - `BotPage` (`:340-350`): `onClose` becomes `closePanel` imported from `../nav` (it pops the page).
2. `app/src/features/conversations/pages/NewGroup.tsx`:
   - Delete `close` (`:100`), `NewGroupPanelSide` (`:103-111`), `NewGroupPanelSheet` (`:114-128`), their comments, and imports only they used (`roomy`, `newGroupOpen`, `Sheet`, `SidePanel`). Update the file comment at `:1`, which describes the sheet.
   - `NewGroupPage` (`:131-140`): `onClose` becomes `closePanel`.
3. Delete `app/pages/PanelResize.tsx` and `app/src/features/conversations/resize.tsx`.
4. Create `app/src/app/Panel.tsx`:

```tsx
// The panel slot's content on wide windows: bot details or New group, whichever the stack's top route names.
import { closePanel, panel } from "../nav";
import { BotDetails } from "./BotPanel";
import { NewGroupForm } from "./NewGroup";

/** The open panel's route while it shows bot details. */
const botRoute = () => {
  const open = panel();
  return open?.name === "bot" ? open : undefined;
};

/** What the open panel shows; `Workspace` places it beside or over the chat. */
export function PanelContent() {
  return (
    <>
      <If when={botRoute()}>{(route) => <BotDetails botId={route().id} onClose={closePanel} />}</If>
      <If when={panel()?.name === "new-group"}>
        <NewGroupForm onClose={closePanel} />
      </If>
    </>
  );
}
```

   If `BotDetails` or `NewGroupForm` is not exported today, export it.
5. `app/src/features/conversations/pages/ChatView.tsx`: export a way to return focus to the header's details button:

```tsx
let detailsButton: ViewRef | undefined;
/** Moves the keyboard focus to the open chat's details button in its header. */
export function focusDetailsButton() {
  detailsButton?.focus();
}
```

   Import `type ViewRef` from `"nsh"` and pass `ref={(node: ViewRef) => (detailsButton = node)}` to the header `Button` (`ChatView.tsx:20-27`). `ViewRef` is declared in `.nsh/types/nsh/types.d.ts:1650` (`focus()` at `:1652`). If the `Button` from `nsh/base` types `ref` differently, use the type its declaration in `.nsh/types/nsh/base.d.ts` names.

- [ ] Items 1-5 done.

### Task 5: The `Workspace` frame (Rust)

Create `crates/app/src/workspace.rs`. Do not mention any other project in it. Use the evidence paths to confirm each API while writing.

**Imports.** `use nsh_base::theme;` `use nsh_core::{AccessibilityActionDef, AccessibilityValue, LayoutAnimation, LayoutCurve, LayoutTransition, prelude::*, storage::Storage};` (`nsh_core::props` is private; these are crate-root re-exports, `CORE/lib.rs:154-160`). Add other prelude items as the compiler asks.

**Constants** (module-private `const`, `f32` unless noted): `RAIL_WIDTH = 72`, `SIDEBAR_DEFAULT_WIDTH = 316`, `SIDEBAR_MIN_WIDTH = 240`, `SIDEBAR_MAX_WIDTH = 480`, `SNAP_WIDTH = 160`, `SNAP_BAND = 16`, `MIN_CHAT_WIDTH = 320`, `PRESS_SLOP = 4`, `KEY_STEP = 32`, `PANEL_MIN_WIDTH = 320`, `PANEL_DEFAULT_WIDTH = 384`, `BESIDE_MIN = 640`, `MIN_VISIBLE_CHAT = 48`, `EDGE_WIDTH = 8`, `SIDEBAR_GLIDE_MS: u32 = 200`, `PANEL_GLIDE_MS: u32 = 150`, `SIDEBAR_WIDTH_KEY: &str = "pairidaeza.sidebarWidth"`, `PANEL_WIDTH_KEY: &str = "pairidaeza.panelWidth"`.

**Props and events** (exact; the generated TS is `userId`, `collapsed?`, `panelOpen?`, `sidebar?`, `panel?`, `children?`, `onCollapsedChange({ collapsed })`, `onPreviewChange({ collapsed: boolean | null })`, `onPanelEscape()`):

```rust
/// The props of [`Workspace`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct WorkspaceProps {
  /// The signed-in user's id: each user keeps their own sidebar width. Empty keeps none.
  pub user_id: Prop<SharedString>,
  /// The sidebar is folded to the rail.
  #[prop(default)]
  pub collapsed: Prop<bool>,
  /// A panel is open beside or over the chat.
  #[prop(default)]
  pub panel_open: Prop<bool>,
  /// The sidebar's content.
  pub sidebar: Prop<Option<Slot>>,
  /// The panel's content.
  pub panel: Prop<Option<Slot>>,
  /// The chat column's content.
  pub children: Prop<Children>,
}

/// The events of a [`Workspace`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum WorkspaceEvent {
  /// The user folded or unfolded the sidebar from its edge: a press, a key, or a drag released.
  #[args(collapsed)]
  CollapsedChange(bool),
  /// While the sidebar's edge is dragged: whether the sidebar shows as the rail; null once the drag ends.
  #[args(collapsed)]
  PreviewChange(Option<bool>),
  /// Escape was pressed inside the panel.
  PanelEscape,
}
```

Component: `/// The wide-window frame: the sidebar, the chat column and the panel in one row. It owns their widths, the panel's place beside or over the chat, and both resize edges.` then `#[component] pub fn Workspace(props: WorkspaceProps, cx: Scope<WorkspaceEvent>) -> impl IntoElement`.

**Pure functions** (module-private, unit-tested):
- `sidebar_max(window: f32) -> f32` = `SIDEBAR_MIN_WIDTH.max(SIDEBAR_MAX_WIDTH.min(window - MIN_CHAT_WIDTH))`.
- `clamp_sidebar(width: f32, max: f32) -> f32` = `SIDEBAR_MIN_WIDTH.max(max.min(width))`.
- `drag_preview(start: f32, offset: f32, rail: bool, max: f32) -> (bool, f32)`: `raw = start + offset`; `threshold = SNAP_WIDTH + if rail { SNAP_BAND } else { -SNAP_BAND }`; `rail' = raw < threshold`; width = `RAIL_WIDTH` if `rail'`, else `clamp_sidebar(raw, max)`; returns `(rail', width)`.
- `sidebar_key_target(key: SidebarKey, shown: f32, max: f32) -> f32` for `SidebarKey::{Grow, Shrink, Home, End}`: Grow: `next = shown + KEY_STEP`, returns `SIDEBAR_MIN_WIDTH` if `next < SNAP_WIDTH`, else `next`. Shrink: `next = shown - KEY_STEP`, returns `RAIL_WIDTH` if `next < SIDEBAR_MIN_WIDTH`, else `next`. Home: `RAIL_WIDTH`. End: `max`.
- `panel_max(window: f32, sidebar: f32) -> f32` = `PANEL_MIN_WIDTH.max(window - sidebar)`: no absolute cap and no reserved chat width.
- `panel_over(window: f32, sidebar: f32) -> bool` = `window - sidebar < BESIDE_MIN`.
- `panel_covers(open: bool, over: bool, window: f32, sidebar: f32, width: f32) -> bool` = `open && over && (window - sidebar) - width < MIN_VISIBLE_CHAT`.
- `saved_sidebar_width(saved: Option<String>) -> f32`: parse `f32`; a finite value `>= SIDEBAR_MIN_WIDTH` returns `clamp_sidebar(value, SIDEBAR_MAX_WIDTH)`; anything else `SIDEBAR_DEFAULT_WIDTH`.
- `saved_panel_width(saved: Option<String>) -> f32`: parse `f32`; a finite value `>= PANEL_MIN_WIDTH` returns `value` (the frame clamps it to `panel_max` at render); anything else `PANEL_DEFAULT_WIDTH`.
- `glide(ms: u32)`: unless `reduce_motion()`, `animate_layout(LayoutAnimation { update: Some(LayoutTransition::new(LayoutCurve::EaseOut, ms)), ..LayoutAnimation::default() })` (`CORE/element/ambient.rs:683-690`, `CORE/props.rs:887-1027`). Call it before the writes it animates, in the same handler.

**State** (in the component body):
- `preferred = signal(SIDEBAR_DEFAULT_WIDTH)`; `effect(move || { let user = props.user_id.get(); untracked(|| preferred.set(read_sidebar_width(&user))); })` where `read_sidebar_width` returns `saved_sidebar_width(Storage::get_item(&format!("{SIDEBAR_WIDTH_KEY}:{user}")))` for a non-empty user and `SIDEBAR_DEFAULT_WIDTH` for an empty one. Saving: `save_sidebar_width(user, width)` writes `format!("{}", width.round())` under the same key for a non-empty user; `Storage::set_item` returns `Result<(), StorageFull>`: on `Err` keep going (the width stays for this run), no panic.
- `drag = stored(None::<SidebarDrag>)` with `struct SidebarDrag { start: f32, start_rail: bool, rail: bool, moved: bool }` (derive `Clone, Copy`).
- `drag_width = signal(None::<f32>)`.
- `max = computed(move || sidebar_max(window().width.0))`.
- `sidebar_width = computed(move || match drag_width.get() { Some(w) => w.min(max.get()), None if props.collapsed.get() => RAIL_WIDTH, None => clamp_sidebar(preferred.get(), max.get()) })`.
- `panel_preferred = signal(saved_panel_width(Storage::get_item(PANEL_WIDTH_KEY)))`; `panel_drag = stored(None::<f32>)` (the width at the press).
- `over = computed(move || panel_over(window().width.0, sidebar_width.get()))`.
- `panel_limit = computed(move || panel_max(window().width.0, sidebar_width.get()))`.
- `panel_width = computed(move || PANEL_MIN_WIDTH.max(panel_limit.get().min(panel_preferred.get())))`.
- `covering = computed(move || panel_covers(props.panel_open.get(), over.get(), window().width.0, sidebar_width.get(), panel_width.get()))`.
- `panel_ref = element_ref()`; `effect(move || if covering.get() { untracked(|| panel_ref.focus()); })` (`CORE/element/element_ref.rs:242-248`).

**Sidebar handlers:**
- `commit(next)`: if `next < SNAP_WIDTH`, emit `CollapsedChange(true)` and return. Else `width = clamp_sidebar(next, max)`, `preferred.set(width)`, save it, emit `CollapsedChange(false)`.
- Press start: `start = sidebar_width` (untracked), `drag.replace(Some(SidebarDrag { start, start_rail: collapsed, rail: collapsed, moved: false }))`, `drag_width.set(Some(start))`.
- Move (`offset` = horizontal distance since the press, right positive): if `offset.abs() >= PRESS_SLOP` set `moved`. `(rail, width) = drag_preview(start, offset, d.rail, max)`. If `rail != d.rail`, store it and emit `PreviewChange(Some(rail))`. `drag_width.set(Some(width))`.
- Release or terminate (`offset`): take the drag (`drag.replace(None)`); if none, return. If `!moved && offset.abs() < PRESS_SLOP`: `glide(SIDEBAR_GLIDE_MS)`, emit `CollapsedChange(!start_rail)`. Else `commit(drag_preview(start, offset, rail, max).1)` without glide. Then `drag_width.set(None)` and emit `PreviewChange(None)`. Emit `CollapsedChange` before `PreviewChange(None)`, so TSX never shows the old fold state between them.
- Keys (`event.key`): `"ArrowRight"` Grow, `"ArrowLeft"` Shrink, `"Home"`, `"End"`: `glide(SIDEBAR_GLIDE_MS)` then `commit(sidebar_key_target(..))`. `"Enter"`, or Space (`event.key == " "` or `event.code == "Space"`): `glide(SIDEBAR_GLIDE_MS)`, emit `CollapsedChange(!collapsed)`. Other keys: nothing.
- Accessibility actions: `"increment"` as ArrowRight, `"decrement"` as ArrowLeft.

**Panel handlers:**
- `set_panel(width)`: `panel_preferred.set(PANEL_MIN_WIDTH.max(panel_limit.min(width)))`.
- `save_panel()`: `Storage::set_item(PANEL_WIDTH_KEY, format!("{}", panel_preferred.round()))`; on `Err` keep going.
- Press start: `panel_drag.replace(Some(panel_width))`. Move (`offset`): `set_panel(start - offset)` (dragging left widens). Release or terminate: `save_panel()`, `panel_drag.replace(None)`.
- Keys: `"ArrowLeft"` +32, `"ArrowRight"` −32, `"Home"` `PANEL_MIN_WIDTH`, `"End"` the limit; each: `glide(PANEL_GLIDE_MS)`, `set_panel(..)`, `save_panel()`. Accessibility `"increment"` as ArrowLeft, `"decrement"` as ArrowRight.
- Escape: an `on_key_down` on the panel column: `event.key == "Escape" && !event.default_prevented` emits `PanelEscape`.

**Edges.** Build each edge as one `view()`, not with `resize_handle()`: the component element cannot take focus, keys, an accessibility value or actions (`CORE/element/builder.rs:3061-3072`). Copy the gesture wiring from the private band in `BASE/resizable/resize_handle.rs:115-215` (`claim_touches(TouchClaim::on_start().ask(..))`, `keep_touches(true)`, `on_responder_grant`, `on_responder_move` reading `e.gesture.delta.x` as the offset since the press, `on_responder_release`, `on_responder_terminate`; signatures at `CORE/element/builder.rs:2061-2150`). Each edge view also gets: `.absolute().top(px(0.0)).bottom(px(0.0)).w(px(EDGE_WIDTH))`, `.z_index(30)`, `.cursor(Cursor::ColResize)`, `.focusable(true)`, `.role(AccessibilityRole::Adjustable)`, `.accessibility_label(..)`, `.accessibility_value(move || Some(AccessibilityValue { min: Some(..), max: Some(..), now: Some(..), ..Default::default() }))`, `.accessibility_actions(vec![AccessibilityActionDef { name: "increment".into(), label: None }, AccessibilityActionDef { name: "decrement".into(), label: None }])`, `.on_accessibility_action(..)`, `.on_key_down(..)`, and fill styles for `.hover`, `.active` and `.focus_visible` (`CORE/element/builder.rs:3183-3217`) with `theme().sidebar_border` (sidebar edge) or `theme().border` (panel edge), read inside closures.
- Sidebar edge: `.left(move || Length::from(px(sidebar_width.get() - EDGE_WIDTH / 2.0)))`, label `"Resize bots sidebar"`, value min 72, max `max`, now `sidebar_width`.
- Panel edge: `.left(px(0.0))` inside the panel column, label `"Resize panel"`, value min 320, max `panel_limit`, now `panel_width`; built only while beside: `.child(when(move || !over.get(), panel_edge))` (`CORE/flow.rs:271`).

**Tree:**

```
root: view().flex_1().flex_row().relative().min_w(px(0.0)).overflow_hidden()
  sidebar column: view().relative().flex_shrink_0().w(move || Length::from(px(sidebar_width.get())))
                  .border_r_1().border_color(move || theme().sidebar_border).overflow_hidden()
                  .child(props.sidebar.place(|s| s.flex_1()))
  chat column:    view().flex_1().min_w(px(0.0))
                  .pointer_events(move || if covering.get() { PointerEvents::None } else { PointerEvents::Auto })
                  .accessibility_elements_hidden(move || covering.get())
                  .child(props.children)
  panel column, only while props.panel_open (when(..)):
                  view().flex_col().flex_shrink_0().w(move || Length::from(px(panel_width.get())))
                  .border_l_1().border_color(move || theme().sidebar_border).bg(move || theme().background)
                  .focusable(true).element_ref(&panel_ref).on_key_down(escape)
                  .style_with(move |s| if over.get() { s.absolute().top(px(0.0)).bottom(px(0.0)).right(px(0.0)).z_index(20) } else { s.relative() })
                  .child(when(move || !over.get(), panel_edge))
                  .child(props.panel.place(|s| s.flex_1()))
  sidebar edge (last child, so it draws over both columns)
```

If `StyleRefinement` lacks one of the methods `style_with` needs, find the equivalent in `CORE/element/style.rs` (`style_with` at `:4351`). Keep the panel column one element across the beside/over switch: rebuilding it would lose the panel's state on a window resize.

**Registration and template cleanup** (`crates/app/src/lib.rs`):
- Replace lines 8-9 with `mod auth;` `mod workspace;` `use auth::NativeAuth;` `use workspace::Workspace;`.
- The registry becomes `registry.register::<Workspace>().module::<NativeAuth>();`.
- Delete `BadgeProps`, `BadgeEvent`, `Badge`, `Format` and its `impl`, `Counter`, its `impl` and `impl Default`, the comments above them, and `use nsh_base::theme;` if nothing else in `lib.rs` uses it. Update the module doc (`:1-3`) if it names the removed items.

**Unit tests** (`#[cfg(test)] mod tests` at the end of `workspace.rs`), one assertion each:
- `drag_preview(316.0, -171.0, false, 480.0)` is `(false, 240.0)`; `drag_preview(316.0, -173.0, false, 480.0)` is `(true, 72.0)`.
- `drag_preview(72.0, 103.0, true, 480.0)` is `(true, 72.0)`; `drag_preview(72.0, 104.0, true, 480.0)` is `(false, 240.0)`.
- `sidebar_key_target(Grow, 72.0, 480.0)` is `240.0`; `sidebar_key_target(Shrink, 240.0, 480.0)` is `72.0`; `sidebar_key_target(Shrink, 316.0, 480.0)` is `284.0`.
- `sidebar_max(700.0)` is `380.0`; `sidebar_max(400.0)` is `240.0`.
- `panel_over(1000.0, 316.0)` is `false` (684 ≥ 640); `panel_over(900.0, 316.0)` is `true`.
- `panel_covers(true, true, 768.0, 316.0, 420.0)` is `true` (32 < 48); `panel_covers(true, true, 900.0, 316.0, 384.0)` is `false` (200 visible).
- `saved_sidebar_width(Some("200".into()))` is `316.0`; `saved_sidebar_width(Some("900".into()))` is `480.0`; `saved_panel_width(Some("abc".into()))` is `384.0`.

- [ ] `workspace.rs` written; `lib.rs` updated.

### Task 6: Compose the shell (`app/App.tsx`)

1. Imports: add `Workspace` from `"pairidaeza/native"`, `PanelContent` from `"./pages/Panel"`, `focusDetailsButton` from `"./pages/ChatView"`, and from `"./nav"`: `closePanel, mainView, nav, openChatId, panel, panelTab, sidebarCollapsed, sidebarPreview, wide`. Remove the imports of `SidebarResizeHandle`, `BotPanelSheet`, `BotPanelSide`, `NewGroupPanelSheet`, `NewGroupPanelSide`, `selectedChatId`, `sidebarShownWidth`, and `allChats` from `"./store"` (only the deleted line 31 used it). `sessionUser` is already imported (`app/App.tsx:8`).
2. Replace the wide branch (`app/App.tsx:77-97`) with:

```tsx
<Workspace
  class="flex-1 pt-[env(safe-area-inset-top)]"
  userId={sessionUser()?.id ?? ""}
  collapsed={sidebarCollapsed()}
  panelOpen={panel() !== null}
  onCollapsedChange={({ collapsed }) => sidebarCollapsed.set(collapsed)}
  onPreviewChange={({ collapsed }) => sidebarPreview.set(collapsed)}
  onPanelEscape={() => {
    if (panel()?.name !== "bot" || panelTab() !== "settings") return;
    closePanel();
    focusDetailsButton();
  }}
  sidebar={<ChatList />}
  panel={<PanelContent />}
>
  <If
    when={mainView() === "artifacts"}
    else={
      // Keyed by chat, so switching chats starts a fresh transcript and draft.
      <Each of={[openChatId() ?? ""]} key={(id) => id}>
        {(id) => <ChatView chatId={id()} />}
      </Each>
    }
  >
    <ArtifactsPage />
  </If>
</Workspace>
```

3. Delete `<BotPanelSheet />` (`:99`) and `<NewGroupPanelSheet />` (`:106`).
4. The phone branch (`:36-75`) is unchanged: it renders the same `nav`.
5. Update the file comment (`:1`): `// The shell: the Workspace row on wide windows, a navigation stack on phones; both render one navigation record (app/src/app/nav.ts).`

- [ ] Items 1-5 done.
- [ ] **Checkpoint A:** run `mise check` once. It regenerates `.nsh/types/pairidaeza/native.d.ts`; confirm it declares `Workspace` with the props and events of Task 5. Fix every error it reports in files this plan touched, then rerun it once.

### Task 7: Remaining `wide()` reads

After Tasks 1-6 and 8, `search_code "wide\(\)" home-ivan-github-lotsaai-pairidaeza --regex` must list only these reads. Each is styling or the tree choice; leave them.

| File | Reads | Decides |
| --- | --- | --- |
| `app/App.tsx` | 1 | wide row or phone stack |
| `app/src/app/nav.ts` | 2 | `sidebarRail` (phones never show the rail), `glide` (motion only in the row) |
| `app/src/app/ChatList.tsx` | 1 | fold button shown only in the sidebar |
| `app/src/features/conversations/pages/ChatView.tsx` | 2 | Back chevron on the phone page; transcript padding |
| `app/src/features/conversations/components/composer.tsx` | 1 | composer padding |
| `app/src/features/bots/pages/BotPanel.tsx` | 2 | Back on the phone page, Close in the panel |
| `app/src/features/artifacts/Artifacts.tsx` | 1 | list hidden behind a preview on phones |
| `app/src/app/Settings.tsx` | 3 | Escape closes, cancel, two-column versus stacked sections |
| `app/src/features/integrations/pages/Integrations.tsx` | 6 | connected marks, header and content classes, Escape, cancel, stack versus single page |
| `app/src/features/integrations/components/parts.tsx` | 1 | two columns |
| `app/src/app/roster.tsx` | 2 | selected-row highlight |

- [ ] The search output matches the table (22 reads). Any other read is a missed task: fix it there.

### Task 8: Touch versus mouse in message actions

NSH defines a mouse environment as `platform.desktop` (`.nsh/types/nsh/index.d.ts:1255-1261`: macOS, Windows, Linux, browsers in the desktop idiom, terminals). Use it in `app/src/features/conversations/components/message.tsx` instead of `wide()`:

- `:28` action buttons: `platform.desktop ? "size-7" : "size-11"` (28pt with a mouse, 44pt on touch).
- `:37-40` the actions rail: beside the bubble with a mouse, under it on touch (same two layouts as today).
- `:102` `shown`: `!platform.desktop || hovered() || reactOpen() || moreOpen() || copied()`.
- Import `platform` from `"nsh"`; drop the `wide` import if unused.

Test update, `app/src/app/mobile.test.tsx:27` ("message actions quote a reply and retain a reaction"): desktop targets run it at 390×844 with a mouse, where actions now show on hover. Import `platform` from `"nsh"` and, before each press of a message action, `if (platform.desktop) await app.hover(<the bubble's text selector>)`, as `app/App.test.tsx:29` hovers `text:what does this week look like?`. Take the text of message `c2` from `crates/pairidaezad/fixtures/workspace.json`.

- [ ] `message.tsx` updated; `app/src/app/mobile.test.tsx:27` updated.

### Task 9: List rows without one-item `Each`

NSH `List` runs a row function once per cell and reuses the cell for other items: a value read in the row body is stale, and a signal made in the row travels with the cell (`tsx.md`, "If, Each, List"). Rows read their item through the accessor inside JSX, and per-item UI state is keyed by id.

1. `app/src/features/conversations/pages/ChatView.tsx:59-64`: the cell becomes `{(message) => <Row chatId={props.chatId} message={message} group={group()} bubble={bubble()} />}` (delete the `Each` and its comment).
2. `app/src/features/conversations/components/message.tsx`, `Row` (`:220-274`):
   - Its `message` prop becomes an accessor: `message: () => Message`. Replace the snapshots `const m = props.message` and `const mine = …` (`:221-222`) with `const m = props.message;` (the accessor) and `const mine = () => m().kind === "user";`, and read `m()` / `mine()` everywhere below.
   - Replace the `switch` in an immediately called function (`:227-270`) with sibling `If`s on the kind, each passing the narrowed message to its accessor child: `<If when={m().kind === "date" ? (m() as Extract<Message, { kind: "date" }>) : undefined}>{(d) => …{d().label}…</If>`, one for `"tool"`, and one for the default kinds (`m().kind !== "date" && m().kind !== "tool"`). Inside the default branch, choose the user, bot and ask bodies the same way. An `If` builds its branch only when its condition flips, so a reused cell rebuilds only when the kind changes.
   - Pass accessors or JSX-read values down: `Frame`, `AskCard`, `Speak`, `Reactions`, `ReplyLine` must not read their message props in their bodies. Audit each and move body reads into JSX or functions called from JSX.
3. `Frame` (`:97-127`): delete its four signals. Add, at module level:

```ts
/** Message UI state, by message id: only one message is hovered or has a popover or a "Copied" mark at a time, and a reused list cell never carries it to another message. */
const hoveredId = signal<string | null>(null);
const reactOpenId = signal<string | null>(null);
const moreOpenId = signal<string | null>(null);
const copiedId = signal<string | null>(null);

/** A message's flag in one of the maps above, read and written like a boolean signal. */
function flag(open: Signal<string | null>, id: () => string) {
  const on = () => open() === id();
  on.set = (value: boolean) => {
    const key = id();
    if (value) open.set(key);
    else if (open() === key) open.set(null);
  };
  return on;
}
```

   In `Frame`, `const id = () => props.message().id;` then `hovered = flag(hoveredId, id)` and likewise for the other three; `onMouseEnter`/`onMouseLeave` call `hovered.set(true)` / `hovered.set(false)`; `testID={\`message-${id()}\`}`. Change `Rail`'s `reactOpen`, `moreOpen`, `copied` prop types to `{ (): boolean; set(value: boolean): void }`. In the Copy handler (`:29-33`), capture the id before the timer and clear only that id: `const key = props.message().id; copiedId.set(key); setTimeout(() => { if (copiedId() === key) copiedId.set(null); }, 1500);`.
4. `app/src/app/roster.tsx:354-363`: the cell becomes:

```tsx
{(id) => {
  const row = () => rowById().get(id());
  return (
    <>
      <If when={row()?.kind === "header" ? row() : undefined}>{(header) => <RosterHeader groupKey={header().group.key} />}</If>
      <If when={row()?.kind !== "header" ? row() : undefined}>{(chatRow) => <ChatRow chatId={chatRow().chat.id} />}</If>
    </>
  );
}}
```

   Narrow with the row type's discriminant if TypeScript asks. Then audit `ChatRow` (`:213-342`) and `RosterHeader`: every read of `props.chatId` / `props.groupKey` in a component body (for example `onLayout={measure(props.chatId)}` at `:253`, evaluated once) moves into JSX or a function called at event time (`onLayout={(e) => measure(props.chatId)(e)}`). Any signal made in `ChatRow` that belongs to the chat moves to a module-level map keyed by chat id, as in item 3.

- [ ] Items 1-4 done. `search_code "Each of=\{\[" home-ivan-github-lotsaai-pairidaeza --regex` lists only `app/App.tsx`, `app/src/app/Settings.tsx`, `app/src/features/integrations/pages/Integrations.tsx`.

### Task 10: Opening a read chat writes nothing

`app/src/*/state.ts:314-321`, `markOpened`: after `if (!chat) return;`, add `if (!chat.unread && !hasWoken(chat) && unreadMarkers()[id] === undefined) return;` with the comment `// Nothing changes: no write, so the sidebar does not regroup.`

- [ ] Done.

### Task 11: Tests for the fixed behavior

Create `app/src/app/shell.test.tsx` at the repository root. Follow `app/App.test.tsx` for imports, `open()` (from `app/testing/test-app.ts`, with `{ width, height }`) and selectors; check `.nsh/types/nsh/test.d.ts` for each `app` method you use. One behavior per test:

1. "the panel sits beside the chat at 1000pt" (1000×800): press `role:button[Writer]`, press `role:button[Writer details]`; `role:tab[Settings]` and `text:Message Writer` are both visible. (Problem 11.)
2. "each chat keeps its own panel" (1400×900): open Writer and its details; press `role:button[Researcher]`: `role:tab[Settings]` is gone; press `role:button[Writer]`: `role:tab[Settings]` is back. (Problem 12.)
3. "bot details replace New group" (1400×900): press `role:button[Create]`, then `text:New group chat`; `text:Members (0)` shows in the panel. Without opening another chat, press the header's `role:button[Chief of Staff details]` (the default chat): `role:tab[Settings]` is visible and `text:Members (0)` is gone. Before this plan both panels showed. (Problem 3.)
4. "deleting the open chat closes its panel" (1400×900): open Writer and its details, delete the Writer chat through its sidebar row's actions (the "Delete…" entry of `ChatActions`, `app/src/features/conversations/pages/chatActions.tsx:147`, then the confirm button of `confirmDelete`, `:67-80`); `role:tab[Settings]` is gone and `text:Message Writer` is gone. (Problem 9.)

Update existing tests this plan changes:
- `app/App.test.tsx:104-117`: the default chat is the first listed chat, `chief` ("Chief of Staff", first in `crates/pairidaezad/fixtures/workspace.json:67-77`), not the removed `selectedChatId` default `"launch"`. Replace both `text:Message Launch team` with `text:Message Chief of Staff`.
- `app/src/app/sidebar.test.tsx:115-120`: the default chat changes as above, so `role:button[Launch team details]` (`:117`) becomes `role:button[Chief of Staff details]`; the label becomes `label:Resize panel`; the expected stored width stays `"484"` (1280 − 316 − 320 = 644 allows it).
- `app/src/app/mobile.test.tsx:27`: Task 8.

- [ ] `app/src/app/shell.test.tsx` written; existing tests updated.

### Task 12: Documentation

- `DESIGN.md`: add to the Panel section, after "Each chat keeps its own panel…": "Routines, Pages and Computer reopen on Settings; a routine left open in Routines reopens while it exists." Change the state table's "Open chat" row to "The last `chat` route of `nav`; the first listed chat when there is none", and add a row "Sidebar rail during a drag | `sidebarPreview`, reported by `Workspace`".
- This plan: set "Status" to "done" and check every box.

- [ ] Done.

### Task 13: Verification

- [ ] `mise check`: clean.
- [ ] `mise format`: read the report pass and the fix pass separately; fix anything the fix pass did not.
- [ ] `mise run --force test`: passes. If a suite cannot start for an environment reason (display, secret, emulator), stop and report it.
- [ ] Rendered inspection with `mise run dev:desktop`, one screenshot per item:
  1. 1280pt window: sidebar, chat and panel side by side; the panel's left border and the sidebar's right border use the sidebar border color.
  2. Drag the sidebar edge left slowly: the rail swaps in when the edge passes 144 and back out past 176; releasing on the rail folds it, and `Show bots` appears.
  3. Press the sidebar edge without moving: it folds and unfolds with a 200ms glide.
  4. Tab to the sidebar edge: it fills with the border color; Left, Right, Home, End, Enter and Space act as specified. If GTK moves the focus on arrow keys instead of the edge receiving them, add `.capture_keys(KeyCapture::keys(..))` for those keys (`CORE/keyboard.rs:183-193`, `CORE/element/builder.rs:1952`) and recheck.
  5. Open bot details at 1280pt, then narrow the window until `window - sidebar < 640` (about 950pt with the default sidebar): the panel floats over the chat at the right edge, without its resize edge. Then drag the sidebar to its widest and narrow the window to about 800pt, so less than 48pt of chat shows: the chat stops reacting to the pointer and the focus is in the panel.
  6. On the Settings tab, type into a field, press Escape: the panel closes, the typed value is kept, focus is on the chat header's details button. On the Routines tab, Escape keeps the panel open.
  7. Switch chats with a panel open: it closes; switch back: it reopens on Settings.
  8. With reduced motion on in the OS, folding and panel open/close are instant.

## Coverage

| Problem | Fixed by |
| --- | --- |
| 1 Two navigation models across two trees | Task 1, Task 6 |
| 2 Actions check `wide()` | Task 1, Task 2 |
| 3 Right column not one slot | Task 1, Task 4, test 3 |
| 4 Width calculations in `app/src/app/nav.ts` | Task 1, Task 5 |
| 5 Hand-built resizing | Task 4, Task 5 |
| 6 Width stands in for touch | Task 8 |
| 7 One-item `Each` in `List` cells | Task 9 |
| 8 Opening rewrites `chats` | Task 10 |
| 9 Copied state breaks on delete | Task 1 (deletion rule), Task 2, test 4 |
| 10 Three overlay booleans | Task 1, Task 3 |
| 11 1180 breakpoint and sheets | Task 4, Task 5, test 1 |
| 12 Panel follows across chats | Task 1, test 2 |
| 13 `wide()` everywhere | Tasks 1, 2, 4, 8; Task 7 checks |
| 14 Template leftovers | Task 5 |

## Not in this plan

- **Separate bot and group records.** `Chat.botIds` still tells a group by its length. Splitting chats into bots and groups changes the stored workspace document (`crates/pairidaezad/fixtures/workspace.json` and every saved copy), which needs a migration of its own. Task 10 removes the recomputation that made it visible.
- **Right-to-left layouts.** Edge keys and drags assume left-to-right, as the app does today.
- **The page-level keyed `Each` in `app/App.tsx`, `Settings.tsx` and `Integrations.tsx`.** They remount a page when its identity changes, which is intended.

## Noticed, not changed

- `app/src/features/integrations/pages/plugin.tsx:133` passes a chat id to `botById`; it is right only while a bot's chat id equals the bot id (always for bot chats, never for groups).
- `app/src/*/state.ts` creates ids with `crypto.randomUUID()` (UUID v4) at `:441`, `:598` and elsewhere; `AGENTS.md` forbids UUID v4.
- `app/src/app/nav.ts:110` and `app/src/app/sidebar.ts:10` both export a `searchOpen`; they are different signals with the same name.
