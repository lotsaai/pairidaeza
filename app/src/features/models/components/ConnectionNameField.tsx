import { signal, View } from "nsh";
import { Input } from "../../../components/Input";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import { ModelError } from "./ModelError";
import type { ModelConnection as Connection } from "pairidaeza/native";
import { MAX_MODEL_CONNECTION_LABEL, renameConnection } from "../state";

/** Renames a connection: a button that opens its name field, saved on its own (rakazo providers-section.tsx:84). */
export function ConnectionNameField(props: { credential: Connection; disabled?: boolean }) {
  const name = signal<string | null>(null);
  const saving = signal(false);
  const error = signal<string | null>(null);
  const trimmed = () => (name() ?? "").trim();
  const submit = () => {
    if (!trimmed() || trimmed() === props.credential.label) return name.set(null);
    saving.set(true);
    error.set(null);
    void renameConnection(props.credential.id, trimmed())
      .then(
        () => name.set(null),
        (cause) => error.set(failureText(cause)),
      )
      .finally(() => saving.set(false));
  };
  return (
    <If
      when={name() !== null}
      else={
        <View class="-ms-2.5">
          <TextButton label="Rename" variant="ghost" disabled={props.disabled} onPress={() => name.set(props.credential.label)} />
        </View>
      }
    >
      {/* Escape cancels the rename (rakazo :124-128); capturing it keeps the Settings dialog from closing on it. */}
      <View class="w-full" captureKeys={["escape"]} onKeyDown={(event) => event.key === "Escape" && name.set(null)}>
        <View class="flex-row gap-2">
          <Input
            class="min-w-0 flex-1"
            accessibilityLabel="Name"
            autoFocus
            maxLength={MAX_MODEL_CONNECTION_LABEL}
            value={name() ?? ""}
            onChange={({ value }) => name.set(value)}
            onSubmit={submit}
          />
          <TextButton
            variant="secondary"
            label="Save"
            busyLabel="Saving…"
            loading={saving()}
            disabled={props.disabled || !trimmed()}
            onPress={submit}
          />
        </View>
        <ModelError class="mt-2" message={error()} />
      </View>
    </If>
  );
}
