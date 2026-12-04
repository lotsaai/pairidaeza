import { settingsSections } from "../settings";
import { MemorySettings } from "./pages/Memory";

settingsSections.add("memory", [
  {
    id: "memory",
    order: 50,
    label: "Memory",
    icon: "brain",
    description: "What your bots remember between chats.",
    closeLabel: "Close memory settings",
    fullWidth: true,
    page: MemorySettings,
  },
]);
