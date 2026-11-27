// Pure core of the sync layer: operations over a namespace's state. It imports nothing, so a test file can load it without the native module.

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

// shortcut: JSON.stringify compares key order too, so equal values in another order cost one redundant field in a PATCH and never a wrong result; upgrade to a stable stringify when profiling shows it.
export const sameJson = (a: unknown, b: unknown) => a === b || JSON.stringify(a) === JSON.stringify(b);

/** `ops` applied in order over `base`. Changing a field an op did not declare is a programmer error. */
export function replay<S extends Fields>(ops: readonly Op<S>[], base: S): S {
  let state = base;
  for (const op of ops) {
    const next = op.apply(state);
    for (const key of Object.keys(next)) {
      if (next[key] !== state[key] && !(op.fields as readonly string[]).includes(key))
        throw new Error(`${op.kind} changed undeclared field ${key}`);
    }
    state = next;
  }
  return state;
}

/** The visible state: the optimistic ops replayed over the confirmed state. */
export const visibleState = <S extends Fields>(queue: readonly Op<S>[], confirmed: S): S =>
  replay(
    queue.filter((op) => op.mode === "optimistic"),
    confirmed,
  );

/** The PATCH body of one op: each declared field it changed, whole. Empty when it changes nothing. */
export function changeset<S extends Fields>(op: Op<S>, confirmed: S): Partial<S> {
  const next = replay([op], confirmed);
  const changes: Record<string, unknown> = {};
  for (const key of op.fields) if (!sameJson(next[key], confirmed[key])) changes[key] = next[key];
  return changes as Partial<S>;
}

/** Server state over the current one, keeping the reference of every field whose value is unchanged. Fields the namespace does not declare are ignored. */
export function mergeState<S extends Fields>(current: S, server: Record<string, unknown>): S {
  const next: Record<string, unknown> = { ...current };
  for (const key of Object.keys(current)) {
    if (key in server && !sameJson(server[key], current[key])) next[key] = server[key];
  }
  return next as S;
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
