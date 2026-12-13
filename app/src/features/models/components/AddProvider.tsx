import { signal, Text } from "nsh";
import { Button } from "nsh/base";
import { CommandMenu } from "../../../components/CommandMenu";
import { Icon } from "../../../components/Icon";
import { Popover } from "../../../components/Popover";
import { type ConnectableProvider, SEARCH_THRESHOLD } from "../state";

/** The "Add provider" row: a button opening a searchable list of every provider that can still be connected (rakazo providers-section.tsx:157). */
export function AddProvider(props: {
  providers: ConnectableProvider[];
  disabled?: boolean;
  onPick: (provider: ConnectableProvider) => void;
}) {
  const open = signal(false);
  const query = signal("");
  const needle = () => query().trim().toLowerCase();
  const matching = () => props.providers.filter((provider) => needle() === "" || provider.name.toLowerCase().includes(needle()));
  const value = (provider: ConnectableProvider) => `${provider.id}:${provider.baseUrl ?? ""}`;
  return (
    <Popover
      open={open()}
      onOpenChange={({ open: next }) => {
        query.set("");
        open.set(next);
      }}
      placement="bottom"
      align="start"
      flush
      popupClass="w-[360px] max-w-full"
      trigger={
        <Button
          accessibilityLabel="Add provider"
          disabled={props.disabled}
          class="group w-full flex-row items-center gap-2 px-3 py-3 disabled:opacity-40"
        >
          <Icon name="plus" size={16} tone="muted-foreground" />
          <Text class="text-sm text-muted-foreground group-hover:text-foreground">Add provider</Text>
        </Button>
      }
    >
      <CommandMenu
        items={matching().map((provider) => ({ id: value(provider), label: provider.name }))}
        query={query()}
        onQueryChange={({ query: next }) => query.set(next)}
        filterable={false}
        searchable={props.providers.length > SEARCH_THRESHOLD || needle() !== ""}
        autoFocus
        placeholder="Search"
        accessibilityLabel="Add provider"
        onSelect={({ id }) => {
          const provider = props.providers.find((entry) => value(entry) === id);
          open.set(false);
          if (provider) props.onPick(provider);
        }}
        onCancel={() => open.set(false)}
        renderItem={(entry) => <Text class="min-w-0 truncate text-sm text-popover-foreground">{entry.label}</Text>}
        emptyLabel="No results"
      />
    </Popover>
  );
}
