import type { SearchSource } from "../search";
import { offeredSections, openSettings, type SettingsSection } from "./Settings";

/** The palette's way into each settings section offered now (rakazo apps/web/src/pages/shell/use-palette-actions.ts:118-124). */
export function settingsSearch(sections: readonly SettingsSection[]): SearchSource {
  return {
    order: 1000,
    entries: () =>
      offeredSections(sections).map((section) => ({
        item: { id: `settings-${section.id}`, label: `Settings: ${section.label}`, keywords: section.keywords, group: "Actions" },
        choose: () => openSettings(section.id),
      })),
  };
}
