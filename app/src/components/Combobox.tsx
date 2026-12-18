import { Text, View } from "nsh";
import { Combobox as BaseCombobox } from "nsh/base";
import { menuBackdrop, popupClass } from "./AppMenu";

/**
 * A text field that suggests values while it is typed in and still takes any text (a web `<input list>` with a `<datalist>`).
 * Typing reports `onInput`; choosing a suggestion, or closing the list, reports `onCommit` with the text as it is then.
 * `class` places it.
 */
export function Combobox(props: {
  label: string;
  /** Each suggestion: the text it fills in (`value`) and what its row shows (`title`, which typing filters by). */
  items: { value: string; title: string }[];
  /** The text in the field. */
  value: string;
  onInput: (text: string) => void;
  onCommit: (text: string) => void;
  disabled?: boolean;
  class?: string;
}) {
  return (
    <BaseCombobox
      accessibilityLabel={props.label}
      items={props.items}
      value={props.items.some((item) => item.value === props.value) ? [props.value] : []}
      query={props.value}
      disabled={props.disabled}
      class={props.class}
      inputClass="min-h-10 rounded-(--radius) border border-input px-3 text-foreground disabled:opacity-40"
      offset={4}
      popupClass={`${popupClass} max-h-80`}
      backdropClass={menuBackdrop}
      listClass="p-1"
      itemClass="rounded-md px-2.5 py-1.5 text-sm text-popover-foreground focus:bg-accent selected:font-medium"
      empty={
        <View class="p-4">
          <Text class="text-center text-sm text-muted-foreground">No matches</Text>
        </View>
      }
      onQueryChange={({ query }) => props.onInput(query)}
      onChange={({ value }) => {
        const [chosen] = value;
        if (chosen !== undefined) props.onCommit(chosen);
      }}
      onOpenChange={({ open }) => {
        if (!open) props.onCommit(props.value);
      }}
    />
  );
}
