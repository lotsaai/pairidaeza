import { effect, setColorScheme, signal } from "nsh";
import { AccountDecoder, type Bootstrap, type LabFeature, type Preferences } from "pairidaeza/native";
import { RequestError, send } from "../../lib/auth";

export type { Appearance, LabFeature, Preferences, SidebarDensity } from "pairidaeza/native";

/** The caller's preferences as the server last confirmed them, with the changes on their way shown already. */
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

/** Takes the preferences of a workspace load. */
export function loadPreferences(bootstrap: Bootstrap): void {
  preferences.set(bootstrap.preferences);
}

export const currentPreferences = () => preferences();
export const currentAppearance = () => preferences().appearance;
/** Row size in the sidebar: comfortable shows previews and times, compact shows a status line only. */
export const sidebarDensity = () => preferences().sidebarDensity;

/** The colour scheme follows the appearance, whoever changed it (this device, another one, a reload), while the caller lives. */
export function useAppearance() {
  effect(() => setColorScheme(preferences().appearance));
}

/** Sends `patch` and answers the preferences the server holds after it. */
async function save(patch: Partial<Preferences> | { labToggle: { feature: LabFeature; enabled: boolean } }): Promise<Preferences> {
  const response = await send("/api/v1/me/preferences", "PATCH", patch);
  if (!response.ok) throw new RequestError("http", response.status);
  return AccountDecoder.preferences(await response.text());
}

/** Changes a preference this device shows at once (rakazo keeps these on the device): it goes back when the server refuses it, unless
 * it was changed again meanwhile. */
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

/** Changes a preference rakazo saves on the account first (bot style, timezone, the chat switches it keeps on the server): it shows
 * once the server holds it. */
export async function savePreference<K extends keyof Preferences>(key: K, value: Preferences[K]): Promise<void> {
  const saved = await save({ [key]: value });
  preferences.update((all) => ({ ...all, [key]: saved[key] }));
}

/** The Labs features the server lists in its order (rakazo `LAB_FEATURES`). */
const labOrder: readonly LabFeature[] = ["mail", "calendar", "board", "collections", "brief_updates"];

/** A Labs switch's save is on its way: every switch waits for it (rakazo LabsSettingsPanel.tsx:18-22, `disabled={save.pending}`). */
const labSave = signal(false);
export const labSaving = () => labSave();

/** Turns one Labs feature on or off: it shows at once, takes the server's list once saved and goes back when the server refuses
 * (rakazo shell-overlays.tsx:235-249). */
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
