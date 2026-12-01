import type { JSX } from "nsh";
import { Switch as BaseSwitch } from "nsh/base";

/** An on/off switch that takes effect at once. `children` (its visible label) press it too; `class` places it. */
export function Switch(props: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  children?: JSX.Element;
  class?: string;
}) {
  return (
    <BaseSwitch
      checked={props.checked}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      onChange={({ checked }) => props.onChange(checked)}
      class={props.class}
      trackClass="h-6 w-10 rounded-full bg-input p-0.5 checked:bg-primary"
      thumbClass="size-5 rounded-full bg-background shadow-sm shadow-shadow-color checked:translate-x-4"
    >
      {props.children}
    </BaseSwitch>
  );
}
