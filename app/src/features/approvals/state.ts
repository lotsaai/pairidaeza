import { batch, signal } from "nsh";
import { type ApprovalMode, type ApprovalModeSettings, ApprovalsDecoder } from "pairidaeza/native";
import { answer, errorText } from "../../lib/requests";

const settings = signal<ApprovalModeSettings | null>(null);
const reading = signal(false);
const readFailure = signal<string | null>(null);

let reads = 0;
export function loadApprovals(): void {
  const read = ++reads;
  batch(() => {
    reading.set(true);
    readFailure.set(null);
  });
  void answer("/api/v1/me/approvals/mode").then(
    (text) => {
      if (read !== reads) return;
      batch(() => {
        settings.set(ApprovalsDecoder.mode(text));
        reading.set(false);
      });
    },
    (error) => {
      if (read !== reads) return;
      batch(() => {
        readFailure.set(errorText(error, "Could not load approval rules"));
        reading.set(false);
      });
    },
  );
}

export const approvalMode = () => settings()?.mode ?? null;
export const approvalSettings = () => settings();
export const approvalModeLoading = () => reading() && settings() === null;
export const approvalModeFailure = () => readFailure();

export async function setMode(mode: ApprovalMode): Promise<void> {
  settings.set(ApprovalsDecoder.mode(await answer("/api/v1/me/approvals/mode", "PUT", { mode })));
}
