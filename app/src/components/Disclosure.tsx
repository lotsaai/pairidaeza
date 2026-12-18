import { type JSX, Text, View } from "nsh";
import { Collapsible } from "nsh/base";
import { Icon } from "./Icon";

const looks = {
  /** A summary in running content: what opens is under it. */
  inline: {
    row: "min-h-6 flex-row items-center gap-1 self-start py-0.5 pe-1.5",
    label: "text-sm font-medium text-muted-foreground",
    detail: "text-sm font-medium text-muted-foreground",
    chevron: "leading",
  },
  /** A sidebar section's header: the label fills the row and the count ends it. */
  section: {
    row: "flex-row items-center gap-1.5 rounded-(--radius) px-3 py-1.5 hover:bg-sidebar-accent/60",
    label: "flex-1 text-xs font-medium text-muted-foreground",
    detail: "text-xs text-muted-foreground tabular-nums",
    chevron: "leading",
  },
  summary: {
    row: "flex-row items-center gap-1.5 self-start rounded-md",
    label: "text-sm text-foreground",
    detail: "text-sm text-muted-foreground",
    chevron: "turning",
  },
  /** A pill button over optional settings, its chevron after the label. */
  pill: {
    row: "min-h-8 flex-row items-center gap-1 self-start rounded-full px-3 hover:bg-accent active:bg-accent",
    label: "text-sm font-medium text-foreground",
    detail: "text-sm text-muted-foreground",
    chevron: "trailing",
  },
} as const;

/** A label that shows or hides `children` under it; its chevron and its expanded state say which. `labelClass` restyles the label's text. */
export function Disclosure(props: {
  label: string;
  /** Muted text after the label (a count). */
  detail?: string;
  open: boolean;
  onToggle: () => void;
  variant?: keyof typeof looks;
  labelClass?: string;
  children: JSX.Element;
}) {
  const look = () => looks[props.variant ?? "inline"];
  return (
    <Collapsible open={props.open} content={props.children}>
      <View
        role="button"
        accessibilityLabel={props.detail ? `${props.label} ${props.detail}` : props.label}
        accessibilityState={{ expanded: props.open }}
        onPress={props.onToggle}
        class={look().row}
      >
        <If when={look().chevron === "leading"}>
          <Icon name={props.open ? "chevron-down" : "chevron-right"} size={14} tone="muted-foreground" />
        </If>
        <Text class={props.labelClass ?? look().label}>{props.label}</Text>
        <If when={props.detail}>{(detail) => <Text class={look().detail}>{detail()}</Text>}</If>
        <If when={look().chevron === "turning"}>
          <View class={`transition-transform duration-200 ${props.open ? "rotate-180" : ""}`}>
            <Icon name="chevron-down" size={16} tone="muted-foreground" />
          </View>
        </If>
        <If when={look().chevron === "trailing"}>
          <Icon name="chevron-down" size={16} tone="foreground" />
        </If>
      </View>
    </Collapsible>
  );
}
