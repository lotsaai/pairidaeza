import type { SettingsSection } from "../settings";
import { MemorySettings } from "./pages/Memory";

/** The Memory page of settings. */
export const memorySettings: SettingsSection = {
  id: "memory",
  order: 70,
  label: "Memory",
  icon: "brain",
  description: "What your bots remember between chats.",
  closeLabel: "Close memory settings",
  fullWidth: true,
  page: MemorySettings,
};
