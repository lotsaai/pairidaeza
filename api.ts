// The sync layer: one replica per namespace. Per namespace it holds the confirmed server state with its revision, an ordered
// queue of pending operations and the visible state (the optimistic operations replayed over the confirmed state).
// One PATCH is in flight per namespace, and it carries one operation. The ledger (ops.ts) records what is pending or failed.
import { type Accessor, batch, computed, effect, resource, type Signal, signal, untracked } from "nsh";
import { authenticatedRequest, loadSessionToken, sessionIdentity, sessionUser } from "./auth";
import { newId } from "./id";
import {
  installHooks,
  type OpRecord,
  OperationError,
  type OperationErrorCode,
  recordConfirmed,
  recordFailed,
  recordPending,
  reject,
  resetLedger,
  runFollowUps,
} from "./ops";
import { changeset, enqueue, type Fields, mergeState, type Op, visibleState } from "./replica";

/** A 409 this many times in a row fails the operation, so a server that keeps answering 409 cannot hold the queue. */
const MAX_REBASES = 3;

let request = authenticatedRequest;
/** Replaces how the layer sends its requests. Test entries hold answers with it (answer-gate.ts); the app keeps `authenticatedRequest`. */
export function setTransport(send: typeof authenticatedRequest): void {
  request = send;
}

/** Sends one request the way the layer does, so test entries hold bot endpoint answers too. */
export const send: typeof authenticatedRequest = (...args) => request(...args);

type Document = { revision: number; state: Record<string, unknown> };
type Settler = { resolve(value: unknown): void; reject(error: OperationError): void };

interface Queued<S extends Fields> {
  op: Op<S>;
  /** What the caller's promise resolves with once confirmed. */
  result: unknown;
  payload?: unknown;
  /** Date.now() at dispatch. */
  at: number;
  settlers: Settler[];
}

/** A field of the bootstrap document that its own endpoint writes: read from the bootstrap only, never sent in a PATCH or taken from its answer. */
interface Hydrated {
  readonly initial: unknown;
  parse(value: unknown): unknown;
  readonly value: Signal<unknown>;
}

interface Replica<S extends Fields> {
  /** The namespace: the URL segment of the PATCH. */
  readonly name: string;
  readonly initial: S;
  /** A document was adopted. */
  loaded: boolean;
  /** Of `confirmed`. */
  revision: number;
  /** +1 on every adopt: lets a response tell it is stale. */
  generation: number;
  /** +1 on reset (sign-out): responses of an older epoch are dropped. */
  epoch: number;
  /** Id of the op whose PATCH is in flight. */
  inflight: string | null;
  /** The server's state at `revision`. */
  readonly confirmed: Signal<S>;
  /** Pending ops, oldest first; the head is sent first. */
  readonly queue: Signal<readonly Queued<S>[]>;
  /** The optimistic ops replayed over the confirmed state. */
  readonly visible: Accessor<S>;
  readonly hydrated: Map<string, Hydrated>;
}

export type RunSpec<S extends Fields, R> = Omit<Op<S>, "id" | "target"> & {
  target?: string;
  /** What the promise resolves with once the server confirmed the operation. */
  result?: R;
  /** JSON kept on the ledger record. */
  payload?: unknown;
};

export interface Namespace<S extends Fields> {
  /** One field of the visible state (tracked where read). A computed: it notifies only when that field's reference changes. */
  field<K extends keyof S & string>(key: K): Accessor<S[K]>;
  /** Dispatches an operation; resolves with `result` once confirmed, rejects with an `OperationError` when it fails. */
  run<R = void>(spec: RunSpec<S, R>): Promise<R>;
  /** A field the bootstrap fills (`parse` validates it) and another endpoint writes: the caller sets the signal. Back to `initial` on sign-out. */
  hydrated<T>(key: string, initial: T, parse: (value: unknown) => T): Signal<T>;
}

const replicas = new Map<string, Replica<Fields>>();
/** Failed retryable ops, kept so `retry(id)` can enqueue them again. */
const kept = new Map<string, { replica: Replica<Fields>; queued: Queued<Fields> }>();

function object(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function document(value: unknown): Document {
  if (!object(value) || typeof value.revision !== "number" || !object(value.state)) throw new Error("Invalid workspace response");
  return { revision: value.revision, state: value.state };
}

async function readDocument(response: Response): Promise<Document | null> {
  try {
    return document(await response.json());
  } catch {
    return null;
  }
}

function recordOf<S extends Fields>(queued: Queued<S>, status: OpRecord["status"], error?: OpRecord["error"]): OpRecord {
  const { op } = queued;
  return {
    id: op.id,
    kind: op.kind,
    target: op.target,
    mode: op.mode,
    status,
    error,
    retryable: op.retryable === true,
    payload: queued.payload,
    at: queued.at,
  };
}

/** Accepts `doc` only when no other document was adopted since `started`, or when it is newer than the state held. */
function adopt<S extends Fields>(replica: Replica<S>, doc: Document, started: number): boolean {
  if (replica.generation !== started && doc.revision <= replica.revision) return false;
  replica.revision = doc.revision;
  replica.confirmed.set(mergeState(replica.confirmed(), doc.state));
  replica.loaded = true;
  replica.generation += 1;
  return true;
}

/** The op is confirmed: the server's answer (when there is one) is the confirmed state, the op leaves the queue and the ledger. */
function confirm<S extends Fields>(replica: Replica<S>, head: Queued<S>, answer?: { doc: Document; started: number }): void {
  batch(() => {
    if (answer) adopt(replica, answer.doc, answer.started);
    replica.queue.update((queue) => queue.filter((q) => q !== head));
    recordConfirmed(head.op.id);
  });
  for (const settler of head.settlers) settler.resolve(head.result);
  runFollowUps(head.result, recordOf(head, "pending"));
}

/** The op failed: only it leaves the queue (the visible state recomputes without it: the rollback), and its record stays as failed. */
function fail<S extends Fields>(replica: Replica<S>, head: Queued<S>, code: OperationErrorCode, status?: number, cause?: unknown): void {
  const error = { code, status };
  batch(() => {
    replica.queue.update((queue) => queue.filter((q) => q !== head));
    recordFailed(head.op.id, error);
  });
  if (head.op.retryable)
    kept.set(head.op.id, { replica: replica as unknown as Replica<Fields>, queued: head as unknown as Queued<Fields> });
  const failure = new OperationError(code, recordOf(head, "failed", error), status, { cause });
  for (const settler of head.settlers) settler.reject(failure);
}

// A PATCH carries one op, so its failure is attributed to exactly that op and a later edit is never lost with it.
// shortcut: N queued ops are N sequential round trips, each carrying its whole fields; upgrade to batching consecutive ops of one field if queue depth ever shows in use.
/** Sends the head of the queue, one op per PATCH, one PATCH in flight per replica. */
async function pump<S extends Fields>(replica: Replica<S>): Promise<void> {
  if (replica.inflight !== null || !untracked(sessionUser)) return;
  const head = untracked(replica.queue)[0];
  if (!head) return;
  const epoch = replica.epoch;
  let rebases = 0;
  replica.inflight = head.op.id;
  for (;;) {
    const changes = changeset(head.op, untracked(replica.confirmed));
    if (Object.keys(changes).length === 0) {
      confirm(replica, head);
      break;
    }
    const started = replica.generation;
    let response: Response;
    try {
      response = await request(`/api/v1/data/documents/${encodeURIComponent(replica.name)}`, "PATCH", {
        revision: replica.revision,
        changes,
      });
    } catch (cause) {
      if (replica.epoch !== epoch) return;
      fail(replica, head, "network", undefined, cause);
      break;
    }
    if (replica.epoch !== epoch) return;
    if (response.status === 401) {
      fail(replica, head, "unauthorized");
      break;
    }
    if (!response.ok && response.status !== 409) {
      fail(replica, head, "http", response.status);
      break;
    }
    const doc = await readDocument(response);
    if (replica.epoch !== epoch) return;
    if (!doc) {
      fail(replica, head, "invalid-response", response.status);
      break;
    }
    if (response.ok) {
      confirm(replica, head, { doc, started });
      break;
    }
    // 409: the server's state is the confirmed state; the next pass computes this op's changes over it.
    adopt(replica, doc, started);
    rebases += 1;
    if (rebases > MAX_REBASES) {
      fail(replica, head, "conflict", response.status);
      break;
    }
  }
  replica.inflight = null;
  void pump(replica);
}

function submit<S extends Fields>(replica: Replica<S>, entry: Queued<S>): void {
  const { queue, replaced } = enqueue(untracked(replica.queue), entry, replica.inflight);
  // A coalesced op's callers wait for the op that replaced it: both promises settle together.
  if (replaced) entry.settlers.unshift(...replaced.settlers);
  batch(() => {
    replica.queue.set(queue);
    recordPending(recordOf(entry, "pending"), replaced?.op.id);
  });
  void pump(replica);
}

function dispatch<S extends Fields, R>(replica: Replica<S>, spec: RunSpec<S, R>): Promise<R> {
  if (!untracked(sessionUser)) return reject(spec, "signed-out");
  const target = spec.target ?? "";
  if (spec.mode === "pessimistic") {
    // A double press never makes a second op: the caller waits for the one pending.
    const pending = untracked(replica.queue).find((q) => q.op.mode === "pessimistic" && q.op.kind === spec.kind && q.op.target === target);
    if (pending) {
      const joined = new Promise<R>((resolve, rejectWith) =>
        pending.settlers.push({ resolve: (value) => resolve(value as R), reject: rejectWith }),
      );
      joined.catch(() => {});
      return joined;
    }
  }
  const { result, payload, ...rest } = spec;
  const op: Op<S> = { ...rest, id: newId(), target };
  const promise = new Promise<R>((resolve, rejectWith) => {
    const entry: Queued<S> = {
      op,
      result,
      payload,
      at: Date.now(),
      settlers: [{ resolve: (value) => resolve(value as R), reject: rejectWith }],
    };
    submit(replica, entry);
  });
  // A caller that does not await the promise is not an unhandled rejection; one that awaits it still sees the rejection.
  promise.catch(() => {});
  return promise;
}

/** Declares a namespace: its initial state (whose keys are the fields a bootstrap document must hold) and its replica. */
export function defineNamespace<S extends Fields>(name: string, initial: S): Namespace<S> {
  const confirmed = signal<S>(initial);
  const queue = signal<readonly Queued<S>[]>([]);
  // shortcut: replaying the queue is O(queue length x apply cost) per change. The queue holds the unsent ops plus one in flight and coalescing bounds it; upgrade to a memoised fold if a profile shows it.
  const visible = computed(() =>
    visibleState(
      queue().map((q) => q.op),
      confirmed(),
    ),
  );
  const replica: Replica<S> = {
    name,
    initial,
    loaded: false,
    revision: 0,
    generation: 0,
    epoch: 0,
    inflight: null,
    confirmed,
    queue,
    visible,
    hydrated: new Map(),
  };
  replicas.set(name, replica as unknown as Replica<Fields>);
  return {
    field: (key) => computed(() => visible()[key]),
    run: (spec) => dispatch(replica, spec),
    hydrated(key, initial, parse) {
      const value = signal(initial);
      replica.hydrated.set(key, { initial, parse, value: value as Signal<unknown> });
      return value;
    },
  };
}

installHooks({
  retry(id) {
    const entry = kept.get(id);
    if (!entry) return;
    kept.delete(id);
    submit(entry.replica, { ...entry.queued, at: Date.now(), settlers: [] });
  },
  forget: (id) => void kept.delete(id),
});

/** Sign-out: every replica goes back to its initial state, its queued operations reject, and the ledger empties. */
function reset(): void {
  batch(() => {
    for (const replica of replicas.values()) {
      const dropped = replica.queue();
      replica.epoch += 1;
      replica.generation += 1;
      replica.revision = 0;
      replica.loaded = false;
      replica.inflight = null;
      replica.confirmed.set(replica.initial);
      replica.queue.set([]);
      for (const field of replica.hydrated.values()) field.value.set(field.initial);
      for (const queued of dropped) {
        const failure = new OperationError("signed-out", recordOf(queued, "failed", { code: "signed-out" }));
        for (const settler of queued.settlers) settler.reject(failure);
      }
    }
    kept.clear();
    resetLedger();
  });
}

effect(() => {
  if (sessionUser() === null) untracked(reset);
});

const bootRequest = signal(0);

/** The workspace load: `{ signedIn }` once a load ended. Retry and refresh are `boot.refetch()`; a new sign-in is `reloadBoot()`. */
export const boot = resource(bootRequest, async (_request, { signal: abort }) => {
  if (!(await loadSessionToken())) {
    if (!abort.aborted) sessionUser.set(null);
    return { signedIn: false };
  }
  const started = new Map<string, number>(Array.from(replicas, ([name, replica]) => [name, replica.generation] as const));
  const response = await request("/api/v1/data/bootstrap", "GET", undefined, abort);
  if (abort.aborted) return { signedIn: false };
  if (response.status === 401) {
    sessionUser.set(null);
    return { signedIn: false };
  }
  if (!response.ok) throw new Error("bootstrap");
  const data: unknown = await response.json();
  if (abort.aborted) return { signedIn: false };
  if (!object(data) || !object(data.documents)) throw new Error("Invalid bootstrap response");
  // Every document is validated before any is adopted, so a malformed namespace never half-loads.
  const loaded = new Map<string, Document>();
  const hydrate: (() => void)[] = [];
  for (const [name, replica] of replicas) {
    const doc = document(data.documents[name]);
    for (const key of Object.keys(replica.initial)) if (!(key in doc.state)) throw new Error(`Missing ${name}.${key} in bootstrap`);
    for (const [key, field] of replica.hydrated) {
      if (!(key in doc.state)) continue;
      const parsed = field.parse(doc.state[key]);
      hydrate.push(() => field.value.set(parsed));
    }
    loaded.set(name, doc);
  }
  const currentUser = sessionIdentity(data.user);
  batch(() => {
    for (const [name, replica] of replicas) adopt(replica, loaded.get(name)!, started.get(name)!);
    for (const apply of hydrate) apply();
    sessionUser.set(currentUser);
  });
  return { signedIn: true };
});

/** Starts a load after a sign-in. */
export const reloadBoot = () => bootRequest.update((n) => n + 1);

export const bootStage = (): "loading" | "error" | "ready" =>
  boot() === undefined
    ? boot.state() === "errored"
      ? "error"
      : "loading"
    : boot.loading() && sessionUser() === null
      ? "loading"
      : "ready";
