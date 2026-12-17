import { SettingsRow } from "./SettingsRow";
import { Switch } from "./Switch";

export function SwitchSetting(props: {
  label: string;
  detail?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  first?: boolean;
  disabled?: boolean;
  loading?: boolean;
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
