import { Text, View } from "nsh";
import { Input } from "../../../components/Input";

/** A label with a number field beside it (one row of rakazo ui-web `ModelSettingsFields`). */
export function NumberFieldRow(props: {
  label: string;
  value: string;
  placeholder?: string;
  disabled?: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <View class="flex-row items-center justify-between gap-3">
      <Text class="min-w-0 shrink text-sm text-muted-foreground">{props.label}</Text>
      <Input
        class="w-28 text-center"
        accessibilityLabel={props.label}
        keyboardType="number-pad"
        value={props.value}
        placeholder={props.placeholder}
        readonly={props.disabled}
        onChange={({ value }) => props.onChange(value)}
      />
    </View>
  );
}
