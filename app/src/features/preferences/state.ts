import { effect, setColorScheme, signal } from "nsh";
import { type Appearance, type Bootstrap, Kept, type Preferences, type SidebarDensity } from "pairidaeza/native";
import { workspace } from "../../lib/fixtures";
import { keep, readKept } from "../../lib/persisted";

export type { Appearance, Preferences, SidebarDensity } from "pairidaeza/native";

const preferences = signal<Preferences>({
  botStyle: "original",
  language: "",
  timezone: "",
  sendWithEnter: false,
  streamReplies: false,
  composerModelPicker: false,
  notificationSounds: false,
  showToolActivity: false,
  loadWebImages: false,
  letBotsUseComputer: false,
  autoUpdate: false,
});
const appearance = signal<Appearance>("system");

/** Takes the preferences and the appearance of a workspace load. */
export function loadPreferences(bootstrap: Bootstrap): void {
  if (!workspace.load(bootstrap.user.id, bootstrap.documents.workspace)) return;
  preferences.set(bootstrap.documents.workspace.state.preferences);
  appearance.set(bootstrap.documents.workspace.state.appearance);
}

export const currentPreferences = () => preferences();

/** Changes one preference. A reversible one shows at once and goes back when the server refuses it (unless it was changed again
 * meanwhile); letting bots use the computer grants access, so it shows once the server has it. */
export async function setPreference<K extends keyof Preferences>(key: K, value: Preferences[K]): Promise<void> {
  const before = preferences()[key];
  if (before === value) return;
  if (key === "letBotsUseComputer") {
    const next = { ...preferences(), [key]: value };
    await workspace.patch({ preferences: next });
    preferences.update((all) => ({ ...all, [key]: value }));
    return;
  }
  const next = { ...preferences(), [key]: value };
  preferences.set(next);
  try {
    await workspace.patch({ preferences: next });
  } catch (error) {
    if (preferences()[key] === value) preferences.update((all) => ({ ...all, [key]: before }));
    throw error;
  }
}

export const currentAppearance = () => appearance();

/** The colour scheme follows the appearance, whoever changed it (this device, another one, a reload), while the caller lives. */
export function useAppearance() {
  effect(() => setColorScheme(appearance()));
}

/** Changes the appearance: it shows at once and goes back when the server refuses it, unless it was changed again meanwhile. */
export async function setAppearance(value: Appearance): Promise<void> {
  const before = appearance();
  if (before === value) return;
  appearance.set(value);
  try {
    await workspace.patch({ appearance: value });
  } catch (error) {
    if (appearance() === value) appearance.set(before);
    throw error;
  }
}

const SIDEBAR_DENSITY = "pairidaeza.sidebarDensity";
const density = signal<SidebarDensity>("comfortable");
/** Row size in the sidebar: comfortable shows previews and times, compact shows a status line only. Kept on this device. */
export const sidebarDensity = () => density();
export function setSidebarDensity(next: SidebarDensity) {
  density.set(next);
  keep(SIDEBAR_DENSITY, next);
}
/** Reads the choice kept on this device. */
export async function loadSidebarDensity(): Promise<void> {
  density.set((await readKept(SIDEBAR_DENSITY, (text) => Kept.sidebarDensity(text))) ?? "comfortable");
}
