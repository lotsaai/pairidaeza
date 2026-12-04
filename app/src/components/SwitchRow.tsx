import { Text } from "nsh";
import { isBusy, type OpRef } from "../lib/ops";
import { Switch } from "./Switch";

/** A setting that turns on or off at once, its label before the switch. */
export function SwitchRow(props: { label: string; checked: boolean; onChange: (checked: boolean) => void; op?: OpRef }) {
  return (
    <Switch
      label={props.label}
      checked={props.checked}
      disabled={isBusy(props.op)}
      onChange={props.onChange}
      class="flex-row-reverse items-center justify-between gap-3"
    >
      <Text class="flex-1 text-foreground">{props.label}</Text>
    </Switch>
  );
}
