import { settingsSections } from "../settings";
import { VoiceSettings } from "./pages/Voice";

settingsSections.add("voice", [
  {
    id: "voice",
    order: 60,
    label: "Voice",
    icon: "volume-2",
    description: "Calls, dictation, and replies read aloud.",
    closeLabel: "Close voice settings",
    page: VoiceSettings,
  },
]);
