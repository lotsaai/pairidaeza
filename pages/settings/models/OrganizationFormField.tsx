import { Text, View } from "nsh";
import { Input } from "../../../components/ui/Input";

/** A labeled field of the organization model form (rakazo organization-model-settings.tsx `Field` + `FieldLabel` + `Input`). */
export function OrganizationFormField(props: { label: string; value: string; onChange: (value: string) => void; masked?: boolean }) {
  return (
    <View class="gap-1.5">
      <Text class="text-sm font-medium text-foreground">{props.label}</Text>
      <Input
        accessibilityLabel={props.label}
        masked={props.masked}
        value={props.value}
        onChange={({ value }) => props.onChange(value)}
        autoComplete="off"
        autoCorrect={false}
      />
    </View>
  );
}
