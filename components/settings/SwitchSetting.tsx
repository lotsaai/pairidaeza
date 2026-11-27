import type { OpRef } from "../../ops";
import { SettingsRow } from "./SettingsRow";
import { Switch } from "../ui/Switch";

/** A setting that takes effect at once: its row's label names the switch. */
export function SwitchSetting(props: {
  label: string;
  detail?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  first?: boolean;
  disabled?: boolean;
  /** The operation the switch starts: its row shows the failure after a rollback and dims while a pessimistic one is pending. */
  op?: OpRef;
}) {
  return (
    <SettingsRow
      first={props.first}
      op={props.op}
      label={props.label}
      detail={props.detail}
      control={<Switch label={props.label} checked={props.checked} disabled={props.disabled} onChange={props.onChange} />}
    />
  );
}
