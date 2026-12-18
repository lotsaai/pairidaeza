import { resource } from "nsh";
import { type ApprovalMode, ApprovalsDecoder } from "pairidaeza/native";
import { sessionUser } from "../../lib/auth";
import { answer, errorText } from "../../lib/requests";
import { savedApprovalModel } from "../models";

// Read again when the saved approval model changes, which decides whether a model can approve.
const read = resource(
  () => {
    const user = sessionUser();
    return user && JSON.stringify([user.id, savedApprovalModel()]);
  },
  async (_, { signal: abort }) => ApprovalsDecoder.mode(await answer("/api/v1/me/approvals/mode", "GET", undefined, abort)),
);

export const approvalMode = () => read()?.mode ?? null;
export const approvalSettings = () => read() ?? null;
export const approvalModeLoading = () => read.state() === "pending";
export function approvalModeFailure(): string | null {
  const error = read.error();
  return error === undefined ? null : errorText(error, "Could not load approval rules");
}

export async function setMode(mode: ApprovalMode): Promise<void> {
  read.mutate(ApprovalsDecoder.mode(await answer("/api/v1/me/approvals/mode", "PUT", { mode })));
}
