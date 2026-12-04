// Search: a command palette over what every feature lists, opened with mod+k.
import { computed, keymap, signal } from "nsh";
import type { CommandItem } from "nsh/base";
import { CommandMenu } from "../../components/CommandMenu";
import { Modal } from "../../components/Modal";
import { registry } from "../../lib/registry";

/** A row of the palette and what choosing it does. */
export interface SearchEntry {
  item: CommandItem;
  choose(): void;
}

/** What a feature lists in the palette; sources show by `order`, lower first. */
export interface SearchSource {
  order: number;
  entries(): SearchEntry[];
}

export const searchSources = registry<SearchSource>();

const sources = computed(() => [...searchSources.items()].sort((a, b) => a.order - b.order));

const open = signal(false);

keymap.bind("mod+k", () => open.set(!open()), { when: "always" });

export function SearchPalette() {
  const entries = () => sources().flatMap((source) => source.entries());
  return (
    <Modal open={open()} onOpenChange={({ open: next }) => open.set(next)} size="lg" flush>
      <CommandMenu
        items={entries().map((entry) => entry.item)}
        autoFocus
        placeholder="Search chats, bots and pages"
        accessibilityLabel="Search"
        onSelect={({ id }) => {
          open.set(false);
          entries()
            .find((entry) => entry.item.id === id)
            ?.choose();
        }}
        onCancel={() => open.set(false)}
        emptyLabel="Nothing matches"
      />
    </Modal>
  );
}
