import { type Tokens, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Icon } from "./Icon";
import type { IconName } from "./icons";

const looks = {
  /** A row in a list. */
  plain: "min-h-11 rounded-(--radius) px-3 py-2",
  /** A row standing alone on its own bordered card. */
  card: "rounded-(--radius) border border-border p-3",
} as const;

/** A row that opens something: icon, label (and a muted line under it), an optional value, and a chevron. */
export function NavRow(props: {
  icon: IconName;
  label: string;
  detail?: string;
  value?: string;
  onPress: () => void;
  variant?: keyof typeof looks;
  iconTone?: keyof Tokens;
}) {
  return (
    <Button
      onPress={props.onPress}
      class={`flex-row items-center gap-3 hover:bg-accent active:bg-accent ${looks[props.variant ?? "plain"]}`}
    >
      <Icon name={props.icon} size={18} tone={props.iconTone ?? "muted-foreground"} />
      <View class="min-w-0 flex-1 gap-0.5">
        <Text class={`truncate text-foreground ${props.detail ? "font-medium" : ""}`}>{props.label}</Text>
        <If when={props.detail}>{(d) => <Text class="truncate text-sm text-muted-foreground">{d()}</Text>}</If>
      </View>
      <If when={props.value}>{(v) => <Text class="text-sm text-muted-foreground">{v()}</Text>}</If>
      <Icon name="chevron-right" size={16} tone="muted-foreground" />
    </Button>
  );
}
