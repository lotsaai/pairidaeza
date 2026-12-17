import { cleanup, effect, keymap, signal, View } from "nsh";
import { Input } from "../../../components/Input";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { errorText } from "../../../lib/requests";
import type { ModelConnection as Connection } from "pairidaeza/native";
import { MAX_MODEL_CONNECTION_LABEL, renameConnection } from "../state";

export function ConnectionNameField(props: { credential: Connection; disabled?: boolean }) {
  const name = signal<string | null>(null);
  const saving = signal(false);
  const trimmed = () => (name() ?? "").trim();
  const submit = () => {
    if (!trimmed() || trimmed() === props.credential.label) return name.set(null);
    saving.set(true);
    void renameConnection(props.credential.id, trimmed())
      .then(
        () => name.set(null),
        (cause) => toast(errorText(cause, "Could not rename connection")),
      )
      .finally(() => saving.set(false));
  };
  effect(() => {
    if (name() !== null) cleanup(keymap.bind("escape", () => name.set(null), { when: "always" }));
  });
  return (
    <If
      when={name() !== null}
      else={<TextButton label="Rename" variant="secondary" disabled={props.disabled} onPress={() => name.set(props.credential.label)} />}
    >
      <View class="w-80 max-w-full">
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
      </View>
    </If>
  );
}
