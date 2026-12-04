import { View } from "nsh";
import { Toggle } from "nsh/base";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { TextButton } from "../../../components/TextButton";
import { LOGIN_FIELD_LIMIT, type LoginFieldInput } from "../vaultModel";

/** Whether a login value is hidden: a hidden one stays masked. An icon toggle, named for what it turns on, beside the field it belongs to (rakazo `HiddenToggle`). */
function HiddenToggle(props: { hidden: boolean; disabled?: boolean; onChange: (hidden: boolean) => void }) {
  return (
    <Toggle
      pressed={props.hidden}
      disabled={props.disabled}
      accessibilityLabel="Hidden"
      onChange={({ pressed }) => props.onChange(pressed)}
      class="size-8 shrink-0 items-center justify-center rounded-md hover:bg-accent aria-pressed:bg-accent disabled:opacity-40"
    >
      <Icon name={props.hidden ? "lock" : "lock-open"} size={16} tone="muted-foreground" />
    </Toggle>
  );
}

/**
 * A login's fields: fields can be renamed, added and removed (rakazo `LoginFieldsInput`, without the fixed-label form a chat card asks with).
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
            <HiddenToggle
              hidden={entry().field.hidden}
              disabled={props.disabled}
              onChange={(hidden) => update(entry().index, { hidden })}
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
