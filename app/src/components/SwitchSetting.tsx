import { SettingsRow } from "./SettingsRow";
import { Switch } from "./Switch";

/** A setting that takes effect at once: its row's label names the switch. */
export function SwitchSetting(props: {
  label: string;
  detail?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  first?: boolean;
  disabled?: boolean;
  /** The switch's save is one the screen waits for: the row dims and the switch is disabled. */
  loading?: boolean;
  /** Why the last save failed: the row shows it after the switch went back. */
  error?: string | null;
  onDismiss?: () => void;
  onRetry?: () => void;
}) {
  return (
    <SettingsRow
      first={props.first}
      loading={props.loading}
      error={props.error}
      onDismiss={props.onDismiss}
      onRetry={props.onRetry}
      label={props.label}
      detail={props.detail}
      control={<Switch label={props.label} checked={props.checked} disabled={props.disabled || props.loading} onChange={props.onChange} />}
    />
  );
}
