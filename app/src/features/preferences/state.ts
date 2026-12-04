import { effect, setColorScheme } from "nsh";
import { type Appearance, Kept, type Preferences, type SidebarDensity } from "pairidaeza/native";
import { persisted } from "../../lib/persisted";
import { fixtures } from "../../lib/fixtures";

export type { Appearance, Preferences, SidebarDensity } from "pairidaeza/native";

const preferences = fixtures.field("preferences");
const appearance = fixtures.field("appearance");

export const currentPreferences = () => preferences();
export function setPreference<K extends keyof Preferences>(key: K, value: Preferences[K]): Promise<void> {
  // Letting bots use the computer grants access: it waits for the server. The other preferences are reversible.
  const grants = key === "letBotsUseComputer";
  if (preferences()[key] === value) return Promise.resolve();
  const next = { ...preferences(), [key]: value };
  if (grants) return fixtures.commit({ kind: "preference.set", target: key, values: { preferences: next } });
  preferences.set(next);
  return fixtures.save({ kind: "preference.set", target: key, fields: ["preferences"] });
}

export const currentAppearance = () => appearance();

// The colour scheme follows the appearance, whoever changed it (this device, another one, a refresh).
effect(() => setColorScheme(currentAppearance()));

export const setAppearance = (value: Appearance): Promise<void> => {
  if (appearance() === value) return Promise.resolve();
  appearance.set(value);
  return fixtures.save({ kind: "appearance.set", fields: ["appearance"] });
};

/** Row size in the sidebar: comfortable shows previews and times, compact shows a status line only. Kept on this device. */
export const sidebarDensity = persisted<SidebarDensity>("pairidaeza.sidebarDensity", "comfortable", (text) => Kept.sidebarDensity(text));
