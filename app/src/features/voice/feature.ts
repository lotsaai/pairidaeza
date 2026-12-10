import type { SettingsSection } from "../settings";
import { VoiceSettings } from "./pages/Voice";

/** The Voice page of settings. */
export const voiceSettings: SettingsSection = {
  id: "voice",
  order: 60,
  label: "Voice",
  icon: "volume-2",
  description: "Calls, dictation, and replies read aloud.",
  closeLabel: "Close voice settings",
  page: VoiceSettings,
};
