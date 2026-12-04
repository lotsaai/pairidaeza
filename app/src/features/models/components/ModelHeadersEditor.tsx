import { Text, View } from "nsh";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { TextButton } from "../../../components/TextButton";

export type HeaderRow = { name: string; value: string };

/** The custom headers an OpenAI-compatible request carries (rakazo ModelHeadersEditor.tsx). */
export function ModelHeadersEditor(props: {
  rows: HeaderRow[] | null;
  savedNames?: string[];
  onChange: (rows: HeaderRow[]) => void;
  disabled?: boolean;
}) {
  const visible = (): HeaderRow[] => props.rows ?? (props.savedNames ?? []).map((name) => ({ name, value: "" }));
  const edit = (index: number, patch: Partial<HeaderRow>) =>
    props.onChange(visible().map((entry, i) => (i === index ? { ...entry, ...patch } : entry)));
  return (
    <View class="mt-4 gap-2">
      <Text role="header" class="text-sm text-foreground">
        Headers
      </Text>
      <Each of={visible()} key="index">
        {(row, index) => (
          <View class="flex-row items-center gap-2">
            <Input
              class="min-w-0 flex-1"
              accessibilityLabel="Header name"
              value={row().name}
              readonly={props.disabled}
              autoComplete="off"
              maxLength={256}
              onChange={({ value }) => edit(index(), { name: value })}
            />
            <Input
              class="min-w-0 flex-1"
              accessibilityLabel="Header value"
              masked
              placeholder={(props.savedNames ?? []).includes(row().name) ? "••••••••" : undefined}
              value={row().value}
              readonly={props.disabled}
              autoComplete="new-password"
              maxLength={1024}
              onChange={({ value }) => edit(index(), { value })}
            />
            <IconButton
              small
              icon="x"
              label="Remove header"
              disabled={props.disabled}
              onPress={() => props.onChange(visible().filter((_, i) => i !== index()))}
            />
          </View>
        )}
      </Each>
      <View class="flex-row">
        <TextButton
          label="Add header"
          disabled={props.disabled || visible().length >= 8}
          onPress={() => props.onChange([...visible(), { name: "", value: "" }])}
        />
      </View>
    </View>
  );
}
