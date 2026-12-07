// The ledger: one signal holding a record of every operation that is pending or failed. The UI reads only the selectors below;
// only api.ts writes it, through the record* functions.
//
// A failed response can hide a write the server did apply (the request succeeded, the answer was lost). The failed record then
// reports a change that exists on the server; the next refresh or the next 409 shows the server's truth.
import { type Accessor, signal } from "nsh";
import type { PluginPart } from "pairidaeza/native";
import { newId } from "./id";

export type OpMode = "optimistic" | "pessimistic";

export type OpKind = string;
/** A list of kinds matches any of them; an omitted target matches every target. */
export interface OpRef {
  kind: OpKind | readonly OpKind[];
  target?: string;
}

export type OperationErrorCode =
  /** fetch rejected */
  | "network"
  /** a status other than 2xx and 409 */
  | "http"
  /** 409 three times in a row */
  | "conflict"
  /** 401 that a token refresh did not cure */
  | "unauthorized"
  /** dispatched with no session */
  | "signed-out"
  /** a 2xx body that is not a document */
  | "invalid-response"
  /** refused before sending: a precondition the store checks */
  | "rejected"
  /** a tracked non-document action threw */
  | "failed";

/** What a record keeps about its operation, tagged by the operation that set it: one member per kind that sets a payload. */
export type OpPayload =
  /** The card spins the answer that is on its way and disables the others. */
  | { readonly op: "ask.answer"; readonly answer: string }
  /** Only the button of the part that is changing spins. */
  | { readonly op: "plugin.setPart"; readonly part: PluginPart }
  | { readonly op: "plugin.signIn"; readonly servers: readonly string[] }
  | { readonly op: "bot.assignServer"; readonly source: string; readonly server: string };

/** Plain data: JSON-safe, no functions. */
export interface OpRecord {
  readonly id: string;
  readonly kind: OpKind;
  readonly target: string;
  readonly mode: OpMode;
  readonly status: "pending" | "failed";
  readonly error?: { code: OperationErrorCode; status?: number };
  readonly retryable: boolean;
  readonly payload?: OpPayload;
  /** Date.now() at dispatch. */
  readonly at: number;
}

/** What a rejected operation promise carries: the code, the record the ledger kept and, for `http`, the status. */
export class OperationError extends Error {
  readonly name = "OperationError";
  constructor(
    readonly code: OperationErrorCode,
    readonly op: OpRecord,
    readonly status?: number,
    options?: { cause?: Error },
  ) {
    super(code, options);
  }
}

const records = signal<readonly OpRecord[]>([]);

/** The ledger (read only). */
export const operations: Accessor<readonly OpRecord[]> = () => records();

const matches = (ref: OpRef, record: OpRecord) => {
  const kinds = typeof ref.kind === "string" ? [ref.kind] : ref.kind;
  return kinds.includes(record.kind) && (ref.target === undefined || ref.target === record.target);
};
const sameSlot = (a: OpRecord, b: OpRecord) => a.kind === b.kind && a.target === b.target;

/** The pending record of `ref`, tracked where read. */
export const pendingOp = (ref: OpRef): OpRecord | undefined => records().find((r) => r.status === "pending" && matches(ref, r));
/** The failed record of `ref`, tracked where read. */
export const failedOp = (ref: OpRef): OpRecord | undefined => records().find((r) => r.status === "failed" && matches(ref, r));
export const isPending = (ref: OpRef): boolean => pendingOp(ref) !== undefined;
/** A pessimistic operation of `op` is pending (an optimistic one never dims a control): the control is disabled and shows its busy label. */
export const isBusy = (op?: OpRef): boolean => op !== undefined && pendingOp(op)?.mode === "pessimistic";
export const anyPending = (): boolean => records().some((r) => r.status === "pending");

/** What api.ts installs: re-enqueueing a failed op, and letting go of what it kept for one. */
interface Hooks {
  retry(id: string): void;
  forget(id: string): void;
}
let hooks: Hooks | null = null;
const actionRetries = new Map<string, () => Promise<void>>();
export function installHooks(next: Hooks): void {
  hooks = next;
}

/** Removes a failed record. */
export function dismiss(id: string): void {
  records.update((all) => all.filter((r) => r.id !== id || r.status !== "failed"));
  hooks?.forget(id);
  actionRetries.delete(id);
}

/** Re-enqueues a failed, retryable op under the same id. */
export function retry(id: string): void {
  const action = actionRetries.get(id);
  if (action) {
    actionRetries.delete(id);
    action().catch(() => {});
  } else {
    hooks?.retry(id);
  }
}

/** One line of copy per kind that overrides the line of its error code. */
const kindMessages: Record<OpKind, string> = {
  "session.signOut": "Couldn't log out. Try again.",
  "plugin.preview": "Could not preview plugin",
  "messages.load": "Couldn't load messages. Try again.",
  "messages.older": "Couldn't load earlier messages. Try again.",
};

export function failureMessage(record: OpRecord): string {
  if (record.kind === "bot.update" && record.error?.code === "conflict") {
    return "Bot changed elsewhere. Reload to resolve the conflict; your edits remain here.";
  }
  const own = kindMessages[record.kind];
  if (own) return own;
  switch (record.error?.code) {
    case "network":
      return "Couldn't save. Check your connection and try again.";
    case "conflict":
      return "This changed on another device. Try again.";
    case "unauthorized":
    case "signed-out":
      return "Authentication failed. Try again.";
    case "rejected":
      return "Couldn't do that. Try again.";
    default:
      return "Couldn't save. Try again.";
  }
}

// Writers: api.ts only.

/** Adds a pending record. It replaces a record with the same id (a retry) and an earlier failed record of the same kind and target. */
export function recordPending(record: OpRecord): void {
  for (const prior of records()) {
    if (prior.status === "failed" && sameSlot(record, prior)) actionRetries.delete(prior.id);
  }
  records.update((all) => [...all.filter((r) => r.id !== record.id && !(r.status === "failed" && sameSlot(r, record))), record]);
}

export function recordConfirmed(id: string): void {
  records.update((all) => all.filter((r) => r.id !== id));
}

export function recordFailed(id: string, error: { code: OperationErrorCode; status?: number }): void {
  records.update((all) => all.map((r) => (r.id === id ? { ...r, status: "failed" as const, error } : r)));
}

/** Sign-out: the ledger empties. */
export function resetLedger(): void {
  actionRetries.clear();
  records.set([]);
}

// Registry: follow-ups declared once per operation kind.

const followUps = new Map<string, Map<OpKind, (result: never, record: OpRecord) => void>>();

/** Registers by `(owner, kind)`: a second registration with the same pair replaces the first, so a hot update never doubles a follow-up. */
export function onConfirmed<R>(owner: string, kind: OpKind, fn: (result: R, record: OpRecord) => void): void {
  let kinds = followUps.get(owner);
  if (!kinds) followUps.set(owner, (kinds = new Map()));
  kinds.set(kind, fn as (result: never, record: OpRecord) => void);
}

/** Runs the follow-ups of a confirmed op; api.ts calls it after the confirmed state was adopted. */
export function runFollowUps<R>(result: R, record: OpRecord): void {
  for (const kinds of followUps.values()) {
    const fn = kinds.get(record.kind) as ((result: R, record: OpRecord) => void) | undefined;
    if (!fn) continue;
    try {
      fn(result, record);
    } catch (error) {
      console.error(`Follow-up of ${record.kind} failed`, error);
    }
  }
}

const newRecord = (ref: OpRef & { kind: OpKind }, status: OpRecord["status"], error?: OpRecord["error"]): OpRecord => ({
  id: newId(),
  kind: ref.kind,
  target: ref.target ?? "",
  mode: "pessimistic",
  status,
  error,
  retryable: false,
  at: Date.now(),
});

/** A non-document action in the ledger (sign out, a bot's own endpoint): pending while `work` runs, gone once it resolves (its follow-ups get the result), failed when it throws. */
export function track<T>(
  ref: OpRef & { kind: OpKind; retry?: () => Promise<void>; payload?: OpPayload },
  work: () => Promise<T>,
): Promise<T> {
  const record = { ...newRecord(ref, "pending"), retryable: ref.retry !== undefined, payload: ref.payload };
  recordPending(record);
  const run = async () => {
    try {
      const value = await work();
      recordConfirmed(record.id);
      runFollowUps(value, record);
      return value;
    } catch (cause) {
      if (ref.retry && records().some((current) => current.id === record.id)) actionRetries.set(record.id, ref.retry);
      recordFailed(record.id, { code: "failed" });
      throw new OperationError("failed", { ...record, status: "failed", error: { code: "failed" } }, undefined, {
        cause: cause instanceof Error ? cause : new Error(String(cause)),
      });
    }
  };
  const promise = run();
  promise.catch(() => {});
  return promise;
}

/** A failed record with no network: a precondition the store checks refused the action. */
export function reject(ref: OpRef & { kind: OpKind }, code: OperationErrorCode): Promise<never> {
  const record = newRecord(ref, "failed", { code });
  recordPending(record);
  const promise = Promise.reject(new OperationError(code, record));
  promise.catch(() => {});
  return promise;
}
