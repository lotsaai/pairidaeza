import { type InitializedResource, resource, setColorScheme, signal } from "nsh";
import { AccountDecoder, type LabFeature, type Preferences } from "pairidaeza/native";
import { RequestError, send, workspaceState } from "../../lib/auth";

export type { Appearance, LabFeature, Preferences, SidebarDensity } from "pairidaeza/native";

// The sign-in's preferences, then each change made here; the window's appearance follows the ones shown.
const preferences: InitializedResource<Preferences> = resource(
  () => workspaceState()?.bootstrap,
  ({ preferences: signedIn }) => {
    setColorScheme(signedIn.appearance);
    return signedIn;
  },
  {
    initialValue: {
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
    },
  },
);

// Every change made here goes through this, so the window's appearance follows the one shown.
function show(next: Preferences): void {
  preferences.mutate(next);
  setColorScheme(next.appearance);
}

export const currentPreferences = () => preferences();
export const currentAppearance = () => preferences().appearance;
export const sidebarDensity = () => preferences().sidebarDensity;

async function save(patch: Partial<Preferences> | { labToggle: { feature: LabFeature; enabled: boolean } }): Promise<Preferences> {
  const response = await send("/api/v1/me/preferences", "PATCH", patch);
  if (!response.ok) throw new RequestError("http", response.status);
  return AccountDecoder.preferences(await response.text());
}

export async function setPreference<K extends keyof Preferences>(key: K, value: Preferences[K]): Promise<void> {
  const before = preferences()[key];
  if (before === value) return;
  show({ ...preferences(), [key]: value });
  try {
    await save({ [key]: value });
  } catch (error) {
    if (preferences()[key] === value) show({ ...preferences(), [key]: before });
    throw error;
  }
}

export async function savePreference<K extends keyof Preferences>(key: K, value: Preferences[K]): Promise<void> {
  const saved = await save({ [key]: value });
  show({ ...preferences(), [key]: saved[key] });
}

const labOrder: readonly LabFeature[] = ["mail", "calendar", "board", "collections", "brief_updates"];

const labSave = signal(false);
export const labSaving = () => labSave();

export async function toggleLab(feature: LabFeature, enabled: boolean): Promise<void> {
  const before = preferences().labs;
  const shown = (labs: LabFeature[]) => show({ ...preferences(), labs });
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
