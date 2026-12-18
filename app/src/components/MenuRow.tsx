import { type JSX, Text } from "nsh";
import { MenuItem } from "nsh/base";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { Spinner } from "./Spinner";

/** The look of a menu row. */
export const menuRowClass = "flex-row items-center gap-2 rounded-md px-2.5 py-1.5 hover:bg-accent focus:bg-accent active:bg-accent";

/**
 * One menu row: an optional icon (or `leading`, an avatar or a tile), its label and an optional muted detail;
 * `destructive` rows read in the destructive color. A row given `checked` is checkable: a check shows while it is true,
 * and `radio` makes it one choice of several.
 */
export function MenuRow(props: {
  icon?: IconName;
  leading?: JSX.Element;
  label: string;
  detail?: string;
  onSelect: () => void;
  destructive?: boolean;
  class?: string;
  disabled?: boolean;
  loading?: boolean;
  checked?: boolean;
  radio?: boolean;
  /** Choosing it closes the menu (default true). */
  closeOnSelect?: boolean;
  testID?: string;
}) {
  // A row is checkable or not for its whole life.
  const checkable = props.checked !== undefined;
  return (
    <MenuItem
      onSelect={props.onSelect}
      disabled={props.disabled || props.loading}
      checked={props.checked}
      role={props.radio ? "menuitemradio" : undefined}
      closeOnSelect={props.closeOnSelect}
      testID={props.testID}
      indicator={checkable ? <Icon name="check" size={16} tone="popover-foreground" /> : undefined}
      indicatorClass={checkable ? "size-4 opacity-0 checked:opacity-100" : undefined}
      class={`${menuRowClass} disabled:opacity-40 ${props.class ?? ""}`}
    >
      {props.leading}
      <If
        when={props.loading}
        else={
          <If when={props.icon}>
            {(icon) => <Icon name={icon()} size={16} tone={props.destructive ? "destructive" : "muted-foreground"} />}
          </If>
        }
      >
        <Spinner />
      </If>
      <Text class={`flex-1 text-sm ${props.destructive ? "text-destructive" : "text-popover-foreground"}`}>{props.label}</Text>
      <If when={props.detail}>{(detail) => <Text class="text-xs text-muted-foreground tabular-nums">{detail()}</Text>}</If>
    </MenuItem>
  );
}
