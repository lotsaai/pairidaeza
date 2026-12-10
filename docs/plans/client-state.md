# Client state on signals

Moved from `persistent-domain.md` (T6). It has no recorded status. Its first step is an audit against the Result below, so the plan starts from what is left rather than from the original list.

- [ ] **Depends on:** T1. Independent of the conversation work: code that touches the client follows this rule in the files it touches, and this plan migrates the rest one feature per change.
- [ ] **Why:** the client grew an operation ledger, namespace replicas, kind-keyed follow-up registries and write wrappers between its signals and its requests. Each one is a second owner of state that signals already own, and every new feature rebuilt them because the design documents prescribed them. Nothing the app does needs them.
- [ ] **Rule:** no ledger, op log, operation records, replica, reducer, `apply(state | event)` dispatcher, follow-up registry keyed by kind strings, or wrapper every write goes through, unless a requirement cannot be met any other way; such a case is written here with its reason before it is built.
  - `mockDocument` serializes PATCHes because the mock API revisions the whole document and overlapping writes from one device would conflict. This queue is deleted with the mock documents.
  - Concurrent chat state PATCHes preserve different fields, but updates to the same field use server arrival order; an older choice can persist if requests arrive out of order. Chat reordering has the same limit because it PUTs the whole order. Replace that endpoint later with a move-one-chat route positioning it relative to a neighbour.
- [ ] **Audit:** run the Result's `ast-grep` queries on trunk and list each remaining hit by feature. Each feature with hits is one PR below.
- [ ] **Change:**
  - Delete `app/src/lib/ops.ts`, the namespace machinery in `app/src/lib/api.ts` (`defineNamespace`, `adopt`, `restore`, `patch`, `commit`, `save`, the retry hooks), `fixtures.commit({ kind, target, values })`, `app/src/lib/registry.ts`, and every `onConfirmed`.
  - Each feature owns its domain state in its store as private signals behind exported functions (Coding Guides, "State ownership"). Server reads use `resource`, whose `pending`, `ready`, `refreshing` and `errored` states the UI shows. A write is one store function: it sets the signals it changes, sends its typed request, and on failure rolls back only its own change and rejects. What follows a write is code after its `await`; retry calls the function again. One command is one store function, whatever button, menu item or shortcut calls it.
  - Transient state (a draft, an open overlay, a control waiting on its write, its error line) is a signal of the component that shows it. Per-item state of a `List` is data keyed by id, never a signal created in a row.
  - Modules have no import-time effects, registrations, subscriptions or timers; effects start under the component that needs them.
  - Features compose the app's `ui` layer (Design Guides, "The app's `ui` layer") and stop importing `nsh/base` directly; missing `ui` controls are added there first.
  - `DESIGN.md` describes this model; `docs/plans/async-ui.md`, which prescribed the ledger and replicas, and its `TODO.md` entries are deleted.
  - Namespaces still served by the mock document API keep it as their transport until the mock is deleted, called from their store functions.
- [ ] **Result:** `ast-grep` finds no `onConfirmed`, `OpRecord`, `defineNamespace`, `commit({ kind` or `nsh/base` import under `app/src/features/`, and no top-level `effect(` in `app/`.
- [ ] **Unit:** NSH harness tests against the real API, per feature: a reversible setting shows at once and rolls back with an error line when the server refuses it; a consequential action shows its pending state, then its result; retry after a failure succeeds; an older response does not overwrite a newer choice.
- [ ] **Live:** on web and desktop, change a setting, rename a space, send a message and create a bot; stop the API mid-write and check each failure line and retry. Finishing checklist in light and dark.
- [ ] **Gate:** changes interactions, so it waits for operator review before merge.
