import { Text } from "nsh";
import { MenuItem } from "nsh/base";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { Spinner } from "./Spinner";

/** The look of a menu row. */
export const menuRowClass = "flex-row items-center gap-2 rounded-md px-2.5 py-1.5 hover:bg-accent focus:bg-accent active:bg-accent";

/** One menu row: an optional icon, its label and an optional muted detail; `destructive` rows read in the destructive color. */
export function MenuRow(props: {
  icon?: IconName;
  label: string;
  detail?: string;
  onSelect: () => void;
  destructive?: boolean;
  class?: string;
  disabled?: boolean;
  /** The action the row starts is running: the row is disabled and spins. */
  loading?: boolean;
}) {
  return (
    <MenuItem
      onSelect={props.onSelect}
      disabled={props.disabled || props.loading}
      class={`${menuRowClass} disabled:opacity-40 ${props.class ?? ""}`}
    >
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
