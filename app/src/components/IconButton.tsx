import { Button } from "nsh/base";
import { isBusy, type OpRef } from "../lib/ops";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { Spinner } from "./Spinner";

/** A round, icon-only toolbar button; `floating` ones sit on a card over content, `small` ones inside a chip or a row; `destructive` ones read in the destructive color. */
export function IconButton(props: {
  icon: IconName;
  label: string;
  onPress?: () => void;
  filled?: boolean;
  floating?: boolean;
  small?: boolean;
  disabled?: boolean;
  /** A toggle that is on, or a mode that is showing. */
  selected?: boolean;
  destructive?: boolean;
  /** Finds the button in tests. */
  testID?: string;
  /** The operation the button starts: while a pessimistic one is pending, the button is disabled and busy. */
  op?: OpRef;
}) {
  return (
    <Button
      accessibilityLabel={props.label}
      testID={props.testID}
      disabled={props.disabled || isBusy(props.op)}
      busy={isBusy(props.op)}
      selected={props.selected}
      onPress={props.onPress}
      class={`${props.floating ? "size-10" : props.small ? "size-6" : "size-9"} items-center justify-center rounded-full disabled:opacity-40 ${props.filled ? "bg-primary active:bg-primary/80" : `${props.floating ? "border border-border bg-card shadow-md shadow-shadow-color " : ""}hover:bg-accent active:bg-accent selected:bg-accent`}`}
    >
      <If
        when={isBusy(props.op)}
        else={
          <Icon
            name={props.icon}
            size={props.floating ? 17 : props.small ? 13 : 18}
            tone={
              props.filled ? "primary-foreground" : props.destructive ? "destructive" : props.selected ? "foreground" : "muted-foreground"
            }
          />
        }
      >
        <Spinner size={props.floating ? 17 : props.small ? 13 : 18} tone={props.filled ? "primary-foreground" : "muted-foreground"} />
      </If>
    </Button>
  );
}
