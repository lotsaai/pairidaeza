import { Text, View } from "nsh";
import { Select } from "nsh/base";
import { menuBackdrop, popupClass } from "./AppMenu";
import { Icon } from "./Icon";

/** A field that opens a picker: the chosen value, then an icon. */
export const fieldTriggerClass =
  "h-9 w-56 max-w-full flex-row items-center justify-between gap-2 rounded-lg border border-input px-3 hover:bg-accent disabled:opacity-40";

const triggers = {
  /** The chosen item's title in a form field. */
  field: fieldTriggerClass,
  /** A button saying `label`: choosing an item adds it. */
  button:
    "min-h-8 items-center justify-center rounded-full border border-border bg-background px-4 py-1.5 hover:bg-accent disabled:opacity-40",
} as const;
/** A value chosen from a list: a popup on desktops, a sheet on phones. `class` places the trigger (width, alignment). */
export function SelectField(props: {
  label: string;
  items: { value: string; title: string }[];
  value: string | null;
  onChange: (value: string) => void;
  variant?: keyof typeof triggers;
  searchable?: boolean;
  /** What screen readers call the search field: what it searches. */
  searchLabel?: string;
  disabled?: boolean;
  class?: string;
}) {
  const title = () => props.items.find((i) => i.value === props.value)?.title ?? "";
  return (
    <Select
      items={props.items}
      value={props.value}
      onChange={({ value }) => value !== null && props.onChange(value)}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      searchable={props.searchable}
      searchPlaceholder="Search"
      searchAccessibilityLabel={props.searchLabel}
      offset={4}
      popupClass={`${popupClass} max-h-80`}
      backdropClass={menuBackdrop}
      itemClass="rounded-md px-2.5 py-1.5 text-sm text-popover-foreground focus:bg-accent selected:font-medium"
      searchClass="mb-1 min-h-9 rounded-md border border-input px-2.5 text-sm text-foreground"
      empty={<Text class="p-4 text-center text-sm text-muted-foreground">No matches</Text>}
      trigger={
        <View class={`${triggers[props.variant ?? "field"]} ${props.class ?? ""}`}>
          <If
            when={props.variant === "button"}
            else={
              <>
                <Text class="line-clamp-1 min-w-0 shrink text-sm text-foreground">{title()}</Text>
                <Icon name="chevron-down" size={16} tone="muted-foreground" />
              </>
            }
          >
            <Text class="text-sm font-medium text-foreground">{props.label}</Text>
          </If>
        </View>
      }
    />
  );
}
