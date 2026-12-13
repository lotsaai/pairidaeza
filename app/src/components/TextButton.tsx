import { Text } from "nsh";
import { Button } from "nsh/base";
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
  /** Neutral until hovered or pressed, so a page of rows isn't lined with red (rakazo button.tsx:21). */
  "destructive-secondary": {
    box: "bg-secondary hover:bg-destructive/10 active:bg-destructive/20",
    label: "text-secondary-foreground group-hover:text-destructive",
    tone: "secondary-foreground",
  },
} as const;

/** A labeled button in one of the app's variants. */
export function TextButton(props: {
  label: string;
  /** An icon before the label (the spinner takes its place while loading). */
  icon?: IconName;
  variant?: keyof typeof buttonVariants;
  onPress?: () => void;
  disabled?: boolean;
  accessibilityLabel?: string;
  /** The action the button starts is running: the button is disabled, busy and shows `busyLabel`. */
  loading?: boolean;
  /** The label while `loading`. */
  busyLabel?: string;
  testID?: string;
}) {
  const variant = () => buttonVariants[props.variant ?? "default"];
  return (
    <Button
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      disabled={props.disabled || props.loading}
      busy={props.loading}
      onPress={props.onPress}
      class={`group min-h-8 flex-row items-center justify-center gap-1.5 rounded-full px-4 py-1.5 disabled:opacity-40 ${variant().box}`}
    >
      <If when={props.loading} else={<If when={props.icon}>{(icon) => <Icon name={icon()} size={14} tone={variant().tone} />}</If>}>
        <Spinner size={14} tone={variant().tone} />
      </If>
      <Text class={`text-sm font-medium ${variant().label}`}>{props.loading && props.busyLabel ? props.busyLabel : props.label}</Text>
    </Button>
  );
}
