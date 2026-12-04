import { View } from "nsh";
import { Icon } from "./Icon";
import { Input } from "./Input";

/** A search box for a list (rakazo `ListSearchInput`, non-command form): a search icon, then the field. */
export function ListSearchInput(props: { query: string; onQueryChange: (query: string) => void; label: string; placeholder: string }) {
  return (
    <View class="min-h-9 flex-row items-center gap-2 rounded-lg border border-input/30 bg-input/30 ps-2">
      <Icon name="search" size={16} tone="muted-foreground" />
      <Input
        variant="bare"
        class="min-w-0 flex-1 pe-2 text-sm"
        accessibilityLabel={props.label}
        placeholder={props.placeholder}
        value={props.query}
        onChange={({ value }) => props.onQueryChange(value)}
      />
    </View>
  );
}
