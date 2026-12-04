# Async UI plan

Status: done. Tasks 0 to 16 are checked with their evidence; Task 17 is the final verification. Check a box only when its evidence exists (a command's output, a test name that passed, a grep result). Line references were taken on 2026-11-27; re-read each file before editing it.

This plan is the complete specification. Do not consult other projects. Never ask the user a question this plan answers. If the code disagrees with a line reference, follow the code and the intent stated here.

## Requirements

1. Every write to a server document goes through one sync layer. Per namespace the layer holds the confirmed server state with its revision, an ordered queue of pending operations (each a pure function over the namespace state, with an identity), and a visible state that is a `computed`: the optimistic pending operations replayed over the confirmed state. No store function, page or component writes a document field any other way.
2. Success makes the server response the confirmed state and drops the operation. Failure drops only that operation, so the visible state recomputes (the rollback), and rejects that operation's promise with a typed error carrying the operation. A 409 makes the server's state the confirmed state and replays the still-pending operations over it (a rebase). The client never overwrites the server with a local snapshot. A response older than the state already adopted is ignored. One PATCH is in flight per namespace.
3. The UI is declarative. Every pending or failed operation is a record (kind, target id, status, error) in one signal. Controls derive their busy state, disabled state and error line from it. An event handler dispatches one operation. What follows an operation (navigate after a create, close a dialog after a confirm, reset a draft) is derived from state, or is declared once per operation kind, never scripted in a handler.
4. Every store mutation is async and returns a `Promise`. A create resolves with the created entity only after the server confirmed it.
5. Each mutation is optimistic or pessimistic as `coding-guides.md:820-826` says: a reversible setting is optimistic with its own rollback; a consequential or unpredictable action is pessimistic and shows its pending state.
6. Every control that starts an operation shows its pending state, refuses a second submission, and shows a recoverable error next to itself (`design-guides.md:727`, `:856-862`, `:878`). An optimistic control's rollback is visible.
7. `sendMessage` is async. A message has the states sending, sent and failed with Retry. The canned reply stays as the fake responder behind the same async path.
8. The first load (bootstrap) is a `resource` with refresh and retry semantics.
9. Identifiers come from one function, `newId()`, and are never UUID v4 (`AGENTS.md:72`).
10. Tests use the NSH harness only. Each operation class is tested with a held PATCH, a failing PATCH, rapid changes, a 409 and reordered responses. A held answer is a gate the test releases, never a delay or a sleep (`mise check` step `no-test-delays`).
11. No backend, protocol or server change. `pairidaezad`, `webui` and `protocol` stay. The transport stays `PATCH /api/data/documents/{namespace}` with `{revision, changes}` and the 409 rule.
12. `mise check` clean, `mise format` clean (each step read), `mise run --force test` passes. Rendered pixels are not inspected (see Task 17).

## Rules for the executor

- Track progress in `TODO.md` at the repository root (a Tern board). Add one card per task under `## Todo` as `- [ ] Task N: <title> — docs/plans/async-ui.md`. Resume the card under `## Doing`; with none there, move the first card of this plan to `## Doing`. When every box of a task is checked, move its line under `## Done` and change `- [ ]` to `- [x]`. Leave the cards of `docs/plans/shell-refactor.md` as they are.
- Follow `AGENTS.md`: no `allow` attributes; no `unwrap`, `expect` or `panic!` in production Rust (this plan touches no Rust); no banned vocabulary (its list is in `AGENTS.md`, "Terminology"); no spec ids in comments.
- Before any UI edit, read in full: skill `nsh` with every file under its `references/`, and skill `nsh-design-guides` with `references/design-guides.md`. Exact TSX APIs live in `.nsh/types/nsh/*.d.ts`. Never edit `.nsh/`.
- NSH rules this plan relies on (all in `tsx.md` and `coding-guides.md`): a component body runs once; a derived value is a closure or `computed`, never an effect that copies one signal into another; an effect is for leaving the graph; `resource` keeps its value while it reloads; a handler attached in the same turn counts as handling a rejection (`tooling.md`, "Dev server and logs"), so a store function can attach a no-op catch to its own promise and callers can `void` it.
- Code exploration: codebase-memory commands through bash (`search_graph`, `get_code_snippet`, `trace_path`, `search_code`; run `<command> --help` once first). Read whole files with the `read` tool.
- Run bash commands bare: never pipe, filter or redirect their output. Never run `mise run dev:*` and never launch the app.
- A failing dependency (PostgreSQL refusing connections, a daemon down): investigate it (`docker compose ps`, daemon logs) and use the step `AGENTS.md` documents (`docker compose up -d --wait postgres`, `mise daemons start ...`). Never label it an environment problem and stop. Only a secret prompt or a missing host tool goes to the user.
- Tasks 4 to 14 form one group. The build is red inside the group because signatures change (clean cutover, no shims). Run no check inside the group. Run Checkpoint A once, after Task 14.
- Do not commit or push unless the user asks.

## Verified starting point

- `app/src/lib/api.ts:125-138` `apiSignal.set` writes the local signal, records the field in `ns.pending`, then `void flush()`. Nothing remembers which user action wrote it.
- `app/src/lib/api.ts:78-109` `flush` sends every pending field as one PATCH. On 409 (`:86-92`) it takes the server's revision and re-sends its own whole arrays over the newer state (`ns.pending = { ...changes, ...ns.pending }`), which overwrites other devices. On success (`:94-98`) it applies server fields only when they are not locally pending. On any other failure (`:99-105`) it re-queues and sets one global `apiError` string. `saving` (`:10`) is one global flag.
- `app/src/lib/api.ts:111-123` `retrySaving` reads the bootstrap, copies only the revisions, and flushes the local arrays: the same overwrite.
- `app/src/lib/api.ts:8`, `:53-72`, `app/App.tsx:133-146` `bootState` is a hand-set mirror of an async load. `app/App.tsx:116-125` shows one global "Retry saving" banner. `app/src/*/state.ts:528-534` `signOut` refuses while `saving()`.
- The server (`crates/pairidaezad/src/server.rs:132-161`) rejects unknown fields and the read-only `workspace.account` with 400, answers 409 with the full current document, replaces whole fields, and answers 200 without a revision bump for empty `changes`. `protocol` documents the same (`crates/protocol/src/lib.rs:92-103`). Nothing here changes.
- `app/src/*/state.ts` has 45 exported mutations. Creates return an id synchronously (`:343`, `:377`, `:442`, `:471`, `:599`, `:628`). `sendMessage` (`:660-671`) appends and then a `setTimeout` appends a canned reply.
- Ids: `crypto.randomUUID()` (UUID v4) at `app/src/*/state.ts:344`, `:378`, `:414`, `:443`, `:472`, `:600`, `:607`, `:629`, `:648`, `:664`, `:667`; ad hoc ids at `app/src/features/models/pages/Models.tsx:209`, `app/src/features/vault/pages/Vault.tsx:58`, and the sequence ids of `app/src/features/integrations/catalog.ts:219-224`.
- Installed NSH offers `crypto.randomUUID`, `randomBytes`, `randomInt` and `getRandomValues` (`.nsh/types/nsh/globals.d.ts:74`); there is no UUIDv7. The workspace `Cargo.toml:54` has `uuid` with `v7`, but `AGENTS.md:69` forbids editing `Cargo.toml` or `src/lib.rs` unasked.
- The harness (`.nsh/types/nsh/test.d.ts`): `open({ network })` routes are `StubResponse | (request) => StubResponse | Promise<StubResponse>`; `app.requests()` lists requests; `open({ host: {} })` gives `app.host.send(name, data)`, which the app hears with `host.on(name)`. A route that awaits a promise blocks the step that triggered it, and a `StubResponse.delay` takes real time on device targets, so neither holds an answer.
- `Button` has `busy` ("its action is running ... Presses still count; the app sets `disabled` as well") and `Input` has `readonly`; `AccessibilityState` has `busy` and `invalid`. There is no spinner element and none in `app/components/ui.tsx`.

## Problems to address

| # | Problem | Fixed by |
| --- | --- | --- |
| P1 | A write has no identity, no status and no rollback (`app/src/lib/api.ts:125-138`) | Tasks 2-4 |
| P2 | 409 and `retrySaving` overwrite other devices (`app/src/lib/api.ts:86-92`, `:111-123`) | Task 4 |
| P3 | One global `saving` flag and `apiError` string; one banner (`app/App.tsx:116-125`) | Tasks 3, 9, 14 |
| P4 | A failed write stays visible and is re-queued forever (`app/src/lib/api.ts:99-105`) | Task 4 |
| P5 | Creates return ids synchronously and assume success | Tasks 6-8 |
| P6 | UUID v4 and ad hoc ids | Tasks 1, 6-8 |
| P7 | Handlers script several steps and assume each succeeded (table "Procedural handlers") | Tasks 10-13 |
| P8 | `sendMessage` is a canned timer with no delivery state (`app/src/*/state.ts:660-671`) | Tasks 6, 13 |
| P9 | `bootState` mirrors an async load by hand | Tasks 4, 14 |
| P10 | Settings forms save each keystroke of a draft to the server (`app/src/features/memory/pages/Memory.tsx:123-217`, `Models.tsx`, `Voice.tsx`, `Computer.tsx:21-22`) | Task 8 |
| P11 | Dead exports and imperative scheduling (`setDefaultModel`, `setApprovalMode`, `restoreWorkspace`, `scheduleWake`) | Task 6 |
| P12 | Copied state repaired by hand after a delete (`currentSpace.set("personal")`, `selectedId.set(null)`, `panelRoutineId.set(null)`, `opened.set(null)`) | Tasks 6, 8, 11 |

## Data shapes

### Names

- **Replica**: one per namespace. Confirmed state, revision, queue, visible state.
- **Operation** (`Op`): a pure function over a namespace's state, with an identity. It lives in a replica's queue.
- **Ledger**: one signal, `operations`, holding plain records of the operations that are pending or failed. The UI reads only the ledger.
- **Registry**: follow-ups declared once per operation kind (`onConfirmed`).

Files: `app/src/lib/id.ts` (identity), `replica.ts` (pure functions, imports nothing from `nsh`, `auth` or the app, so a test file can import it without loading the native module), `app/src/lib/ops.ts` (ledger, errors, registry, selectors), `app/src/lib/api.ts` (namespaces, queue pump, transport, bootstrap). `app/src/*/state.ts` holds the workspace operations.

### Operation (`replica.ts`)

```ts
export type Fields = Record<string, unknown>;
export type OpMode = "optimistic" | "pessimistic";

export interface Op<S extends Fields> {
  /** Identity of one dispatch: `newId()`. A retry keeps it. */
  readonly id: string;
  /** `domain.verb`: what the user did. The key of the registry, the ledger and the tests. */
  readonly kind: string;
  /** The id a control is keyed by: an entity id. For a create, the id of its container ("" at the root). */
  readonly target: string;
  readonly mode: OpMode;
  /** Every field `apply` may change. The PATCH body can name only these. */
  readonly fields: readonly (keyof S & string)[];
  /** An assignment (the later one wins): replaces a queued op with the same key that is not in flight. */
  readonly coalesce?: string;
  /** Offered again after a failure. `apply` must then be idempotent. */
  readonly retryable?: boolean;
  /** Pure. The same state gives the same result, and a field it leaves alone keeps its reference. */
  apply(state: S): S;
}
```

Rules every `apply` obeys: it never reads a signal, the clock or a random source (ids and times are chosen before dispatch and captured); it is safe to run again over a state that already has its effect when `retryable`; an operation belongs to exactly one namespace.

The pure helpers of `replica.ts`, in full:

```ts
export const sameJson = (a: unknown, b: unknown) => a === b || JSON.stringify(a) === JSON.stringify(b);

/** `ops` applied in order over `base`. Changing a field an op did not declare is a programmer error. */
export function replay<S extends Fields>(ops: readonly Op<S>[], base: S): S {
  let state = base;
  for (const op of ops) {
    const next = op.apply(state);
    for (const key of Object.keys(next)) {
      if (next[key] !== state[key] && !(op.fields as readonly string[]).includes(key)) throw new Error(`${op.kind} changed undeclared field ${key}`);
    }
    state = next;
  }
  return state;
}

/** The visible state: the optimistic ops replayed over the confirmed state. */
export const visibleState = <S extends Fields>(queue: readonly Op<S>[], confirmed: S): S =>
  replay(queue.filter((op) => op.mode === "optimistic"), confirmed);

/** The PATCH body of one op: each declared field it changed, whole. Empty when it changes nothing. */
export function changeset<S extends Fields>(op: Op<S>, confirmed: S): Partial<S> {
  const next = replay([op], confirmed);
  const changes: Partial<S> = {};
  for (const key of op.fields) if (!sameJson(next[key], confirmed[key])) changes[key] = next[key];
  return changes;
}

/** Server state over the current one, keeping the reference of every field whose value is unchanged. Fields the namespace does not declare are ignored. */
export function mergeState<S extends Fields>(current: S, server: Record<string, unknown>): S {
  const next = { ...current };
  for (const key of Object.keys(current) as (keyof S & string)[]) {
    if (key in server && !sameJson(server[key], current[key])) next[key] = server[key] as S[typeof key];
  }
  return next;
}

/** `entry` appended to `queue`; an unsent entry with the same `coalesce` key is replaced in place and returned. */
export function enqueue<Q extends { op: Op<any> }>(queue: readonly Q[], entry: Q, inflightId: string | null): { queue: Q[]; replaced?: Q } {
  const key = entry.op.coalesce;
  const at = key === undefined ? -1 : queue.findIndex((q) => q.op.coalesce === key && q.op.id !== inflightId);
  if (at === -1) return { queue: [...queue, entry] };
  const next = [...queue];
  next[at] = entry;
  return { queue: next, replaced: queue[at] };
}
```

`sameJson` is a `JSON.stringify` comparison: two equal values with different key order compare unequal, which costs one redundant field in a PATCH and never a wrong result. `// shortcut: ...` comment it; upgrade to a stable stringify when profiling shows it.

### Replica (`app/src/lib/api.ts`)

```ts
interface Queued<S extends Fields> {
  op: Op<S>;
  /** What the caller's promise resolves with once confirmed. */
  result: unknown;
  settlers: { resolve(value: unknown): void; reject(error: OperationError): void }[];
}

interface Replica<S extends Fields> {
  readonly name: string;                         // the namespace, the URL segment of the PATCH
  loaded: boolean;                               // a document was adopted
  revision: number;                              // of `confirmed`
  generation: number;                            // +1 on every adopt: lets a response tell it is stale
  epoch: number;                                 // +1 on reset (sign-out): responses of an older epoch are dropped
  inflight: string | null;                       // id of the op whose PATCH is in flight
  readonly confirmed: Signal<S>;                 // the server's state at `revision`
  readonly queue: Signal<readonly Queued<S>[]>;  // pending ops, oldest first; the head is sent first
  readonly visible: Accessor<S>;                 // computed(() => visibleState(queue ops, confirmed()))
}

export interface Namespace<S extends Fields> {
  /** One field of the visible state (tracked where read). A computed: it notifies only when that field's reference changes. */
  field<K extends keyof S & string>(key: K): Accessor<S[K]>;
  /** Dispatches an operation; resolves with `result` once confirmed. */
  run<R = void>(spec: RunSpec<S, R>): Promise<R>;
}
export function defineNamespace<S extends Fields>(name: string, initial: S): Namespace<S>;
```

`RunSpec<S, R>` is `Omit<Op<S>, "id" | "target"> & { target?: string; result?: R; payload?: unknown }`: the layer adds the id, defaults `target` to `""`, and keeps `payload` (JSON) on the ledger record.

`defineNamespace` registers the replica in a module map at module load. Every page module is imported statically before `mount(App)` runs, so every namespace is registered before the first bootstrap response arrives. The keys of `initial` are the required fields: bootstrap fails if a document lacks one (the check at `app/src/lib/api.ts:37-41` today).

`visible` is a `computed`, not a copied signal. `field(key)` is `computed(() => visible()[key])`. Because `apply` keeps the reference of a field it does not change and `mergeState` keeps the reference of an unchanged server field, a list that depends on `chats` does not recompute when `messages` changes.

`// shortcut: replaying the queue is O(queue length x apply cost) per change. The queue holds the unsent ops plus one in flight; coalescing bounds it. Upgrade to a memoised fold if a profile shows it.`

### Ledger (`app/src/lib/ops.ts`)

```ts
export type OpKind = string;
export interface OpRef { kind: OpKind | readonly OpKind[]; target?: string }   // a list matches any of its kinds; an omitted target matches every target

export type OperationErrorCode =
  | "network"           // fetch rejected
  | "http"              // a status other than 2xx and 409
  | "conflict"          // 409 three times in a row
  | "unauthorized"      // 401 that a token refresh did not cure
  | "signed-out"        // dispatched with no session
  | "invalid-response"  // a 2xx body that is not a document
  | "rejected"          // refused before sending (a precondition the store checks)
  | "failed";           // a tracked non-document action threw

export interface OpRecord {            // plain data: JSON-safe, no functions
  readonly id: string;
  readonly kind: OpKind;
  readonly target: string;
  readonly mode: OpMode;
  readonly status: "pending" | "failed";
  readonly error?: { code: OperationErrorCode; status?: number };
  readonly retryable: boolean;
  readonly payload?: unknown;
  readonly at: number;                 // Date.now() at dispatch
}

export class OperationError extends Error {
  readonly name = "OperationError";
  constructor(readonly code: OperationErrorCode, readonly op: OpRecord, readonly status?: number, options?: { cause?: unknown }) { super(code, options); }
}

export const operations: Accessor<readonly OpRecord[]>;       // the ledger (read only)
export const pendingOp: (ref: OpRef) => OpRecord | undefined;  // tracked where read
export const failedOp: (ref: OpRef) => OpRecord | undefined;
export const isPending: (ref: OpRef) => boolean;
export const anyPending: () => boolean;
export function dismiss(id: string): void;                     // removes a failed record
export function retry(id: string): void;                       // re-enqueues a failed, retryable op under the same id
export function failureMessage(record: OpRecord): string;
export function onConfirmed<R>(owner: string, kind: OpKind, fn: (result: R, record: OpRecord) => void): void;
export function track<T>(ref: OpRef, work: () => Promise<T>): Promise<T>;   // a non-document action in the ledger (sign out)
export function reject(ref: OpRef, code: OperationErrorCode): Promise<never>; // a failed record with no network
```

Ledger rules:

- A record exists from dispatch until the operation is confirmed (the record is removed) or fails (the record becomes `failed` and stays).
- A new dispatch of the same kind and target removes the earlier failed record of that kind and target. A confirmed dispatch does too.
- `dismiss(id)` removes a failed record. `reset` (sign-out) empties the ledger.
- `onConfirmed(owner, kind, fn)` registers by `(owner, kind)`: a second registration with the same pair replaces the first, so a hot update never doubles a follow-up. `fn` runs once per confirmed operation, after the confirmed state was adopted (so it reads the new state), in dispatch order. An operation that changes nothing is confirmed at once.
- Only `app/src/lib/api.ts` writes the ledger, through functions `app/src/lib/ops.ts` exports for it (`recordPending`, `recordConfirmed`, `recordFailed`). UI code reads selectors only.

Failure copy (`failureMessage`; sentence case, full sentences end with a period, no status codes, `design-guides.md:1463-1488`):

| Code | Message |
| --- | --- |
| `network` | Couldn't save. Check your connection and try again. |
| `http`, `invalid-response`, `failed` | Couldn't save. Try again. |
| `conflict` | This changed on another device. Try again. |
| `unauthorized`, `signed-out` | Authentication failed. Try again. |
| `rejected` | The kind's own line from `kindMessages`, else "Couldn't do that. Try again." |

`kindMessages` (one table in `app/src/lib/ops.ts`) overrides the line for one kind: `session.signOut` is "Couldn't log out. Try again."; `plugin.preview` is "Could not preview plugin" (the existing line, `forms.tsx:39`).

### Flow rules (`app/src/lib/api.ts`)

Dispatch, `namespace.run(spec)`:

1. No session user: return `reject(spec, "signed-out")`.
2. Build the op with `id = newId()`.
3. A pessimistic op with a pending record of the same kind and target: return that record's promise. A double press never makes a second op.
4. Remove failed records of the same kind and target.
5. `enqueue` (coalescing an unsent same-key op; the replaced op's settlers move to the new entry, so both promises settle together).
6. In one `batch`: write the queue and add a pending record (or replace the coalesced one).
7. `pump(replica)`.
8. Return the promise. Attach `promise.catch(() => {})` to it first, so a caller that does not await it is not an unhandled rejection; a caller that awaits it still sees the rejection.

`pump(replica)`, one op per PATCH, one PATCH in flight per replica:

```
if inflight or no session user or queue empty: return
head = queue[0]; epoch = replica.epoch; rebases = 0
loop:
  changes = changeset(head.op, confirmed())
  if changes is empty:                      # nothing to say to the server
      confirm(head, no adopt); break
  inflight = head.op.id; started = replica.generation      # `started`: what `adopt` compares this response against
  response = await PATCH { revision: replica.revision, changes }    # fetch rejects: fail(head, "network"); break
  if epoch changed: return                  # a sign-out reset the replica meanwhile
  200 with a document:   confirm(head, adopt(doc)); break
  409 with a document:   adopt(doc)          # accepted or ignored as stale
                         rebases += 1
                         if rebases > MAX_REBASES (3): fail(head, "conflict"); break
                         continue           # recompute `changes` over the new confirmed state
  401:                   fail(head, "unauthorized"); break
  other status:          fail(head, "http", status); break
  2xx or 409 body that is not a document: fail(head, "invalid-response"); break
inflight = null
pump(replica)                               # the next op
```

- `adopt(doc)`: accept `doc` only when `replica.generation === started` or `doc.revision > replica.revision`. Accepting sets `revision`, sets `confirmed` to `mergeState(confirmed(), doc.state)`, marks `loaded`, and adds 1 to `generation`. A document that is not accepted is ignored; the op still settles by the rules below. A server that restarted (a lower revision, no adopt in between) is accepted: the server is authoritative.
- `confirm(head, ...)`: in one `batch`, remove `head` from the queue and its record from the ledger; then resolve its settlers with `result`, then run the registry callbacks.
- `fail(head, code, status?)`: in one `batch`, remove `head` from the queue and mark its record `failed`; the visible state recomputes without it (the rollback) and the ops behind it stay. Reject its settlers with `new OperationError(code, record, status)`. A retryable op's `Queued` stays in a private map so `retry(id)` can enqueue it again.
- A PATCH carries one op. Its failure is therefore attributed to exactly that op, and a later edit is never lost with it. `// shortcut: N queued ops are N sequential round trips, each carrying its whole fields; upgrade to batching consecutive ops of one field if queue depth ever shows in use.`

How the field-level PATCH body is built from the ops. The server replaces whole fields, so the body names each field the head op changed, with that field's complete new value, computed from the confirmed state alone:

```
confirmed.chats = [A(unpinned), B(unpinned)]      revision 4
queue          = [pin B, rename A]                (both optimistic; visible = both applied)
body 1 = { revision: 4, changes: { chats: [A(unpinned), B(pinned)] } }      # only `pin B` applied over confirmed
200 -> revision 5, confirmed.chats = [A, B(pinned)]; queue = [rename A]
body 2 = { revision: 5, changes: { chats: [A(renamed), B(pinned)] } }
```

Another device edited `chats` meanwhile (revision 4 became 5 on the server, with C added). Body 1 answers 409 with `chats = [A, B, C]`; the client adopts it and recomputes body 1 as `chats = [A, B(pinned), C]` at revision 5. The other device's C survives. That is the rebase.

Bootstrap (`GET /api/data/bootstrap`) and refresh use `adopt` with `started` taken when the request was sent: a snapshot that arrives after a newer response is ignored.

`reset()`: on sign-out (an effect in `app/src/lib/api.ts` on `sessionUser()` becoming null) every replica gets `epoch + 1`, an empty queue, its initial `confirmed`, `loaded = false`, `inflight = null`; the ledger is emptied; unresolved promises reject with `signed-out`.

### Identity (`app/src/lib/id.ts`)

NSH offers only `crypto.randomUUID` (v4). The plan writes UUIDv7 (RFC 9562: 48-bit Unix milliseconds, then random bits) with `Date.now` and `crypto.getRandomValues`, once:

```ts
/** A UUID version 7: Unix time in milliseconds, then random bits. Ordered by millisecond; not monotonic inside one. */
export function newId(): string {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  let time = Date.now();
  for (let i = 5; i >= 0; i -= 1) {
    bytes[i] = time % 256;
    time = Math.floor(time / 256);
  }
  bytes[6] = (bytes[6] & 0x0f) | 0x70;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}
```

Every id the app mints (entities, messages, operations, invite links) calls `newId()`. See "Open decisions" for the alternatives.

### Bootstrap as a resource (`app/src/lib/api.ts`)

```ts
const bootRequest = signal(0);
/** The workspace load: `{ signedIn }` once a load ended. Retry is `boot.refetch()`; a new sign-in is `reloadBoot()`. */
export const boot = resource(bootRequest, async (_request, { signal: abort }) => {
  if (!(await loadSessionToken())) { sessionUser.set(null); return { signedIn: false }; }
  const response = await request("/api/data/bootstrap", "GET", undefined, abort);
  if (response.status === 401) { sessionUser.set(null); return { signedIn: false }; }
  if (!response.ok) throw new Error("bootstrap");
  // parse, validate every namespace (missing field: throw), then adopt all in one batch and set the user;
  // check `abort.aborted` after each await: a superseded load changes nothing.
  return { signedIn: true };
});
export const reloadBoot = () => bootRequest.update((n) => n + 1);
export const bootStage = (): "loading" | "error" | "ready" =>
  boot() === undefined ? (boot.state() === "errored" ? "error" : "loading")
  : boot.loading() && sessionUser() === null ? "loading" : "ready";
```

- All documents are validated before any is adopted, so a malformed namespace never half-loads (the existing rule).
- `boot.refetch()` is also the refresh: it keeps the shell mounted (`boot()` keeps its value) and adopts through the stale-response guard. A failed refresh leaves the workspace shown.
- `bootStage` replaces `bootState`; `apiError`, `saving`, `loadApi` and `retrySaving` are deleted.
- `authenticatedRequest(path, method, body, signal?)` in `app/src/lib/auth.ts` gains an optional fourth argument, `signal`, passed to `fetch`.
- `finishSignIn(url, onSignedIn)` receives `async () => reloadBoot()`.
- Copy: the error screen says "Couldn't load your workspace. Check your connection and try again." with a Retry button (`TextButton busy={boot.loading()}`).
- `// If a module-level resource does not start in the headless runtime, create it in the body of App and keep its handle in a module variable.` Verify in Task 4.

## Declarative UI

### Pattern

A control names the operation it starts, as an `OpRef`, and derives its state from the ledger:

```tsx
<TextButton label="Create" variant="primary" busyLabel="Creating…" op={{ kind: "bot.create" }} onPress={create} />
<FailureNote kind="bot.create" />
```

- Busy (pessimistic ops): `isPending(op)` is true. The control is disabled, shows `busyLabel`, and sets `busy` for screen readers. Inputs of the form are `readonly` while it is pending, so the user's text is kept. A `Dialog` gets `closeOnEscape={!pending()}` and `closeOnBackdropPress={!pending()}`: a decision the system needs at once is a prop (`coding-guides.md`, "Events, commands, and focus").
- Error: `FailureNote` reads `failedOp(ref)` and shows `failureMessage` in a `role="alert"` line with "Dismiss" (`dismiss(id)`) and, when `record.retryable`, "Try again" (`retry(id)`).
- Optimistic ops show no busy state (`design-guides.md:860-862`). They show the `FailureNote` after a rollback; the control already shows the confirmed value again.
- A list row dims (`opacity-60`) while an operation on its id is pending: `isPending({ kind: "chat.delete", target: id })`.
- Follow-ups: a registered `onConfirmed` callback, one per owner and kind (table below), or a derived value.

### Components (`app/components/ui.tsx`, `app/components/settings.tsx`)

| Component | Change |
| --- | --- |
| `TextButton` | add `op?: OpRef`, `busyLabel?: string`. `busy` is true while a pessimistic operation of `op` is pending (`pendingOp(op)?.mode === "pessimistic"`; an optimistic one never dims a control); `disabled` is `props.disabled \|\| busy`; the label shows `busyLabel` while busy; the `Button` gets `busy`. |
| `IconButton` | add `op?: OpRef`; busy (as `TextButton` defines it) disables it and sets `busy`. |
| `MenuRow` | add `disabled?: boolean` (passed to `MenuItem`, `base.d.ts:4308`) and `op?: OpRef` (busy disables). |
| `SwitchRow` | add `op?: OpRef`; a pending pessimistic operation disables it. |
| `FailureNote` (new) | `(props: OpRef & { class?: string })`. Renders nothing without a failed record. |
| `SettingsRow` | add `op?: OpRef`: renders `FailureNote` under its content and dims while a pessimistic operation of `op` is pending. |
| `Segmented`, `SelectField`, `SwitchSetting` | add `disabled?: boolean` (`Toggle`, `Select` and `Switch` all take `disabled`). The caller passes `isPending(op)` for a pessimistic setting. |

Correction (2026-11-28): a spinner is added. The Design Guides list `Spinner` in the app's `ui` core set, and NSH runs a native `spin` keyframe animation (`animationName: "spin"`, `reduceMotion()`). `Spinner` in `app/components/ui.tsx` turns a Lucide `loader-circle`; busy `TextButton`s show it before the label, busy `IconButton`s and `MenuRow`s in place of the icon, a busy `SettingsRow` before its control. Controls that share one operation slot read the op's `payload` so only the pressed one spins.

### Registered follow-ups (`onConfirmed(owner, kind, fn)`)

| Owner file | Kind | What runs |
| --- | --- | --- |
| `app/src/app/nav.ts` | `bot.create` | `newBotOpen.set(false)`; close the Integrations overlay if it is open; `openChat(bot.id)` |
| `app/src/app/nav.ts` | `group.create` | `openChat(group.id)` (it replaces the stack, so the New group panel closes) |
| `app/src/app/nav.ts` | `space.create` | `setCurrentSpace(space.id)`; `newSpaceOpen.set(false)` |
| `app/src/app/nav.ts` | `section.create`, `section.rename` | `sectionDialog.set(null)` |
| `app/src/app/nav.ts` | `space.leave`, `space.delete` | `spaceSettingsId.set(null)` |
| `app/src/app/nav.ts` | `routine.add` | `panelRoutineId.set(routine.id)` |
| `app/src/*/state.ts` | `message.send` | the fake responder (see "sendMessage") |
| `app/src/features/skills/Skills.tsx` | `skill.create` | `edit(skill)` |
| `app/src/features/skills/Skills.tsx` | `skill.save`, `skill.delete` | `closeEditor()` |
| `app/src/features/spaces/SpaceSettings.tsx` | `space.invite` | `Clipboard.writeText(link)` |
| `app/src/features/integrations/components/forms.tsx` | `source.add` | `credential.set("")`; `showManage()` |
| `app/src/features/integrations/components/forms.tsx` | `plugin.preview` | `go({ name: "plugin", source })` |
| `app/src/features/computer/pages/Computer.tsx` | `computer.saveProvider` | `saved.set(true)` |
| `app/src/features/memory/pages/Memory.tsx` | `memory.connect` | `apiKey.set("")`; `adding.set(false)` |
| `app/src/features/models/pages/Models.tsx` | `model.connect` | `key.set("")`; `active.set("")` |
| `app/src/features/models/pages/Models.tsx` | `model.disconnect` | `active.set("")` |
| `app/src/features/vault/pages/Vault.tsx` | `vault.save` | `draft.set(null)` |
| `app/src/features/voice/pages/Voice.tsx` | `voice.connect`, `voice.disconnect` | `apiKey.set("")` |

Derived instead of scripted (no write at all):

- `currentSpaceId` becomes `spaceById(currentSpace()) ? currentSpace() : "personal"`, so deleting or leaving the current space needs no `currentSpace.set("personal")` (`app/src/*/state.ts:407`, `:435`).
- The Artifacts preview is already `allArtifacts().find(id === selectedId())`; delete `selectedId.set(null)` (`Artifacts.tsx:63`).
- The routine editor is already `routineById(panelRoutineId())`; delete `panelRoutineId.set(null)` (`BotPanel.tsx:94`).
- Vault detail: replace the `opened()` test by `current()` in `VaultSettings`, and delete `opened.set(null)` (`Vault.tsx:113`).
- The Integrations connector page leaves when its app is not connected: one `effect` in `app/src/features/integrations/route.ts` that pops `stack` while its top route is `connector` and `!isConnected(id)` (the same shape as the existing effect in `app/src/app/nav.ts` that drops stale routes). It replaces `leaveIfGone` (`connector.tsx:12-14`, `:31`, `:52`).
- The colour scheme follows `appearance`: `effect(() => setColorScheme(currentAppearance()))` in `app/src/*/state.ts` replaces `setColorScheme` in `setAppearance` (`:297`) and `restoreWorkspace` (`:259-265`).
- The snooze wake timer is one effect. It replaces `scheduleWake`, the loop in `restoreWorkspace`, and `clock.set(Date.now())` in `snoozeChat`:

```ts
effect(() => {
  const now = clock();
  const next = Math.min(...chats().flatMap((c) => (c.snoozedUntil != null && c.snoozedUntil > now ? [c.snoozedUntil] : [])));
  if (!Number.isFinite(next)) return;
  const id = setTimeout(() => clock.set(Math.max(Date.now(), next)), Math.min(2147483647, Math.max(0, next - Date.now())));
  cleanup(() => clearTimeout(id));
});
```

## Store API

### Rules

- Every mutation returns `Promise<T>`. `T` is `void`, or the entity a create made, or the value a pessimistic op produced (the invite link). The promise resolves after confirmation and rejects with `OperationError`.
- A function is `namespace.run({ kind, target, mode, fields, apply, ... })` and nothing else. It builds ids, times and entities before dispatch and captures them in `apply`.
- Class (`coding-guides.md:820-826`). **Optimistic**: a reversible, predictable setting or a flag on one entity, with an undo in the UI. **Pessimistic**: a create (its id is shown only once it exists), a delete, a removal, an install, a permission, a credential, anything that changes what bots may do, anything whose result the client cannot predict.
- Text fields commit per keystroke as today and are optimistic with a `coalesce` key (the latest text wins in the queue). See "Open decisions".
- Retry: only `message.send` is `retryable` (its `apply` appends when absent, so it is idempotent). The others are not offered "Try again"; the user repeats the action. Failure of the response can hide a write the server did apply; the next refresh shows the server's truth. State that in `app/src/lib/ops.ts` as a comment.
- A guard that returns early today (a blank name, the default space) stays a guard before dispatch and resolves immediately.
- Local UI state is not a server interaction and stays synchronous: `setCurrentSpace`, `sidebarCollapsed`, drafts, searches, dialogs.

### A. `app/src/*/state.ts` (namespace `workspace`)

State type: the existing exported interfaces. Fields kept: `bots, chats, routines, pages, sections, spaces, organizations, activeOrganizationId, runs, skills, artifacts, preferences, appearance, messages, unreadMarkers`. Fields dropped from the client (no reader, the server still has them): `account`, `defaultModel`, `approvalMode`.

| Today (`app/src/*/state.ts`) | New | Kind (target) | Mode | Callers |
| --- | --- | --- | --- | --- |
| `setPreference` `:235` | `setPreference(key, value): Promise<void>` | `preference.set` (key); coalesce per key | optimistic; `letBotsUseComputer` pessimistic (it grants access) | `Settings.tsx:122,141,151,157,158,159,163,171,250` |
| `setAppearance` `:295` | `Promise<void>` | `appearance.set` | optimistic | `Settings.tsx:111` |
| `markOpened` `:314` | `Promise<void>`; the "nothing changes" guard returns a resolved promise | `chat.open` (id) | optimistic | `app/src/app/nav.ts:221,254` |
| `setChatPinned` `:308` | `Promise<void>` | `chat.pin` (id); coalesce | optimistic | `chatActions.tsx:81` |
| `setChatUnread` `:309` | `Promise<void>` | `chat.unread` (id); coalesce | optimistic | `chatActions.tsx:86` |
| `setChatArchived` `:310` | `Promise<void>` | `chat.archive` (id); coalesce | optimistic | `app/src/app/nav.ts` (`archiveChat`), `shelves.tsx:73,74` |
| `setChatSection` `:311` | `Promise<void>` | `chat.section` (id); coalesce | optimistic | `chatActions.tsx:94,101`; `roster.tsx:123` |
| `markMessageUnread` `:326` | `Promise<void>` | `message.markUnread` (message id) | optimistic | `message.tsx:101` |
| `snoozeChat` `:334` | `Promise<void>`; scheduling removed | `chat.snooze` (id); coalesce | optimistic | `app/src/app/nav.ts` (`snoozeAndLeave`), `chatActions.tsx:126`; `shelves.tsx:63` |
| `reorderChat` `:350` | `Promise<void>` | `chat.reorder` (source id) | optimistic; not retryable | `roster.tsx:79,122` |
| `createSection` `:343` | `createSection(name, options?: { spaceId?: string; chatId?: string }): Promise<Section>`; the chat assignment is part of the same `apply` | `section.create` (space id) | pessimistic | `SectionDialog.tsx:15` (and `:16` folds in) |
| `renameSection` `:536` | `Promise<void>` | `section.rename` (id) | pessimistic (dialog commit) | `SectionDialog.tsx:13` |
| `deleteSection` `:541` | `Promise<void>` | `section.delete` (id) | pessimistic | `roster.tsx:200` |
| `setCurrentSpace` `:371` | unchanged, synchronous | local | n/a | `roster.tsx:174`; `sidebar/state.ts:38`; registry |
| `createSpace` `:377` | `Promise<Space>`; no `currentSpace.set` | `space.create` ("") | pessimistic | `NewSpace.tsx:18` |
| `renameSpace` `:389` | `Promise<void>` | `space.rename` (id); coalesce | optimistic | `SpaceSettings.tsx:41` |
| `deleteSpace` `:394` | `Promise<void>`; no `currentSpace.set` | `space.delete` (id) | pessimistic | `SpaceSettings.tsx:103`; `roster.tsx:136` |
| `createInvite` `:412` | `Promise<string>` (the link) | `space.invite` (space id) | pessimistic; not retryable | `SpaceSettings.tsx:71` |
| `cancelInvites` `:417` | `Promise<void>` | `space.cancelInvites` (space id) | pessimistic | `SpaceSettings.tsx:69` |
| `removeMember` `:421` | `Promise<void>` | `space.removeMember` (`spaceId:memberId`) | pessimistic | `SpaceSettings.tsx:82` |
| `leaveSpace` `:426` | `Promise<void>`; no `currentSpace.set` | `space.leave` (id) | pessimistic | `SpaceSettings.tsx:95` |
| `createGroup` `:442` | `Promise<Chat>` | `group.create` (space id) | pessimistic | `NewGroup.tsx:23` |
| `joinGroup` `:450` | `Promise<void>`; `apply` ignores a bot already in the group | `group.join` (group id) | pessimistic (no undo in the UI) | `roster.tsx:124` |
| `createSkill` `:471` | `Promise<Skill>` | `skill.create` ("") | pessimistic | `Skills.tsx:107` |
| `saveSkill` `:481` | `Promise<void>` | `skill.save` (id) | pessimistic | `Skills.tsx:35` |
| `deleteSkill` `:491` | `Promise<void>` | `skill.delete` (id) | pessimistic | `Skills.tsx:41` |
| `deleteArtifact` `:500` | `Promise<void>` | `artifact.delete` (id) | pessimistic | `Artifacts.tsx:64` |
| `switchOrganization` `:508` | `Promise<void>` | `organization.switch` (id) | optimistic | `AccountMenu.tsx:55` |
| `renameOrganization` `:509` | `Promise<void>` | `organization.rename` (id); coalesce | optimistic | `Settings.tsx:206` |
| `deleteOrganization` `:513` | `Promise<void>` | `organization.delete` (id) | pessimistic | `Settings.tsx:224` |
| `signOut` `:528` | `signOut(): Promise<void>` through `track({ kind: "session.signOut" }, signOutSession)`; no `saving()` check | `session.signOut` | tracked | `AccountMenu.tsx:72` |
| `clearHistory` `:549` | `Promise<void>` | `chat.clearHistory` (id) | pessimistic | `chatActions.tsx:58` |
| `deleteChat` `:555` | `Promise<void>` | `chat.delete` (id) | pessimistic | `chatActions.tsx:70`; `shelves.tsx:75` |
| `createBot` `:599` | `createBot(spec: { name: string; color: string; instructions?: string }): Promise<Bot>` | `bot.create` ("") | pessimistic | `NewBot.tsx:17`; `templates.tsx:84` (and `:85` folds in) |
| `updateBot` `:615` | `Promise<void>` | `bot.update` (id); coalesce on id and the patch's keys | optimistic | `BotPanel.tsx:45,52,62,77,248` |
| `updateRoutine` `:623` | `Promise<void>` | `routine.update` (id); coalesce on id and keys | optimistic | `BotPanel.tsx:103,108,115,117` |
| `addRoutine` `:628` | `Promise<Routine>` | `routine.add` (bot id) | pessimistic | `BotPanel.tsx:168` |
| `removeRoutine` `:638` | `Promise<void>` | `routine.remove` (id) | pessimistic | `BotPanel.tsx:93` |
| `runRoutine` `:643` | `Promise<void>` | `routine.run` (id) | pessimistic; not retryable | `BotPanel.tsx:140` |
| `sendMessage` `:660` | `sendMessage(chatId, text, reply?): Promise<Message>` | `message.send` (message id) | optimistic; `retryable` | `app/src/features/conversations/composer-state.ts` (`sendDraft`) |
| `answerAsk` `:673` | `Promise<void>` | `ask.answer` (message id) | pessimistic | `ask.tsx:88,128,158` |
| `reactToMessage` `:683` | `Promise<void>` | `message.react` (message id) | optimistic; not retryable | `message.tsx:77` |
| `restoreWorkspace` `:259` | deleted (derived effects, above) | | | `app/App.tsx:31` |
| `setDefaultModel` `:300`, `currentDefaultModel` `:293`, `setApprovalMode` `:594`, `currentApprovalMode` `:592`, `isSignedIn` `:527` | deleted: no caller (grep of the whole repository found only the definitions) | | | none |

`createBot`'s `apply` appends the bot, its chat (`time: "Now"`, `preview: "New bot"`) and its first greeting message in one step, as `app/src/*/state.ts:599-612` does. A template passes `instructions`, so a template creates a bot in one operation instead of `createBot` then `updateBot`.

### B. `app/src/features/integrations/catalog.ts` (namespace `integrations`) and `templates-data.ts` (namespace `templates`)

`apps`, `plugins`, `presets`, `servers`, `sources` and the other `apiSignal` fields become `integrations.field(...)` accessors with the same exported names (readers do not change). `previewFixture`, `mcpDirectory`, `previews`, `connectedIds`, `accounts`, `installs`, `assigned` stay module-private fields. `templates` becomes `templatesNs.field("templates")`.

| Today (`catalog.ts`) | New | Kind (target) | Mode | Callers |
| --- | --- | --- | --- | --- |
| `previewGithub` `:127` | `previewPlugin(url): Promise<string>`; a known plugin resolves at once; an unknown repo returns `reject({ kind: "plugin.preview", target: source }, "rejected")` | `plugin.preview` (source) | pessimistic | `forms.tsx:18` |
| `connectApp` `:142` | `Promise<void>` | `app.connect` (id) | pessimistic | `parts.tsx:73` |
| `uninstallApp` `:150` | `Promise<void>` | `app.uninstall` (id) | pessimistic | `connector.tsx:30` |
| `addAccount` `:155` | `Promise<void>` | `account.add` (app id) | pessimistic; not retryable | `connector.tsx:61` |
| `renameAccount` `:159` | `Promise<void>` | `account.rename` (`id:index`); coalesce | optimistic | `connector.tsx:43` |
| `removeAccount` `:163` | `Promise<void>`; the last account uninstalls in the same `apply` | `account.remove` (`id:index`) | pessimistic | `connector.tsx:51` |
| `setPart` `:180` | `Promise<void>` | `plugin.setPart` (source) | pessimistic | `plugin.tsx:96,162,170` |
| `signIn` `:190` | `signInPlugin(source, servers: string[]): Promise<void>` | `plugin.signIn` (source) | pessimistic | `plugin.tsx:56`; `manage.tsx:47` (one operation, not one per server) |
| `assign` `:215` | `Promise<void>`; `apply` ignores a key already present | `bot.assignServer` (bot id) | pessimistic | `plugin.tsx:70` |
| `addServer` `:227` | `Promise<void>` (id from `newId()`) | `server.add` ("") | pessimistic | `forms.tsx:167` |
| `addSource` `:230` | `Promise<void>` (id from `newId()`) | `source.add` ("") | pessimistic | `forms.tsx:81` |
| `removeSource` `:232` | `Promise<void>` | `source.remove` (id) | pessimistic | `manage.tsx:16` |
| `nextId` `:219-224` | deleted | | | |

### C. Settings pages (state is declared in each page file today)

Each page defines its namespace once with `defineNamespace(name, initial)` (initial values are today's `apiSignal` defaults) and reads `ns.field(...)`. Draft state that the page owns stays a local `signal`, created in the component body (so it starts from the stored value each time the page opens, and a body never writes a signal).

| Page (namespace) | Today | New operation (kind) | Mode |
| --- | --- | --- | --- |
| `Approvals.tsx` (`approvals`) | `mode.set` `:45` | `approvals.setMode` | pessimistic: it decides when bots ask before acting |
| | `rules.update` `:61` add, `:96` effect, `:102` remove | `approvals.addRule`, `approvals.setRuleEffect`, `approvals.removeRule` (tool) | pessimistic (same reason) |
| `Computer.tsx` (`computer`) | body writes `:21-22`; Save `:56-68` (`storedProvider.set`, `storedValues.set`, `saved.set`) | `computer.saveProvider` writes both fields in one `apply`; drafts are `signal(storedProvider())` in the body | pessimistic |
| | `allowed.set` `:80` | `computer.setAllowed` | pessimistic (grants access) |
| | `devices.update` `:90` | `computer.removeDevice` (id) | pessimistic |
| `Memory.tsx` (`memory`) | form fields as `apiSignal` written per keystroke `:97-217`; `connect()` `:35-52`; `connected.set(null)` `:264`; `scope.set` `:64` | the form fields become local draft signals; `memory.connect` writes `provider, scope, mode, baseUrl, workspace, userPeer, endpoint, brainLabel, allowWrites, connected` in one `apply` (the API key is never stored) | pessimistic |
| | | `memory.disconnect` | pessimistic |
| | | `memory.setScope` | optimistic |
| `Models.tsx` (`models`) | `mainModel/approvalModel/computerModel.set` `:91-93` | `model.setRole` (role) | optimistic |
| | Save `:130-143` | `model.saveConnection` (id) | pessimistic |
| | Connect `:200-215`, id at `:209` | `model.connect` (provider id); id from `newId()` | pessimistic |
| | `disconnect()` `:45-62` | `model.disconnect` (id): one `apply` removes the connection and resets the three roles that named it | pessimistic |
| `Vault.tsx` (`vault`) | `save()` `:73-100`, id at `:58`; `remove()` `:101-114` | `vault.save` (id), `vault.remove` (id); id from `newId()` | pessimistic |
| `Voice.tsx` (`voice`) | `connect` `:23-28`, `disconnect` `:29-33` | `voice.connect`, `voice.disconnect` (provider) | pessimistic |
| | `provider.set` `:47` | `voice.setProvider` | optimistic |
| | `serverUrl`, `ttsModel`, `sttModel`, `speechModel` `:59,86,96,146`; `voice.update` `:125,136` | `voice.set` (field); coalesce per field | optimistic |
| `Usage.tsx` (`usage`) | read only | none | |

### D. Unchanged on purpose

`sidebarDensity`, `sidebarCollapsed`, `chatPanels` (`persisted` signals, local `Storage`); `setCurrentSpace`; the Skills arm-then-confirm delete (`confirmingDelete`, a local two-step control); `copied` and the popover flags in `message.tsx`; drafts and attachment pickers.

## Procedural handlers and their declarative replacements

| File:line | What the handler does today | Replacement |
| --- | --- | --- |
| `NewBot.tsx:11-20` | `close` writes `newBotOpen` and the draft; `create` calls `createBot`, then `close()`, then `openChat(id)` | The dialog's content is a `NewBotForm` mounted only while `newBotOpen()`, so its `name` and `color` signals reset by construction. `create` is `() => void createBot({ name: name(), color: color() })`. Follow-up: registry `bot.create`. Create button `op={{ kind: "bot.create" }} busyLabel="Creating…"`; the name `Input` is `readonly` while pending; `FailureNote kind="bot.create"` above the buttons; the `Dialog` ignores Escape and backdrop while pending. |
| `NewGroup.tsx:21-26` | `createGroup`, `openChat(id)`, `props.onClose()` | `create` is `void createGroup(...)`. Follow-up: registry `group.create`. Same busy, readonly and note pattern. |
| `NewSpace.tsx:9-20` | module-level `name` signal reset by `close()`; `create` calls `createSpace` then `close()` | Content mounted while open; follow-up registry `space.create`. |
| `SectionDialog.tsx:10-19` | rename, or `createSection` then `setChatSection` then `close()` | One operation: `createSection(name, { chatId })` or `renameSection`. Follow-up: registry. |
| `integrations/templates.tsx:82-88` | `createBot`, `updateBot`, close overlay, `openChat` | `void createBot({ name, color, instructions: template.prompt })`. Follow-up: registry `bot.create` (it also closes the Integrations overlay). The Create bot button gets `op={{ kind: "bot.create" }}`. |
| `Skills.tsx:33-37` | `saveSkill` then `closeEditor()` | `void saveSkill(...)`; registry `skill.save`. |
| `Skills.tsx:39-43` | arm, then `deleteSkill`, then `closeEditor()` | `void deleteSkill(...)`; registry `skill.delete`. The arm step is local. |
| `Skills.tsx:105-110` | `createSkill`, find the skill, `edit(skill)` | `void createSkill()`; registry `skill.create` calls `edit(skill)` with the resolved entity. |
| `SpaceSettings.tsx:38-43` | `save` reads, clears and commits a draft with a `reverting` flag | stays (it is field mechanics: blur and Escape), but it commits with `void renameSpace(...)`; a rollback shows `FailureNote kind="space.rename"` under the field. |
| `SpaceSettings.tsx:71` | `Clipboard.writeText(createInvite(...))` (assumes a sync id) | `void createInvite(id)`; registry `space.invite` writes the clipboard after confirmation. |
| `SpaceSettings.tsx:92-96`, `:100-104` | confirm, `close()`, then `leaveSpace` / `deleteSpace` | confirm, then `void leaveSpace(id)` / `void deleteSpace(id)`; registry closes the dialog after confirmation. The buttons get `op`. |
| `Artifacts.tsx:50-65` | confirm, `selectedId.set(null)`, `deleteArtifact` | confirm, `void deleteArtifact(id)`; delete the `selectedId.set(null)` (the preview is derived). `DeleteButton` gets `op={{ kind: "artifact.delete", target: id }}`. |
| `BotPanel.tsx:84-94` | confirm, `removeRoutine`, `panelRoutineId.set(null)` | confirm, `void removeRoutine(id)`; the editor is already derived from `routineById`. |
| `BotPanel.tsx:168` | `panelRoutineId.set(addRoutine(botId))` (a sync id) | `void addRoutine(botId)`; registry `routine.add` selects it. The New routine button gets `op`. |
| `chatActions.tsx:107-120` | `snoozeChat` then `closeChat` | `snoozeAndLeave(id, until)` in `app/src/app/nav.ts`: one command that dispatches `chat.snooze` and drops the route. |
| `chatActions.tsx:128-134` | `setChatArchived` then `closeChat` | `archiveChat(id)` in `app/src/app/nav.ts`: the same shape. (The route cannot be derived from "archived or snoozed": the Archived and Snoozed shelves open such chats on purpose.) |
| `roster.tsx:118-125` | `drop` picks one of three calls from `resolveDrop` | stays: it dispatches exactly one operation chosen by pure data; the three calls become `void` dispatches. |
| `roster.tsx:127-137`, `:155` | confirm, `deleteSpace` | confirm, `void deleteSpace(id)`; the space header dims through `op`. |
| `composer.tsx:18-26` | `sendMessage`, `setDraft("")`, `setReply(undefined)`, `attachments.set([])` | `sendDraft(chatId)` in `app/src/features/conversations/composer-state.ts` (the owner of drafts, replies and, after this plan, attachments) reads, clears and sends once; the handler is `() => sendDraft(props.chatId)`. See "sendMessage". |
| `ask.tsx:87-90` | `answerAsk` then `closeDraft(id)` | `void answerAsk(...)`; `editing()` becomes `drafts()[id] !== undefined && !answered()`, so an answered card hides its editor without a write. |
| `AccountMenu.tsx:72` | `signOut` refuses while `saving()` and writes `apiError` | `MenuRow ... disabled={anyPending()} detail={anyPending() ? "Saving…" : undefined}`; `FailureNote kind="session.signOut"` under the account row. |
| `app/App.tsx:116-125` | global "Retry saving" banner | deleted: errors are per control. |
| `app/App.tsx:31`, `app/src/*/state.ts:259-265` | `restoreWorkspace()` sets the colour scheme and schedules wakes | deleted: two derived effects (above). |
| `integrations/connector.tsx:26-34`, `:49-53` | uninstall or remove, then `leaveIfGone` | `void uninstallApp(id)` / `void removeAccount(id, index)`; the page leaves through the derived effect in `route.ts`. |
| `integrations/forms.tsx:15-21` | `githubError.set(!previewGithub(source))`, then `go(plugin)` | `void previewPlugin(source)`; the error line is `FailureNote kind="plugin.preview" target={github().trim()}` (editing the text changes the target, so the note disappears by itself); registry navigates. |
| `integrations/forms.tsx:79-85` | `addSource`, `credential.set("")`, `showManage()` | `void addSource(...)`; registry. |
| `integrations/manage.tsx:47` | `servers.forEach(signIn)` (one operation per server) | one `signInPlugin(source, servers)`. |
| `settings/Computer.tsx:21-22`, `:56-68` | body writes; multi-step Save | drafts initialised in the body; one `computer.saveProvider`; registry sets `saved`. |
| `settings/Memory.tsx:35-52` | validate, build a detail string, `connected.set`, `apiKey.set("")` | validation stays (it enables the button); one `memory.connect`; registry clears the key. |
| `settings/Models.tsx:45-62`, `:130-143`, `:200-215` | multi-field writes and `active.set("")` | one operation each; registry clears local drafts. |
| `settings/Vault.tsx:73-114` | validate, `items.update`, `draft.set(null)`; remove, `opened.set(null)` | one operation each; registry closes the editor; detail derived from `current()`. |
| `settings/Voice.tsx:23-33` | multi-write connect and disconnect | one operation each. |

## UI state per caller

All text follows `design-guides.md:1426-1488` (sentence case; labels without a final period; `…` for a button that is busy or opens more). Every pending state is "dim, keep size, disable, label swap, `busy`, spinner" (see the correction under "Components").

| Surface | Pending indicator | Duplicate blocked | Error near the control | Rollback |
| --- | --- | --- | --- | --- |
| Settings switches, segmented controls, selects (optimistic) | none (the control already shows the new value) | not needed | `SettingsRow op` renders `FailureNote` under the row | the control returns to the confirmed value |
| Pessimistic settings (approvals, computer access, `letBotsUseComputer`) | the control is `disabled` and the row dims | `isPending` disables it; the layer also dedupes | `FailureNote` under the row | the control never moved |
| Text fields (bot name, instructions, routine fields, organization name, voice fields) | none | not needed | `FailureNote` under the `Field` | the text returns to the confirmed value; keystrokes typed after the failed save stay (they are later ops) |
| Chat menu (pin, unread, archive, section, snooze), shelves, drag and drop | none | not needed | the chat's row shows one `FailureNote kind={["chat.pin","chat.unread","chat.archive","chat.section","chat.snooze","chat.reorder"]} target={chat id}` under its preview; a rolled-back archive or snooze returns the chat to the list, so the same row carries the note | the row returns |
| Dialog creates (New bot, New space, New section, New group, template Create bot) | Create button `busyLabel` ("Creating…", "Saving…"), inputs `readonly`, dialog ignores Escape and backdrop | button disabled and layer dedupe | `FailureNote` above the button row; the dialog and the typed text stay | nothing was shown |
| Destructive confirms (delete chat, space, section, artifact, routine, skill, organization; remove member, source, plugin part; uninstall) | the row or button dims; the trigger shows `busy` | the trigger is disabled; the confirm dialog is the earlier guard | `FailureNote` next to the row or button | the entity never left |
| Inline installs (Add app tile, Connect MCP server, plugin Connect or Add skills, Add another account, Use in this bot, Sign in) | the button shows `busyLabel` ("Adding…", "Connecting…") | disabled | `FailureNote` under the row | the button returns to Add |
| Explicit-save forms (Skills editor, Computer Save, Memory Connect, Models Save and Connect, Vault Save) | Save shows "Saving…"; inputs `readonly` | disabled | `FailureNote` above the buttons; the draft stays | the stored value stays |
| Ask card (approvals, options, instruction changes) | its action buttons are `disabled` with `busy`; the card keeps its text | disabled | `FailureNote kind="ask.answer" target={message id}` inside the card | the card stays unanswered |
| Message | per message: "Sending…" while pending, nothing once sent, "Not sent" with Retry and Delete when failed | not needed (each message is its own operation) | the failed row | the failed message moves to the failed row (see "sendMessage") |
| Reactions, Mark as unread | none | not needed | `FailureNote` under the message | the reaction or divider disappears |
| Account footer: log out and organization switch | Log out reads "Saving…" and is disabled while any operation is pending, and while it runs (`anyPending()` includes the tracked sign-out) | `anyPending()` | `FailureNote kind={["session.signOut","organization.switch"]}` above the account row (the menu has closed) | the session stays; the organization returns |
| Boot | "Loading workspace" | Retry is `busy` while `boot.loading()` | the error screen | n/a |

## sendMessage

- `sendMessage(chatId, text, reply?)` trims, returns when blank, builds `{ id: newId(), kind: "user", text, reply }`, and dispatches `message.send` (target: the message id, optimistic, `retryable`, `payload: { chatId, message }`, `apply` appends when the id is absent). It resolves with the message once confirmed.
- States are derived from the ledger, not stored. `deliveryOf(id)` returns `"sending"` while a pending record of `message.send` has that target, `"failed"` while a failed one has, else `"sent"`. The transcript shows a muted "Sending…" under a pending user bubble (with `accessibilityState.busy`), nothing for `sent`, and for a failed message a destructive "Not sent." with two buttons: "Retry" (`retry(recordId)`, the same id, so the row never duplicates) and "Delete" (`dismiss(recordId)`).
- A failed message is rolled back like any optimistic op, so it leaves the visible transcript. The transcript therefore reads `transcriptOf(chatId)`: `messagesFor(chatId)` followed by the messages carried by failed `message.send` records for that chat. They keep their text, so the user can Retry. This is the only place a rolled-back operation stays on screen, and it comes from the ledger.
- The composer clears when `sendDraft` runs, because the message is then in the transcript as "Sending…". A failure does not return the text to the composer; the failed row holds it.
- The fake responder is store code behind the same async path. `onConfirmed("store", "message.send", ({ chatId }) => ...)` waits 600 ms and dispatches `message.reply` (pessimistic, `apply` appends the canned bot message `on it. I'll report back here when it's done.` with `newId()`), standing in for the server writing the reply. It runs after confirmation, as a server's reply would. No new endpoint, no new field.
- Attachments move from a `Composer`-local signal to `app/src/features/conversations/composer-state.ts` (`attachmentsOf`, `setAttachments`, as drafts are) so `sendDraft` can read them. Picker flows stay in `composer.tsx`.

## Tasks

### Task 0: Preflight

- [x] Read the skills and references named in "Rules for the executor", in full.
- [x] Read, whole: `app/src/lib/api.ts`, `app/src/lib/auth.ts`, `app/src/*/state.ts`, `app/src/app/nav.ts`, `app/App.tsx`, `app/testing/test-app.ts`, `app/testing/api-test-app.tsx`, `app/components/ui.tsx`, `app/components/settings.tsx`, every file in `app/src/` that this plan names, every `*.test.tsx`.
- [x] Run `mise check` once and record its result as the baseline. A failure here is pre-existing: report it, do not fix it.

Evidence: `mise check` before any edit finished with every hk step `✔` (betterleaks, cargo-sort, shfmt, oxfmt, shellcheck, yamllint, chrome-lock, pkl, taplo, rustfmt, cargo-check, cargo-clippy, nsh-check: "checked app", "built the Rust crate app"). The baseline is clean.

### Task 1: Identity

- [x] Create `app/src/lib/id.ts` with `newId()` exactly as in "Identity".
- [x] Create `app/src/lib/id.test.tsx` (pure; imports `expect, test` from `nsh/test` and `./id`): "newId is a UUID version 7" (`/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/`); "newId carries the current time" (the first 12 hex digits, read as a number, lie between `Date.now()` before and after the call); "newId does not repeat" (10 000 ids, all different).

Evidence: `app/src/lib/id.ts` and `app/src/lib/id.test.tsx` exist; `grep '^test('` lists the three named cases. Not run alone (`AGENTS.md:153`); Task 17 runs the suite.

### Task 2: The pure replica

- [x] Create `replica.ts` with the types and functions of "Operation (`replica.ts`)", no imports.
- [x] Create `replica.test.tsx` (pure). Cases, each one `Op` over a small `{ items: string[]; note: string }` state: "replay applies ops in order"; "visibleState skips pessimistic ops and keeps them for the PATCH body" (`changeset` includes the pessimistic op's fields); "replay throws when an op changes a field it did not declare"; "changeset names only changed declared fields, whole" and "is empty for an op that changes nothing"; "mergeState keeps the reference of an unchanged field and ignores undeclared server fields"; "enqueue replaces an unsent op with the same coalesce key in place and never the one in flight"; "an idempotent op applied twice equals applied once" (for an append-when-absent op); "a rebase replays the same op over a newer base and keeps the other change" (replay one op over base A and over base A plus another item).

Evidence: `replica.ts` has no import (the `// shortcut:` comment on `sameJson` is in place); `grep '^test('` of `replica.test.tsx` lists the nine cases. `changeset` and `mergeState` build a `Record<string, unknown>` and cast it, because TypeScript cannot assign `S[K]` into `Partial<S>` for a generic `S`.

### Task 3: The ledger

- [x] Create `app/src/lib/ops.ts` with the API of "Ledger", `failureMessage` with the table above and `kindMessages`, `track`, `reject`, and the registry.
- [x] `retry(id)` re-enqueues through a hook `app/src/lib/api.ts` installs (`app/src/lib/ops.ts` must not import `app/src/lib/api.ts`).

Evidence: `app/src/lib/ops.ts` imports only `nsh`, `./id` and the `OpMode` type of `./replica`; `app/src/lib/api.ts` calls `installHooks({ retry, forget })`. Writers are `recordPending`, `recordConfirmed`, `recordFailed`, `resetLedger` and `runFollowUps`; `dismiss` also tells app/src/lib/api.ts to drop what it kept for a failed op (`forget`).

### Task 4: The sync layer and the bootstrap resource

- [x] Rewrite `app/src/lib/api.ts` around `defineNamespace`, `pump`, `adopt`, `confirm`, `fail`, `reset`, `boot`, `reloadBoot`, `bootStage`, per "Flow rules" and "Bootstrap as a resource". Delete `apiSignal`, `bootState`, `apiError`, `saving`, `loadApi`, `retrySaving`, `flush`, `updateSaving`.
- [x] `app/src/lib/auth.ts`: `authenticatedRequest(path, method = "GET", body?, signal?)` passes `signal` to `fetch`.
- [x] `MAX_REBASES = 3`, counted on every 409, so a server that keeps answering 409 cannot hold the queue.
- [x] Verify the module-level `resource` starts in the headless runtime (Task 5's first test proves it); if it does not, apply the fallback in "Bootstrap as a resource".

Evidence: `grep` for `apiSignal|bootState|apiError|retrySaving|loadApi|saving()|restoreWorkspace|scheduleWake|randomUUID` over `app/src/lib/api.ts`, `app/src/*/state.ts`, `app/src/lib/ops.ts`, `replica.ts`, `app/src/lib/id.ts`, `app/src/lib/auth.ts`, `app/testing/test-app.ts`, `app/testing/api-test-app.tsx` finds nothing. The module-level `boot` resource starts without the fallback: a throwaway app that only imported `app/src/lib/api.ts` printed `ready` and the loaded value (`Value: initial`) in `nsh test` headless (`spike.headless.test.tsx`) and on `--target linux` (`spike.test.tsx`), through `mise run test:desktop -- --filter spike`. Both spike files were deleted.

### Task 5: Harness and layer tests

- [x] `app/testing/test-app.ts`: add `fixtureServer()` returning `FixtureServer`; `fixtureApps()` becomes `(await fixtureServer()).open`; `open()` keeps its signature.

A route awaiting a promise blocks the step (see the spike), so the gate lives in the app instead of the server; the interface as built drops `hold`, `holdBootstrap` and `Gate` from the server, and adds `failBootstrap` and `start`:

```ts
export interface FixtureServer {
  documents: Record<string, { revision: number; state: Record<string, unknown> }>;
  /** Every PATCH the server received, in order, with the status it answers. The server applies a PATCH when it arrives. */
  patches: { namespace: string; revision: number; changes: Record<string, unknown>; status: number }[];
  /** The next PATCH of `namespace` answers `status` (500 by default). */
  failNext(namespace: string, status?: number): void;
  /** Another device's change: it lands on the server and bumps the revision. */
  edit(namespace: string, changes: Record<string, unknown>): void;
  /** The next bootstrap GET answers `status` (500 by default). */
  failBootstrap(status?: number): void;
  /** Starts the app against this server and waits for the workspace (`app/App.tsx` shows its first chat). */
  open(entry: string, options?: OpenOptions | null): Promise<App>;
  /** Starts the app against this server and waits for nothing: the caller decides what to wait for (a failed bootstrap shows no chat). */
  start(entry: string, options?: OpenOptions | null): Promise<App>;
}
```

- [x] The routes are functions answering with a `StubResponse` at once (the PATCH route is a wildcard over the namespace, so a test adds a document such as `server.documents.test`). The PATCH route logs the request, answers a `failNext`, else applies the existing rule (409 with the current document when the revision differs, else merge and bump).
- [x] Gates in the app. `app/src/lib/api.ts` exports `setTransport(send)`; the app keeps `authenticatedRequest`. `app/testing/answer-gate.ts`, imported only by test entries (`app/testing/api-test-app.tsx`, `app/testing/gated-app.tsx`), wraps the transport: `host.on("hold")` marks the next request sent, whose answer then waits in the app until `host.on("release")` (the oldest held, or the oldest of a method). The request finishes at the server at once, so no request stays open and steps return. `app/testing/test-app.ts` exports `hold(app)` and `release(app, method?)` over `app.host.send`.

Evidence of the first spike (`mise run test:desktop -- --filter spike`): with a route that awaits a promise, `press` never returned (`the test did not end in 12 s`). The harness answers a function route inline (`nsh-testing` `serve()` awaits the route's promise before polling the step again). Delays were used next and failed on Android: there a route's `delay` takes real time, and a slow emulator saw the answer before the test looked (`no pressable view matches role:button[Adding…]`). Both were replaced by the in-app gate; `mise verify` passes on desktop, web and Android. The hold is decided when a request is sent, not when an answer arrives: deciding on arrival held an earlier save still in flight on the web and blocked the queue.
- [x] Rewrite `app/testing/api-test-app.tsx` as a small app on a `test` namespace: fields `value: string` and `items: string[]`; buttons First, Second, Third (optimistic `test.setValue`, coalesce `test.setValue`), Add item (pessimistic `test.addItem` with `retryable` and an idempotent `apply`, `TextButton op busyLabel="Adding…"`), Refresh (`boot.refetch()`), Sign out (`signOutSession()`); text for `value()`, `items()`, `anyPending() ? "Saving" : "Saved"`, `bootStage()`; `FailureNote` for both kinds. It imports no store.
- [x] Rewrite `app/src/lib/api.test.tsx` and update `app/src/lib/api.headless.test.tsx` and `app/src/lib/api.native.test.tsx` per "Tests".

Evidence: `app/testing/api-test-app.tsx` imports `TextButton` and `FailureNote` from `app/src/ui` (Task 9 adds them) and no store. `app/src/lib/api.test.tsx` lists the nine cases of the "app/src/lib/api.test.tsx" table (`grep '^test('`); the three files cannot build until Task 9, so they run at Checkpoint A and Task 17. The state documents of the headless and native tests gained `items: []`, because bootstrap fails when a document lacks a key of `initial`.

### Task 6: `app/src/*/state.ts`

- [x] Declare `const workspace = defineNamespace("workspace", {...})` and replace every `apiSignal`. Rewrite each mutation per table A. Delete the dead exports (including `isSignedIn` and the `signedIn` helper behind it), `restoreWorkspace`, `scheduleWake`, and the `account`, `defaultModel` and `approvalMode` fields. Add the two effects ("Derived instead of scripted"). Make `currentSpaceId` derived.
- [x] Replace every `crypto.randomUUID()` with `newId()`. The invite link is `https://pairidaeza.example/invite/${spaceId}-${newId()}`.
- [x] Add `deliveryOf`, `transcriptOf`, and the `message.send` and `message.reply` pieces ("sendMessage"). Export `signOut` as the tracked async function.

Evidence: the `grep` of Task 4 finds no `apiSignal`, `restoreWorkspace`, `scheduleWake` or `randomUUID` in `app/src/*/state.ts`. Deviations, each for a reason in the code: `sendMessage` returns `Promise<Message | undefined>` (a blank message or an unknown chat has no message to resolve with); the wake timer sets the clock to `Date.now()` when the wait was longer than a timer takes, instead of jumping to the wake time `next` (the plan's formula would wake a chat early after 24.8 days); `message.reply` is targeted at the sent message's id, so two quick messages do not share one pessimistic slot; the follow-up of `message.send` reads `chatId` from the record's payload, because the result is the message.

### Task 7: Integrations state

- [x] `catalog.ts` and `templates-data.ts` per table B. Delete `nextId`.

Evidence: `grep` for `apiSignal|nextId|randomUUID|Math.random` over `catalog.ts`, `templates-data.ts`, `app/src/`, `app/src/` and `app/src/app/nav.ts` finds nothing, and `catalog.ts` has no `.set(` or `.update(`. `catalog.ts` declares the `integrations` namespace (the twelve keys the old `apiSignal` calls used) and `templates-data.ts` the `templates` namespace; every reader keeps its exported name. Exports changed: `previewGithub` is `previewPlugin(url): Promise<string>` (resolves with the source; an unknown repo is `reject({ kind: "plugin.preview", target: source }, "rejected")`), `signIn` is `signInPlugin(source, servers: string[])`, and `connectApp`, `uninstallApp`, `addAccount`, `renameAccount`, `removeAccount`, `setPart`, `assign`, `addServer`, `addSource`, `removeSource` return `Promise<void>`. Kinds, targets and modes are those of table B (`account.rename` optimistic with a coalesce key per `id:index`, the rest pessimistic). Server and source ids come from `newId()`. Callers of the renamed exports are Task 12's.

### Task 8: Settings pages

- [x] Each page per table C: its namespace, its operations, its local drafts, its registry entries.

Evidence: the same `grep` finds no `apiSignal` in `app/src/`. Each of the seven pages declares its namespace with today's defaults; `Usage.tsx` only reads `usage.summary`. Kinds: `approvals.setMode`, `approvals.addRule`, `approvals.setRuleEffect`, `approvals.removeRule`, `computer.saveProvider`, `computer.setAllowed`, `computer.removeDevice`, `memory.connect`, `memory.disconnect`, `memory.setScope`, `model.setRole`, `model.saveConnection`, `model.connect`, `model.disconnect`, `vault.save`, `vault.remove`, `voice.connect`, `voice.disconnect`, `voice.setProvider`, `voice.set`, in the modes of table C. Registry entries (`onConfirmed`, owner `app/src/<Page>`): `computer.saveProvider` sets `saved`; `memory.connect` closes the form; `model.connect` clears `key` and `active`; `model.disconnect` clears `active`; `vault.save` clears `draft`; `voice.connect` and `voice.disconnect` clear `apiKey`. Deviations: (1) `Memory.tsx` mounts its connect form as a component (`ConnectForm`) only while `adding()`, with every draft local to it, so the registry entry for `memory.connect` only closes the form and the API key is cleared by the form's unmounting; (2) `model.connect` takes its target from `connection.provider`, so its dispatch has one argument; (3) `Computer.tsx` keeps `saved` at module level (the registry cannot reach a signal made in the body) and resets it with `cleanup`; (4) the `voice` field map is edited with `voice.set` (target `voice`, coalesce key per provider); (5) the Vault `LoginField.id` counter is a field index inside one item, not an entity id, and stays a number.

### Task 9: Shared components

- [x] `app/components/ui.tsx` and `app/components/settings.tsx` per "Components". Export `OpRef`. `FailureNote` uses `Text role="alert"` and `TextButton` ghost for Dismiss and Try again.

Evidence: `ui.tsx` exports type `OpRef` (re-exported from `app/src/lib/ops.ts`), `isBusy(op?)` (a pessimistic operation of `op` is pending), `FailureNote(props: OpRef & { class?: string })`; `TextButton` gains `op` and `busyLabel`, `IconButton` gains `op`, `MenuRow` gains `disabled` and `op`, `SwitchRow` gains `op`. `settings.tsx`: `SettingsRow` gains `op`, `Segmented`, `SelectField` and `SwitchSetting` gain `disabled`. Deviation: `SwitchSetting` also takes `op` and passes it to its `SettingsRow`, because the row is what shows the failure note after an optimistic rollback and dims for a pessimistic one.

### Task 10: Navigation commands and registrations

- [x] `app/src/app/nav.ts`: add `archiveChat(id)` and `snoozeAndLeave(id, until)`; keep `closeChat` private. Register the `app/src/app/nav.ts` rows of the follow-up table. Import `onConfirmed` and the store functions it needs.
- [x] Do not change `liveRoutes`.

Evidence: `closeChat` is no longer exported (only `chatActions.tsx` imported it; Task 11 switches it to the two commands). `archiveChat(id)` and `snoozeAndLeave(id, until)` dispatch `void setChatArchived(id, true)` / `void snoozeChat(id, until)` and then drop the route. `onConfirmed("nav", ...)` registers `bot.create`, `group.create`, `space.create`, `section.create`, `section.rename`, `space.leave`, `space.delete` and `routine.add` as in the follow-up table. `liveRoutes` is untouched.

### Task 11: Workspace pages

- [x] `NewBot.tsx`, `NewGroup.tsx`, `NewSpace.tsx`, `SectionDialog.tsx`, `SpaceSettings.tsx`, `Skills.tsx`, `Artifacts.tsx`, `BotPanel.tsx`, `chatActions.tsx`, `sidebar/roster.tsx`, `sidebar/shelves.tsx`, `AccountMenu.tsx`, `Settings.tsx`: each per "Procedural handlers" and "UI state per caller". Dialog content becomes a component mounted only while open.
- [x] Every handler that dispatches writes `void store.fn(...)`. No handler awaits a mutation.

Evidence (supervisor-verified against source, not agent reports): the four create dialogs mount their form under `<If when={open}>` and pass `closeOnEscape`/`closeOnBackdropPress={!pending()}`; a grep for mutation calls not prefixed by `void`/`return` in `app/src/`, `app/src/`, `app/App.tsx` finds none (only `markOpened` inside `app/src/app/nav.ts` commands); a grep for `await` in UI code finds only `AlertDialog`/`confirm`/`Picker`/`Clipboard`. Every row of "Registered follow-ups" has its `onConfirmed` (grep). Deviations: one `FailureNote kind="bot.update"` per BotPanel tab instead of per field (one record per bot); create dialogs disable Cancel and Close while pending; a failed create's note stays until dismissed or the next dispatch (the ledger rule).

### Task 12: Integrations pages

- [x] `integrations/parts.tsx`, `connector.tsx`, `plugin.tsx`, `manage.tsx`, `forms.tsx`, `templates.tsx`, `route.ts` (the leave effect) per the same tables.

Evidence: `leaveIfGone`, `previewGithub`, `githubError` and `closeChat(` outside `app/src/app/nav.ts` are gone (grep). `previewPlugin` runs the `plugin.preview` op for a known plugin too, so the follow-up in `forms.tsx` navigates. Deviation: `server.add` is targeted at the endpoint, so only the pressed Connect button reads "Connecting…".

### Task 13: Chat

- [x] `app/src/features/conversations/composer-state.ts`: attachments and `sendDraft`. `composer.tsx` calls it. `message.tsx` shows delivery state and the failed row. `ChatView.tsx` lists `transcriptOf`. `ask.tsx` per table. `message.tsx:77` and `:101` become `void` dispatches.

Evidence: `sendDraft` clears draft, reply and attachments in one `batch` and dispatches `void sendMessage`; `ChatView` reads `transcriptOf`. Deviation: a failed message's hover rail is hidden (React, Reply and Mark as unread would act on a message the server never had).

### Task 14: Shell

- [x] `app/App.tsx`: `bootStage()` selects the loading screen, the error screen (message and Retry) or the shell; delete the banner and the `loadApi` calls; `finishSignIn(url, async () => reloadBoot())`; remove `restoreWorkspace()`.
- [x] **Checkpoint A:** run `mise check` once. Fix every error in files this plan touched, then run it once more. Search that no file imports `apiSignal`, `bootState`, `apiError`, `saving`, `loadApi`, `retrySaving` or `crypto.randomUUID` (`search_code ... --regex`): expect none outside `docs/` and `.agents/`.

Evidence: the first `mise check` stopped at oxfmt (8 files unformatted); after `mise format`, `mise check` passed every step including `nsh-check` ("checked app"). The grep finds none of the removed names outside `docs/` and `.agents/`. `TextButton` gained `busy` so Retry is `busy={boot.loading()}`.

### Task 15: Tests

- [x] Add `app/src/lib/async-ui.test.tsx` and update the existing tests as listed under "Tests".

Evidence: `app/src/lib/async-ui.test.tsx` has the eleven cases of its table, in the order of the table, against `app/testing/gated-app.tsx`. Each held answer is `hold`/`release`, never a delay. Changes to existing tests: `app/src/features/account/account.headless.test.tsx` "bootstrap failure never opens the workspace" waits for "Couldn't load your workspace. Check your connection and try again."; `app/src/lib/api.test.tsx` "a 409 rebases pending changes over another device's change" waits until the rebased save reached the server before it releases it; `app/src/app/mobile.test.tsx` "mobile integrations install, remove and create a bot from a template" waits for "5 apps connected" and "4 apps connected" (the saves' results) before it presses Close, because on the web a Close pressed while the removal was in flight left the overlay open (a second press after the save closed it). The other rows of "Existing tests that assume synchronous results" needed no change, and their tests passed in the desktop run. Deviation: after Retry the error screen gives way to "Loading workspace" (`bootStage` is "loading" while `boot()` has no value), so the Retry button is never visible while busy and the boot test asserts the loading screen instead of a busy Retry.

### Task 16: Documentation

- [x] `DESIGN.md`: add a section "Operations" (the optimistic and pessimistic classes, the ledger as the one owner of pending and failed state, one PATCH per namespace, rebase) and the state table rows `Pending and failed operations | operations (ledger)`, `Workspace data | replicas, one per namespace`. Add to "Motion inventory": "An operation becomes pending: the control dims and its label changes at once, no motion (a state that must read as immediate); reduced motion: same" and "A failure note appears under its control: no motion (it must be noticed, not decorated); reduced motion: same".
- [x] `API-INVENTORY.md`: replace "Existing store mutations persist mock document fields through the authenticated data API" with the sync rule (one operation per PATCH, whole-field replace, rebase on 409, rollback on failure) and keep the HTTP contract unchanged.
- [x] This plan: set "Status" to "done" and check every box.

Evidence: `DESIGN.md` has the section "Operations", the two state rows and the two motion rows; `API-INVENTORY.md` line 36 states the sync rule and keeps the transport unchanged.

### Task 17: Verification

- [x] `mise check`: clean.
- [x] `mise format`: read the report pass and the fix pass separately; fix anything the fix pass did not.
- [x] `mise run --force test`: passes. A suite that fails on a dependency gets the "Rules for the executor" treatment: investigate and use the documented step.
- [x] Do not launch the app (the user forbids `mise run dev:*`). Report that pixels are unverified: tests prove structure, state, copy and timing, not the look. List for the user, to check by eye: the dimmed busy button and rows, the failure note spacing under a settings row and inside a dialog, the "Sending…" and "Not sent." lines under a bubble, in light and dark.

Evidence (run by the supervisor): `mise run --force test` finished with 0 failures in every suite (Rust 111 passed, 3 skipped; desktop, web and Android each "N passed, 0 failed"). The final `mise check` passed every step, including `nsh-check`, `cargo-clippy` and `betterleaks`. Found and not fixed: on the web, pressing Close on Integrations while an uninstall's save is in flight leaves `id:integrations` on screen (reproduced with `mise run test:web` after removing the wait at `app/src/app/mobile.test.tsx:127-128`: "`id:integrations` gone never happened in 5000 ms"). The test waits for the save before Close. Root cause unproven. Unobservable plan line: Retry's `busy={boot.loading()}` never shows, because `bootStage()` returns "loading" during a retry and the error screen unmounts.

## Tests

All tests use the NSH harness (`nsh/test`). None is run alone (`AGENTS.md:153`); Task 17 runs the whole suite.

### New files

`app/src/lib/id.test.tsx` and `replica.test.tsx`: Tasks 1 and 2.

`app/src/lib/api.test.tsx` (the layer, through `app/testing/api-test-app.tsx` and `fixtureServer`):

| Case | Proves |
| --- | --- |
| "bootstrap reaches the configured route from the app origin" (kept) | the resource loads once; `app.requests()` is one `GET /api/data/bootstrap` |
| "an optimistic change shows at once while its save is held" | hold the PATCH, press First: the value shows and "Saving" shows before the server answers; release: "Saved" and the confirmed value |
| "a failed optimistic save rolls back only its own change and keeps later edits" | `failNext`; press First, then Second while it is in flight; the failed value is gone, a note shows, Second is saved (`patches` shows First failed, Second 200) |
| "rapid changes coalesce into the latest value with one save in flight" | hold; press First, Second, Third; release; `patches` bodies are `first` then `third`; never two in flight |
| "a pessimistic create shows its pending state, refuses a second press and appears once confirmed" | hold; press Add item twice; the item is absent, the button reads "Adding…" and is disabled, one PATCH; release: the item shows, the button returns |
| "a failed pessimistic create shows its error and Try again persists it" | `failNext`; no item, `FailureNote` shows; press Try again; one item |
| "a 409 rebases pending changes over another device's change" | `edit("test", { items: ["b"] })` then press Add item: `patches` shows 409 then 200; the final server `items` holds both; the app showed `b` before the second PATCH |
| "a snapshot that answers after a newer save is ignored" | hold twice; Refresh (snapshot at revision 0), First; `release(app, "PATCH")` (revision 1), then `release(app, "GET")`; the saved value stays |
| "sign-out discards queued operations and rejects them" | hold a PATCH, sign out; the ledger is empty after reset |

`app/src/lib/async-ui.test.tsx` (the app, through `fixtureServer`, 1280×800 unless said):

| Class | Case |
| --- | --- |
| optimistic switch | "a preference switch flips at once, rolls back with a note when the save fails" (Settings, Send with Enter; `hold` then `failNext`) |
| optimistic text | "typing a bot name saves the latest text once" (hold the first PATCH, type, release; the server name is the typed text; at most two PATCHes) |
| optimistic list action | "pinning a chat moves its row at once and a 409 keeps another device's new chat" (`edit("workspace", { chats: [...] })` during the hold) |
| pessimistic create | "Create bot keeps the dialog, dims Create and opens the chat only after the save" (hold; assert "Creating…", Create disabled, name readonly, no chat; release; chat opens) |
| pessimistic create, failure | "a failed Create bot keeps the dialog and the typed name and shows a note" |
| pessimistic destructive | "deleting a chat dims its row until the save and removes it after" |
| ask | "an approval answer waits for the save: the buttons are disabled, then the card shows Allowed once" |
| message | "a message shows Sending… until saved, the reply arrives after the save, and a failed one offers Retry that sends it once" |
| log out | "Log out waits while a save is pending" |
| ids | "ids the app makes are UUID version 7" (create a bot; the server's last bot id matches the pattern) |
| boot | "a failed bootstrap shows Retry, and Retry opens the workspace" |

### Existing tests that assume synchronous results

| Test | Assumption | Change |
| --- | --- | --- |
| `app/src/lib/api.test.tsx` "failed save retains later edits and retry persists the latest value" | a global `Error: Saving test failed (HTTP 500)` string, a global Retry button, `saving()` text | replaced by the layer cases above |
| `app/testing/api-test-app.tsx` | `bootState`, `apiError`, `retrySaving`, `saving` | rewritten (Task 5) |
| `app/src/lib/api.headless.test.tsx` | waits for the text `Saved` from `saving()` | the test app prints `Saved` from `anyPending()`; the test body keeps its assertions |
| `app/src/lib/api.native.test.tsx` | the test app's `bootState` | adapted to the rewritten test app |
| `app/src/features/account/account.headless.test.tsx` "bootstrap failure never opens the workspace" | waits for `Error: Loading workspace failed (HTTP 500)` and a `Retry` button | wait for "Couldn't load your workspace. Check your connection and try again."; the Retry button stays |
| `app/src/app/mobile.test.tsx` "mobile bot creation validates its name and survives a fresh fixture session" | the new session starts right after `dispose` | unchanged, and stronger than before: Create is pessimistic, so the bot is persisted before the chat shows |
| `app/src/lib/api-ui.test.tsx` | a created bot and a connected app persist | unchanged: both are pessimistic, so the text it waits for appears only after confirmation |
| `app/src/features/account/account.test.tsx` "a skill is edited, saved and deleted in two steps" | the editor closes right after Save and Confirm delete | unchanged: it waits for "Your skills", which now appears after confirmation |
| `app/App.test.tsx`, `app/src/app/sidebar.test.tsx`, `app/src/app/create.test.tsx`, `app/src/app/shell.test.tsx` | steps wait with `waitFor` or `waitUntil` after each action | unchanged; they pass if the registry follow-ups run (new bot opens its chat, new group closes its panel, deleting the open chat closes its panel) |

## Coverage

| Requirement | Task |
| --- | --- |
| 1 Sync layer shape | 2, 3, 4 |
| 2 Success, failure, 409, stale, one flight | 4, tests in 5 |
| 3 Declarative UI | 9-14 |
| 4 Async store API | 6-8 |
| 5 Classes | tables A, B, C |
| 6 UI states | 9-14, table "UI state per caller" |
| 7 `sendMessage` | 6, 13 |
| 8 Bootstrap resource | 4, 14 |
| 9 Ids | 1, 6-8 |
| 10 Tests | 1, 2, 5, 15 |
| 11 No backend change | the plan edits no file under `crates/` |
| 12 Verification | 14 (Checkpoint A), 17 |

## Not in this plan

- Backend, protocol or server changes, new endpoints, field-level server patches, server-side ids. The server stays whole-field replace.
- Persisting the queue across restarts (offline editing). Pending operations live in memory; a restart drops them.
- Polling or push to learn other devices' changes. They arrive on a 409, on `boot.refetch()` and on the next bootstrap.
- A spinner element, new motion tokens, or a redesign of any screen.
- Real bot replies. The canned reply stays a fake responder.
- Rust crate changes (`crates/app`).

## Noticed, not changed

- `TODO.md` still lists the tasks of `docs/plans/shell-refactor.md` as open although `app/src/app/nav.ts`, `app/App.tsx`, `app/src/app/Panel.tsx` and `app/src/app/shell.test.tsx` already implement them.
- `app/src/features/voice/pages/Voice.tsx:25` and the Memory and Models forms say credentials are not stored; this plan keeps that (the API key never enters an operation).
- `sameJson` compares by `JSON.stringify` and the server may order keys differently; the cost is a redundant field in a PATCH.
- A PATCH of an array field always sends the whole array (`messages` is the largest). That is the existing transport.

## Open decisions

Each has a default the plan already follows. Change it only if the user chooses otherwise.

1. **Identifier source.** Default A: `app/src/lib/id.ts` writes UUIDv7 from `Date.now` and `crypto.getRandomValues` (about 15 lines, tested). B: a native `Id.new()` in `crates/app` using the workspace's `uuid` crate with `v7`, which edits `crates/app/Cargo.toml` and `src/lib.rs` (forbidden unasked, `AGENTS.md:69`). C: keep `crypto.randomUUID`, which is UUID v4 and banned (`AGENTS.md:72`). A needs no dependency and no Rust edit.
2. **Text fields.** Default: commit per keystroke as today, optimistic, coalesced so the queue holds at most one unsent text op per field. Alternative: keep a local draft and commit on blur or Enter, which changes how the bot panel and settings feel but sends fewer PATCHes.
3. **Which settings are consequential.** Default pessimistic: approvals mode and rules, computer access (`letBotsUseComputer`, `computer.setAllowed`), connections and credentials, installs, deletes. Alternative: treat approvals mode and rules as optimistic radio choices, which makes them respond at once and risks showing a safer mode than the server has for the length of one round trip.
