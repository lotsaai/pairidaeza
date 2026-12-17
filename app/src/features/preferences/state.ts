import { effect, setColorScheme, signal } from "nsh";
import { AccountDecoder, type Bootstrap, type LabFeature, type Preferences } from "pairidaeza/native";
import { RequestError, send } from "../../lib/auth";

export type { Appearance, LabFeature, Preferences, SidebarDensity } from "pairidaeza/native";

const preferences = signal<Preferences>({
  appearance: "system",
  botAvatarSet: "organic",
  sidebarDensity: "comfortable",
  language: "en",
  timezone: null,
  sendWithEnter: true,
  composerModelPicker: false,
  streamReplies: false,
  showToolActivity: false,
  loadWebImages: false,
  notificationSounds: false,
  callAutoLanguage: false,
  labs: [],
});

export function loadPreferences(bootstrap: Bootstrap): void {
  preferences.set(bootstrap.preferences);
}

export const currentPreferences = () => preferences();
export const currentAppearance = () => preferences().appearance;
export const sidebarDensity = () => preferences().sidebarDensity;

export function useAppearance() {
  effect(() => setColorScheme(preferences().appearance));
}

async function save(patch: Partial<Preferences> | { labToggle: { feature: LabFeature; enabled: boolean } }): Promise<Preferences> {
  const response = await send("/api/v1/me/preferences", "PATCH", patch);
  if (!response.ok) throw new RequestError("http", response.status);
  return AccountDecoder.preferences(await response.text());
}

export async function setPreference<K extends keyof Preferences>(key: K, value: Preferences[K]): Promise<void> {
  const before = preferences()[key];
  if (before === value) return;
  preferences.update((all) => ({ ...all, [key]: value }));
  try {
    await save({ [key]: value });
  } catch (error) {
    if (preferences()[key] === value) preferences.update((all) => ({ ...all, [key]: before }));
    throw error;
  }
}

export async function savePreference<K extends keyof Preferences>(key: K, value: Preferences[K]): Promise<void> {
  const saved = await save({ [key]: value });
  preferences.update((all) => ({ ...all, [key]: saved[key] }));
}

const labOrder: readonly LabFeature[] = ["mail", "calendar", "board", "collections", "brief_updates"];

const labSave = signal(false);
export const labSaving = () => labSave();

export async function toggleLab(feature: LabFeature, enabled: boolean): Promise<void> {
  const before = preferences().labs;
  const shown = (labs: LabFeature[]) => preferences.update((all) => ({ ...all, labs }));
  shown(labOrder.filter((lab) => (lab === feature ? enabled : before.includes(lab))));
  labSave.set(true);
  try {
    shown((await save({ labToggle: { feature, enabled } })).labs);
  } catch (error) {
    shown(before);
    throw error;
  } finally {
    labSave.set(false);
  }
}
