import { batch, computed, keymap, signal, Text, View } from "nsh";
import type { CommandItem } from "nsh/base";
import { CommandMenu } from "../../components/CommandMenu";
import { Modal } from "../../components/Modal";
import { TextButton } from "../../components/TextButton";

export interface SearchEntry {
  item: CommandItem;
  detail?: string;
  found?: boolean;
  choose(): void;
}

export interface SearchSource {
  order: number;
  entries(): SearchEntry[];
  status?(): "idle" | "loading" | "failed";
  retry?(): void;
}

const open = signal(false);
const query = signal("");

function setOpen(next: boolean) {
  batch(() => {
    open.set(next);
    if (!next) query.set("");
  });
}

export const paletteQuery = (): string => query();

export function SearchPalette(props: { sources: readonly SearchSource[] }) {
  keymap.bind("mod+k", () => setOpen(!open()), { when: "always" });
  const sources = [...props.sources].sort((a, b) => a.order - b.order);
  const loading = computed(() => sources.some((source) => source.status?.() === "loading"));
  const failed = computed(() => sources.filter((source) => source.status?.() === "failed"));
  const entries = computed(() => sources.flatMap((source) => source.entries()));
  return (
    <Modal open={open()} onOpenChange={({ open: next }) => setOpen(next)} size="lg" flush>
      <CommandMenu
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
