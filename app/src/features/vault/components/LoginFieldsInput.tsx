import { View } from "nsh";
import { IconToggle } from "../../../components/IconToggle";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { TextButton } from "../../../components/TextButton";
import { LOGIN_FIELD_LIMIT, type LoginFieldInput } from "../vaultModel";

/**
 * A login's fields: fields can be renamed, added and removed.
 */
export function LoginFieldsInput(props: { fields: LoginFieldInput[]; disabled?: boolean; onChange: (fields: LoginFieldInput[]) => void }) {
  const update = (index: number, change: Partial<LoginFieldInput>) =>
    props.onChange(props.fields.map((field, at) => (at === index ? { ...field, ...change } : field)));
  return (
    <View class="gap-2" testID="login-fields">
      <Each of={props.fields.map((field, index) => ({ field, index }))} key={(entry) => entry.index}>
        {(entry) => (
          <View class="flex-row items-center gap-1.5" testID="login-field">
            <Input
              accessibilityLabel="Label"
              placeholder="Label"
              autoCorrect={false}
              autoCapitalize="none"
              readonly={props.disabled}
              value={entry().field.label}
              onChange={({ value }) => update(entry().index, { label: value })}
              class="w-32 shrink-0"
            />
            <Input
              class="min-w-0 flex-1"
              accessibilityLabel={entry().field.label.trim() || "Value"}
              masked={entry().field.hidden}
              autoComplete="new-password"
              autoCorrect={false}
              autoCapitalize="none"
              readonly={props.disabled}
              value={entry().field.value}
              onChange={({ value }) => update(entry().index, { value })}
            />
            <IconToggle
              icon={entry().field.hidden ? "lock" : "lock-open"}
              label="Hidden"
              pressed={entry().field.hidden}
              disabled={props.disabled}
              onChange={(hidden) => update(entry().index, { hidden })}
              class="shrink-0"
            />
            <If when={props.fields.length > 1}>
              <IconButton
                icon="x"
                label="Remove"
                disabled={props.disabled}
                onPress={() => props.onChange(props.fields.filter((_, at) => at !== entry().index))}
              />
            </If>
          </View>
        )}
      </Each>
      <If when={props.fields.length < LOGIN_FIELD_LIMIT}>
        <View class="-ms-1 self-start">
          <TextButton
            icon="plus"
            label="Add field"
            variant="ghost"
            disabled={props.disabled}
            onPress={() => props.onChange([...props.fields, { label: "", value: "", hidden: true }])}
          />
        </View>
      </If>
    </View>
  );
}
