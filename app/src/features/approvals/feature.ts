import type { SettingsSection } from "../settings";
import { ApprovalsSettings } from "./pages/Approvals";

/** The Approvals page of settings. */
export const approvalsSettings: SettingsSection = {
  id: "approvals",
  order: 30,
  label: "Approvals",
  icon: "shield-check",
  description: "When bots check with you before acting.",
  page: ApprovalsSettings,
};
