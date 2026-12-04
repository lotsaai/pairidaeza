// The sync layer. Each namespace's state is held in signals, one per document field. A change sets the signal, then `save` sends
// the field's current value in a PATCH; `commit` sends values and sets the signals once the server confirms. One PATCH is in
// flight per namespace. Server answers are decoded by the native module (`Decode`) into the generated document types. The
// ledger (ops.ts) records what is pending or failed.
import { batch, effect, resource, type Signal, signal, untracked } from "nsh";
import { type Bootstrap, Decode } from "pairidaeza/native";
import { authenticatedRequest, loadSessionToken, sessionUser } from "./auth";
import { newId } from "./id";
import {
  installHooks,
  OperationError,
  type OperationErrorCode,
  type OpKind,
  type OpPayload,
  type OpRecord,
  recordConfirmed,
  recordFailed,
  recordPending,
  reject,
  resetLedger,
  runFollowUps,
} from "./ops";

let request = authenticatedRequest;
/** Replaces how the layer sends its requests. Test entries hold answers with it (answer-gate.ts); the app keeps `authenticatedRequest`. */
export function setTransport(send: typeof authenticatedRequest): void {
  request = send;
}

/** Sends one request the way the layer does, so test entries hold bot endpoint answers too. */
export const send: typeof authenticatedRequest = (...args) => request(...args);

// shortcut: JSON.stringify compares key order too, so equal values in another order cost one redundant field in a PATCH and never a wrong result; upgrade to a stable stringify when profiling shows it.
const sameJson = <T>(a: T, b: T) => a === b || JSON.stringify(a) === JSON.stringify(b);

/** A namespace's document as the server holds it. */
export interface NamespaceDocument<S> {
  revision: number;
  state: S;
}

/** How a namespace reads the server: its document in the bootstrap, and a document a PATCH answers with. */
export interface NamespaceSource<S> {
  select(bootstrap: Bootstrap): NamespaceDocument<S>;
  decode(text: string): NamespaceDocument<S>;
}

/** An optimistic save: the caller already set the signals of `fields`. */
export interface SaveSpec<S, R = void> {
  kind: OpKind;
  target?: string;
  fields: readonly (keyof S)[];
  /** What the promise resolves with once confirmed. */
  result?: R;
  /** Offered again after a failure: it sends the fields' values at that time. */
  retryable?: boolean;
  /** Sets again, before a retry sends, what the failure put back to the server's values. */
  redo?: () => void;
  /** Kept on the ledger record. */
  payload?: OpPayload;
}

/** A pessimistic change: the signals take `values` once the server confirms them. */
export interface CommitSpec<S, R> {
  kind: OpKind;
  target?: string;
  values: Partial<S>;
  /** What the promise resolves with once confirmed. */
  result?: R;
  retryable?: boolean;
  payload?: OpPayload;
}

export interface Namespace<S> {
  /** One field of the document. Set it to change the field; `save` sends it. */
  field<K extends keyof S>(key: K): Signal<S[K]>;
  /** Sends the current values of `fields`. When the server refuses them, each field the user has not changed since goes back to the server's value. */
  save<R = void>(spec: SaveSpec<S, R>): Promise<R>;
  /** Sends `values`; the fields take them once the server confirms. A second commit of the same kind and target joins the pending one. */
  commit<R = void>(spec: CommitSpec<S, R>): Promise<R>;
}

/** What the layer does with every namespace, whatever its state: load the bootstrap, and forget everything on sign-out. */
interface Registered {
  load(bootstrap: Bootstrap): void;
  reset(): void;
}

const registered: Registered[] = [];
/** Retries of failed, retryable saves and commits. */
const retries = new Map<string, () => void>();

installHooks({
  retry(id) {
    const again = retries.get(id);
    retries.delete(id);
    again?.();
  },
  forget: (id) => void retries.delete(id),
});

type Outcome<S> =
  | { ok: true; doc: NamespaceDocument<S> | null }
  | { ok: false; code: OperationErrorCode; status?: number; doc?: NamespaceDocument<S> };

function newRecord(
  spec: { kind: OpKind; target?: string; retryable?: boolean; payload?: OpPayload },
  mode: OpRecord["mode"],
  id: string,
): OpRecord {
  return {
    id,
    kind: spec.kind,
    target: spec.target ?? "",
    mode,
    status: "pending",
    retryable: spec.retryable === true,
    payload: spec.payload,
    at: Date.now(),
  };
}

function failure(record: OpRecord, code: OperationErrorCode, status?: number): OperationError {
  const error = { code, status };
  recordFailed(record.id, error);
  return new OperationError(code, { ...record, status: "failed", error }, status);
}

/** Declares a namespace: its initial state (whose fields a bootstrap document must hold), where it reads the server, and its signals. */
export function defineNamespace<S extends object>(name: string, initial: S, source: NamespaceSource<S>): Namespace<S> {
  const fields = {} as { [K in keyof S]: Signal<S[K]> };
  for (const key in initial) fields[key] = signal(initial[key]);
  /** The server's values at `revision`. */
  let server: S = { ...initial };
  let revision = 0;
  /** +1 on sign-out: answers of an older epoch are dropped. */
  let epoch = 0;
  /** The PATCH in flight, if any: the next one waits for it. */
  let tail: Promise<void> = Promise.resolve();
  /** Pending commits by kind and target. */
  const commits = new Map<string, Promise<void>>();

  /** Takes the server's document. A field whose signal differs from `kept` (its value when the request went out) was changed since and keeps that change. */
  const adopt = (doc: NamespaceDocument<S>, kept?: Partial<S>) => {
    if (doc.revision < revision) return;
    revision = doc.revision;
    server = doc.state;
    batch(() => {
      for (const key in fields) {
        const current = untracked(fields[key]);
        if (kept && key in kept && current !== kept[key]) continue;
        if (!sameJson(current, doc.state[key])) fields[key].set(doc.state[key]);
      }
    });
  };

  /** Puts each field of `kept` back to the server's value unless the user changed it since. */
  const restore = (kept: Partial<S>) => {
    batch(() => {
      for (const key in kept) {
        if (untracked(fields[key]) === kept[key]) fields[key].set(server[key]);
      }
    });
  };

  /** Sends `changes()` once the PATCH before it answered. */
  const patch = (changes: () => Partial<S>): Promise<{ outcome: Outcome<S>; sent: Partial<S> }> => {
    const started = epoch;
    const run = tail.then(async () => {
      const sent = changes();
      const body: Partial<S> = {};
      for (const key in sent) if (!sameJson(sent[key], server[key])) body[key] = sent[key];
      if (Object.keys(body).length === 0) return { outcome: { ok: true, doc: null } satisfies Outcome<S>, sent };
      let response: Response;
      try {
        response = await request(`/api/v1/data/documents/${encodeURIComponent(name)}`, "PATCH", { revision, changes: body });
      } catch {
        return { outcome: { ok: false, code: "network" } satisfies Outcome<S>, sent };
      }
      if (epoch !== started) return { outcome: { ok: false, code: "signed-out" } satisfies Outcome<S>, sent };
      if (response.status === 401) return { outcome: { ok: false, code: "unauthorized" } satisfies Outcome<S>, sent };
      if (!response.ok && response.status !== 409)
        return { outcome: { ok: false, code: "http", status: response.status } satisfies Outcome<S>, sent };
      let doc: NamespaceDocument<S>;
      try {
        doc = source.decode(await response.text());
      } catch {
        return { outcome: { ok: false, code: "invalid-response", status: response.status } satisfies Outcome<S>, sent };
      }
      if (response.status === 409) return { outcome: { ok: false, code: "conflict", status: 409, doc } satisfies Outcome<S>, sent };
      return { outcome: { ok: true, doc } satisfies Outcome<S>, sent };
    });
    tail = run.then(() => {});
    return run;
  };

  const save = <R>(spec: SaveSpec<S, R>, id = newId()): Promise<R> => {
    if (!untracked(sessionUser)) return reject(spec, "signed-out");
    const record = newRecord(spec, "optimistic", id);
    recordPending(record);
    const promise = patch(() => {
      const values: Partial<S> = {};
      for (const key of spec.fields) values[key] = untracked(fields[key]);
      return values;
    }).then(({ outcome, sent }) => {
      if (outcome.ok) {
        if (outcome.doc) adopt(outcome.doc, sent);
        recordConfirmed(record.id);
        runFollowUps(spec.result, record);
        return spec.result as R;
      }
      if (outcome.doc) adopt(outcome.doc, {});
      else restore(sent);
      if (spec.retryable)
        retries.set(record.id, () => {
          spec.redo?.();
          void save(spec, record.id);
        });
      throw failure(record, outcome.code, outcome.status);
    });
    promise.catch(() => {});
    return promise;
  };

  const commit = <R>(spec: CommitSpec<S, R>, id = newId()): Promise<R> => {
    if (!untracked(sessionUser)) return reject(spec, "signed-out");
    const slot = `${spec.kind}\u0000${spec.target ?? ""}`;
    const record = newRecord(spec, "pessimistic", id);
    const joined = commits.get(slot);
    if (joined) return joined.then(() => spec.result as R);
    recordPending(record);
    const promise = patch(() => ({ ...spec.values })).then(({ outcome }) => {
      if (outcome.ok) {
        adopt(outcome.doc ?? { revision, state: { ...server, ...spec.values } });
        recordConfirmed(record.id);
        runFollowUps(spec.result, record);
        return spec.result as R;
      }
      if (outcome.doc) adopt(outcome.doc);
      if (spec.retryable) retries.set(record.id, () => void commit(spec, record.id).catch(() => {}));
      throw failure(record, outcome.code, outcome.status);
    });
    const settled = promise.then(
      () => {},
      () => {},
    );
    commits.set(slot, settled);
    void settled.then(() => commits.delete(slot));
    promise.catch(() => {});
    return promise;
  };

  registered.push({
    // A snapshot older than what a save already confirmed is ignored (`adopt` compares revisions).
    load: (bootstrap) => adopt(source.select(bootstrap)),
    reset: () => {
      epoch += 1;
      revision = 0;
      server = { ...initial };
      tail = Promise.resolve();
      commits.clear();
      for (const key in fields) fields[key].set(initial[key]);
    },
  });

  return {
    field: (key) => fields[key],
    save: (spec) => save(spec),
    commit: (spec) => commit(spec),
  };
}

/** Sign-out: every namespace goes back to its initial state, pending saves are dropped, and the ledger empties. */
function reset(): void {
  batch(() => {
    for (const namespace of registered) namespace.reset();
    retries.clear();
    resetLedger();
  });
}

effect(() => {
  if (sessionUser() === null) untracked(reset);
});

/** The last bootstrap, for state other endpoints write and the bootstrap only reads (bots). */
export const bootstrapped = signal<Bootstrap | null>(null);

const bootRequest = signal(0);

/** The workspace load: `{ signedIn }` once a load ended. Retry and refresh are `boot.refetch()`; a new sign-in is `reloadBoot()`. */
export const boot = resource(bootRequest, async (_request, { signal: abort }) => {
  if (!(await loadSessionToken())) {
    if (!abort.aborted) sessionUser.set(null);
    return { signedIn: false };
  }
  const response = await request("/api/v1/data/bootstrap", "GET", undefined, abort);
  if (abort.aborted) return { signedIn: false };
  if (response.status === 401) {
    sessionUser.set(null);
    return { signedIn: false };
  }
  if (!response.ok) throw new Error("bootstrap");
  // Decoded whole before any namespace takes its document, so a malformed one never half-loads.
  const bootstrap = Decode.bootstrap(await response.text());
  if (abort.aborted) return { signedIn: false };
  batch(() => {
    for (const namespace of registered) namespace.load(bootstrap);
    bootstrapped.set(bootstrap);
    sessionUser.set(bootstrap.user);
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
