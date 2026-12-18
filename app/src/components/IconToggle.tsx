import { Toggle } from "nsh/base";
import { Icon } from "./Icon";
import type { IconName } from "./icons";

/** An icon-only button that stays pressed while on. `class` places it. */
export function IconToggle(props: {
  icon: IconName;
  label: string;
  pressed: boolean;
  onChange: (pressed: boolean) => void;
  disabled?: boolean;
  class?: string;
}) {
  return (
    <Toggle
      pressed={props.pressed}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      onChange={({ pressed }) => props.onChange(pressed)}
      class={`size-8 items-center justify-center rounded-md hover:bg-accent aria-pressed:bg-accent disabled:opacity-40 ${props.class ?? ""}`}
    >
      <Icon name={props.icon} size={16} tone="muted-foreground" />
    </Toggle>
  );
}
