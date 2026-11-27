import { type JSX, signal, Text, View } from "nsh";
import { Collapsible } from "nsh/base";
import { Field } from "../ui/Field";
import { Icon } from "../ui/Icon";
import { Input } from "../ui/Input";
import { Segmented } from "../ui/Segmented";
import { Switch } from "../ui/Switch";
import { TextButton } from "../ui/TextButton";

/** One field of a provider's settings form (rakazo's `ProviderSettingsField`, packages/contracts/src/models/provider-settings.ts). */
export type SettingsField = {
  key: string;
  label: string;
  kind: "text" | "secret" | "url" | "select" | "toggle" | "list";
  required: boolean;
  options?: { value: string; label: string }[];
  default?: string;
  placeholder?: string;
  description?: string;
  advanced?: boolean;
  visibleWhen?: { key: string; equals?: string };
  minLength?: number;
  maxLength?: number;
  checks?: { pattern: string; message: string }[];
  requiredMessage?: string;
  scopesSecrets?: boolean;
};

/** What a form sends: the visible fields that hold a value, secrets apart from settings. */
export type SettingsDraft = { settings: Record<string, string>; credentials: Record<string, string> };

type Values = Record<string, string>;
type Problem = { rule: "required" | "choice" | "length" | "check"; message?: string };

// The logic below is rakazo's packages/core/src/models/provider-settings-form.ts.
const listItems = (value: string) =>
  value
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);

function fieldValue(field: SettingsField, values: Values): string {
  const raw = values[field.key] ?? "";
  if (field.kind === "select") return field.options?.some((option) => option.value === raw) ? raw : (field.default ?? "");
  if (field.kind === "toggle") return raw === "true" || raw === "false" ? raw : (field.default ?? "false");
  if (field.kind === "list") return listItems(raw).join(",");
  return raw.trim();
}

function shown(field: SettingsField, fields: readonly SettingsField[], values: Values): boolean {
  const when = field.visibleWhen;
  if (!when) return true;
  const controller = fields.find((candidate) => candidate.key === when.key);
  const value = controller ? fieldValue(controller, values) : (values[when.key] ?? "").trim();
  return when.equals === undefined ? value !== "" : value === when.equals;
}

export const visibleSettingsFields = (fields: readonly SettingsField[], values: Values) =>
  fields.filter((field) => shown(field, fields, values));

/** What a form starts with: each saved setting its field still applies to, and otherwise the field's default. Secrets start empty. */
export function initialSettingsValues(fields: readonly SettingsField[], saved: Values = {}): Values {
  const values: Values = {};
  for (const field of fields) {
    if (field.kind === "secret") continue;
    const applies = shown(field, fields, saved);
    if (applies || values[field.key] === undefined) values[field.key] = fieldValue(field, applies ? saved : {});
  }
  return values;
}

function fieldProblem(field: SettingsField, values: Values, keepsSecrets: boolean): Problem | null {
  const raw = values[field.key] ?? "";
  if (field.kind === "select" || field.kind === "toggle") {
    const allowed = field.kind === "toggle" ? ["true", "false"] : (field.options ?? []).map((option) => option.value);
    if (raw !== "" && !allowed.includes(raw)) return { rule: "choice" };
  }
  const value = fieldValue(field, values);
  if (!value) {
    if (!field.required || (field.kind === "secret" && keepsSecrets)) return null;
    return { rule: "required", message: field.requiredMessage };
  }
  if (
    (field.minLength !== undefined && value.length < field.minLength) ||
    (field.maxLength !== undefined && value.length > field.maxLength)
  )
    return { rule: "length" };
  const failed = field.checks?.find((check) => !new RegExp(check.pattern).test(value));
  return failed ? { rule: "check", message: failed.message } : null;
}

function scopeValue(field: SettingsField, fields: readonly SettingsField[], values: Values): string {
  if (!shown(field, fields, values)) return "";
  const value = fieldValue(field, values);
  // Clients drop trailing slashes, so they name the same server.
  if (field.kind === "url") return value.replace(/\/+$/, "");
  if (field.kind === "list") return [...new Set(listItems(value))].sort().join(",");
  return value;
}

/** Whether the saved secrets still apply: nothing they can reach differs from the saved settings. */
function keepsSavedSecrets(fields: readonly SettingsField[], values: Values, saved: Values | undefined): boolean {
  if (!saved) return false;
  return fields
    .filter((field) => field.scopesSecrets)
    .every((field) => scopeValue(field, fields, values) === scopeValue(field, fields, saved));
}

function formReady(fields: readonly SettingsField[], values: Values, saved: Values | undefined): boolean {
  const keeps = keepsSavedSecrets(fields, values, saved);
  return visibleSettingsFields(fields, values).every((field) => {
    const problem = fieldProblem(field, values, keeps);
    return !problem || (problem.rule === "required" && field.requiredMessage !== undefined);
  });
}

function submission(fields: readonly SettingsField[], values: Values): SettingsDraft {
  const settings: Values = {};
  const credentials: Values = {};
  for (const field of visibleSettingsFields(fields, values)) {
    const value = fieldValue(field, values);
    if (value) (field.kind === "secret" ? credentials : settings)[field.key] = value;
  }
  return { settings, credentials };
}

/**
 * A provider's settings form, drawn from the fields the server describes (rakazo's ProviderSettingsForm). `saved` holds the connected
 * provider's settings when editing it. Secrets are never sent back, so a secret left empty while editing keeps the stored one.
 * Mount it fresh for each provider: its drafts start from `props.fields` and `props.saved`.
 */
export function ProviderSettingsForm(props: {
  fields: SettingsField[];
  saved?: Values;
  busy: boolean;
  /** Shown first in the advanced section, ahead of the provider's own advanced fields. */
  advancedSettings?: JSX.Element;
  /** Beside the submit button (a Cancel). */
  trailing?: JSX.Element;
  onSubmit: (draft: SettingsDraft) => void;
}) {
  const editing = props.saved !== undefined;
  const values = signal<Values>(initialSettingsValues(props.fields, props.saved));
  // Required fields with their own message say so on submit instead of holding the button.
  const missing = signal<string[]>([]);
  const advancedOpen = signal(false);
  const visible = () => visibleSettingsFields(props.fields, values());
  const keepsSecrets = () => keepsSavedSecrets(props.fields, values(), props.saved);
  const ready = () => formReady(props.fields, values(), props.saved);
  const problemOf = (field: SettingsField) => fieldProblem(field, values(), keepsSecrets());
  const errorOf = (field: SettingsField) => {
    const problem = problemOf(field);
    return problem?.rule === "check" || (problem?.rule === "required" && missing().includes(field.key)) ? problem.message : undefined;
  };

  const change = (field: SettingsField, value: string) => {
    values.update((now) => ({ ...now, [field.key]: value }));
    missing.update((now) => now.filter((key) => key !== field.key));
  };

  const submit = () => {
    if (!ready()) return;
    const unfilled = visible()
      .filter((field) => problemOf(field)?.rule === "required")
      .map((field) => field.key);
    missing.set(unfilled);
    if (unfilled.length === 0) props.onSubmit(submission(props.fields, values()));
  };

  const control = (field: () => SettingsField) => (
    <If
      when={field().kind === "toggle"}
      else={
        <If
          when={field().kind === "select"}
          else={
            <View class="mt-4">
              <Field label={field().label}>
                <Input
                  accessibilityLabel={field().label}
                  masked={field().kind === "secret"}
                  autoComplete={field().kind === "secret" ? "new-password" : "off"}
                  readonly={props.busy}
                  value={values()[field().key] ?? ""}
                  maxLength={field().maxLength}
                  // An optional secret may never have been saved, so only a required one says it is.
                  placeholder={field().kind === "secret" && field().required && keepsSecrets() ? "Saved" : field().placeholder}
                  onChange={(e) => change(field(), e.value)}
                />
                <If when={field().description}>{(text) => <Text class="mt-2 text-[13px] text-muted-foreground">{text()}</Text>}</If>
                <If when={errorOf(field())}>
                  {(message) => (
                    <Text role="alert" class="text-sm text-destructive">
                      {message()}
                    </Text>
                  )}
                </If>
              </Field>
            </View>
          }
        >
          <View class="mt-4">
            <Field label={field().label}>
              <Segmented
                class="w-full"
                disabled={props.busy}
                value={values()[field().key] ?? ""}
                options={field().options ?? []}
                onChange={(next) => change(field(), next)}
              />
            </Field>
          </View>
        </If>
      }
    >
      <View class="mt-4 flex-row items-center">
        <Switch
          label={field().label}
          checked={values()[field().key] === "true"}
          disabled={props.busy}
          onChange={(checked) => change(field(), String(checked))}
          class="flex-row items-center gap-2"
        >
          <Text class="text-[13px] text-foreground">{field().label}</Text>
        </Switch>
      </View>
    </If>
  );

  const advanced = () => visible().filter((field) => field.advanced);
  return (
    <>
      <Each of={visible().filter((field) => !field.advanced)} key={(field) => field.key}>
        {(field) => control(field)}
      </Each>
      <If when={props.advancedSettings || props.fields.some((field) => field.advanced)}>
        <View class="mt-4">
          <Collapsible
            open={advancedOpen()}
            content={
              <>
                {props.advancedSettings}
                <Each of={advanced()} key={(field) => field.key}>
                  {(field) => control(field)}
                </Each>
              </>
            }
          >
            <View
              role="button"
              accessibilityLabel="Advanced"
              accessibilityState={{ expanded: advancedOpen() }}
              onPress={() => advancedOpen.update((open) => !open)}
              class="min-h-8 flex-row items-center gap-1 self-start rounded-full px-3 hover:bg-accent active:bg-accent"
            >
              <Text class="text-sm font-medium text-foreground">Advanced</Text>
              <Icon name="chevron-down" size={16} tone="foreground" />
            </View>
          </Collapsible>
        </View>
      </If>
      <View class="mt-5 flex-row items-center gap-2">
        <TextButton
          label={editing ? "Save" : "Connect"}
          busyLabel={editing ? "Saving…" : "Connecting…"}
          variant="secondary"
          busy={props.busy}
          disabled={!ready()}
          onPress={submit}
        />
        {props.trailing}
      </View>
    </>
  );
}
