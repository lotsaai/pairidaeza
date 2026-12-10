import { signal } from "nsh";
import {
  ApprovalsDecoder,
  type ApprovalMode,
  type ApprovalRule,
  type ApprovalsState,
  type Bootstrap,
  type SpendingLimit,
} from "pairidaeza/native";
import { mockDocument } from "../../lib/fixtures";

const document = mockDocument<ApprovalsState>("approvals", (text) => ApprovalsDecoder.decode(text));
const state = signal<ApprovalsState>({
  mode: "ask",
  checkerAvailable: false,
  rules: [],
  tools: [],
  explicitApproval: {},
  spending: { shown: false, limit: null, spent: 0 },
  payments: [],
});

export function loadApprovals(bootstrap: Bootstrap): void {
  if (document.load(bootstrap.user.id, bootstrap.documents.approvals)) state.set(bootstrap.documents.approvals.state);
}

export const approvalMode = () => state().mode;
export const checkerAvailable = () => state().checkerAvailable;
export const rules = () => state().rules;
export const tools = () => state().tools;
export const explicitApproval = () => state().explicitApproval;
export const spending = () => state().spending;
export const payments = () => state().payments;

export async function setMode(mode: ApprovalMode): Promise<void> {
  if (approvalMode() === mode) return;
  await document.patch(() => ({ mode }));
  state.update((current) => ({ ...current, mode }));
}

export async function putRule(rule: ApprovalRule): Promise<void> {
  let next: ApprovalRule[] = [];
  await document.patch(() => {
    next = [
      ...rules().filter((other) => other.matchKind !== rule.matchKind || other.matchValue.toLowerCase() !== rule.matchValue.toLowerCase()),
      rule,
    ];
    return { rules: next };
  });
  state.update((current) => ({ ...current, rules: next }));
}

export async function removeRule(rule: ApprovalRule): Promise<void> {
  let next: ApprovalRule[] = [];
  await document.patch(() => {
    next = rules().filter((other) => !(other.matchKind === rule.matchKind && other.matchValue === rule.matchValue));
    return { rules: next };
  });
  state.update((current) => ({ ...current, rules: next }));
}

export async function setSpendingLimit(limit: SpendingLimit | null): Promise<void> {
  let next = spending();
  await document.patch(() => {
    next = { ...spending(), limit, spent: limit ? spending().spent : 0 };
    return { spending: next };
  });
  state.update((current) => ({ ...current, spending: next }));
}
