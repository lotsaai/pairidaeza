import { Text } from "nsh";
import { Button } from "nsh/base";
import { isBusy, type OpRef } from "../lib/ops";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { Spinner } from "./Spinner";

const buttonVariants = {
  primary: { box: "bg-primary active:bg-primary/80", label: "text-primary-foreground", tone: "primary-foreground" },
  default: { box: "border border-border bg-background hover:bg-accent active:bg-accent", label: "text-foreground", tone: "foreground" },
  secondary: { box: "bg-secondary active:bg-secondary/70", label: "text-secondary-foreground", tone: "secondary-foreground" },
  destructive: { box: "bg-destructive active:bg-destructive/80", label: "text-destructive-foreground", tone: "destructive-foreground" },
  ghost: { box: "hover:bg-accent active:bg-accent", label: "text-foreground", tone: "foreground" },
  /** A destructive action that does not lead the screen: ghost, in the destructive color. */
  danger: { box: "hover:bg-accent active:bg-accent", label: "text-destructive", tone: "destructive" },
} as const;

/** A labeled button in one of the app's variants. */
export function TextButton(props: {
  label: string;
  /** An icon before the label (the spinner takes its place while busy). */
  icon?: IconName;
  variant?: keyof typeof buttonVariants;
  onPress?: () => void;
  disabled?: boolean;
  accessibilityLabel?: string;
  /** The operation the button starts: while a pessimistic one is pending, the button is disabled, busy and shows `busyLabel`. */
  op?: OpRef;
  /** The label while `op` is pending. */
  busyLabel?: string;
  /** The action is running for a reason other than `op` (a load): disabled, busy and shows `busyLabel`, like a pending `op`. */
  busy?: boolean;
}) {
  const variant = () => buttonVariants[props.variant ?? "default"];
  const busy = () => isBusy(props.op) || props.busy === true;
  return (
    <Button
      accessibilityLabel={props.accessibilityLabel}
      disabled={props.disabled || busy()}
      busy={busy()}
      onPress={props.onPress}
      class={`min-h-8 flex-row items-center justify-center gap-1.5 rounded-full px-4 py-1.5 disabled:opacity-40 ${variant().box}`}
    >
      <If when={busy()} else={<If when={props.icon}>{(icon) => <Icon name={icon()} size={14} tone={variant().tone} />}</If>}>
        <Spinner size={14} tone={variant().tone} />
      </If>
      <Text class={`text-sm font-medium ${variant().label}`}>{busy() && props.busyLabel ? props.busyLabel : props.label}</Text>
    </Button>
  );
}
