import { settingsSections } from "../settings";
import { ApprovalsSettings } from "./pages/Approvals";

settingsSections.add("approvals", [
  {
    id: "approvals",
    order: 30,
    label: "Approvals",
    icon: "shield-check",
    description: "When bots check with you before acting.",
    page: ApprovalsSettings,
  },
]);
