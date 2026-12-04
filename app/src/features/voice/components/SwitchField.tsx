import { Text } from "nsh";
import { Switch } from "../../../components/Switch";

/** A setting that is on or off: the switch, its label beside it. The label is part of the control, so pressing it toggles the switch. `class` places it. */
export function SwitchField(props: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  class?: string;
}) {
  return (
    <Switch
      label={props.label}
      checked={props.checked}
      disabled={props.disabled}
      onChange={props.onChange}
      class={`flex-row items-start gap-3 ${props.class ?? ""}`}
    >
      <Text class="min-w-0 flex-1 text-sm leading-snug font-normal text-foreground/75">{props.label}</Text>
    </Switch>
  );
}
