import { batch, signal } from "nsh";
import { type ApprovalMode, type ApprovalModeSettings, ApprovalsDecoder } from "pairidaeza/native";
import { answer, errorText } from "../../lib/requests";

/** The account's approval mode as the server last answered it; null until the first read. */
const settings = signal<ApprovalModeSettings | null>(null);
const reading = signal(false);
const readFailure = signal<string | null>(null);

let reads = 0;
/** Reads the account's approval mode, which Settings and the Models page show. */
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

/** The account's approval mode; null until it is read. */
export const approvalMode = () => settings()?.mode ?? null;
/** The mode with whether an approval model is set (rakazo `autoReview.get`). */
export const approvalSettings = () => settings();
/** The mode is being read and none was read yet (react-query `isPending`). */
export const approvalModeLoading = () => reading() && settings() === null;
export const approvalModeFailure = () => readFailure();

/** Saves the account's approval mode and shows what the server answers. */
export async function setMode(mode: ApprovalMode): Promise<void> {
  settings.set(ApprovalsDecoder.mode(await answer("/api/v1/me/approvals/mode", "PUT", { mode })));
}
