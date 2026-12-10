// Search: a command palette over what every feature lists, opened with mod+k; a source may also search the server.
import { batch, computed, keymap, signal, Text, View } from "nsh";
import type { CommandItem } from "nsh/base";
import { CommandMenu } from "../../components/CommandMenu";
import { Modal } from "../../components/Modal";
import { TextButton } from "../../components/TextButton";

/** A row of the palette and what choosing it does. */
export interface SearchEntry {
  item: CommandItem;
  /** A second line under the label: the words around a found message. */
  detail?: string;
  /** The server matched it, maybe in another form of the query's words: the palette's own matching never hides it. */
  found?: boolean;
  choose(): void;
}

/** What a feature lists in the palette; sources show by `order`, lower first. A source that asks the server says how that goes. */
export interface SearchSource {
  order: number;
  entries(): SearchEntry[];
  /** Whether its server search is running or failed. */
  status?(): "idle" | "loading" | "failed";
  /** Asks the server again after a failure. */
  retry?(): void;
}

const open = signal(false);
const query = signal("");

/** Opens or closes the palette; it opens on an empty query. */
function setOpen(next: boolean) {
  batch(() => {
    open.set(next);
    if (!next) query.set("");
  });
}

/** What the palette's search line says. */
export const paletteQuery = (): string => query();

/** The palette. `sources` are what the features list in it; the app's entry composes them once. Its mod+k binding lives with it. */
export function SearchPalette(props: { sources: readonly SearchSource[] }) {
  keymap.bind("mod+k", () => setOpen(!open()), { when: "always" });
  const sources = [...props.sources].sort((a, b) => a.order - b.order);
  const loading = computed(() => sources.some((source) => source.status?.() === "loading"));
  const failed = computed(() => sources.filter((source) => source.status?.() === "failed"));
  const entries = computed(() => sources.flatMap((source) => source.entries()));
  return (
    <Modal open={open()} onOpenChange={({ open: next }) => setOpen(next)} size="lg" flush>
      <CommandMenu
        // A found entry holds the query as a keyword, so the palette's matching, which knows one form of a word, keeps it.
        items={entries().map((entry) => (entry.found ? { ...entry.item, keywords: [query()] } : entry.item))}
        query={query()}
        onQueryChange={({ query: next }) => query.set(next)}
        loading={loading()}
        detail={(id) => entries().find((entry) => entry.item.id === id)?.detail}
        autoFocus
        placeholder="Search chats, bots and pages"
        accessibilityLabel="Search"
        onSelect={({ id }) => {
          const entry = entries().find((candidate) => candidate.item.id === id);
          setOpen(false);
          entry?.choose();
        }}
        onCancel={() => setOpen(false)}
        emptyLabel="No results"
        footer={
          <>
            <If when={loading()}>
              <View class="border-t border-border px-3 py-2">
                <Text accessibilityLiveRegion="polite" class="text-sm text-muted-foreground">
                  Searching…
                </Text>
              </View>
            </If>
            <If when={failed().length > 0}>
              <View class="flex-row flex-wrap items-center gap-x-2 gap-y-1 border-t border-border px-3 py-2">
                <Text role="alert" class="shrink text-sm text-destructive">
                  Something went wrong. Try again.
                </Text>
                <TextButton label="Try again" variant="ghost" onPress={() => failed().forEach((source) => source.retry?.())} />
              </View>
            </If>
          </>
        }
      />
    </Modal>
  );
}
