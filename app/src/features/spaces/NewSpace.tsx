// A new space: a private place with its own bots, groups and sections.
// Skipped: a second step choosing which skills and servers the space may use; no backend for those here.
import { FailureNote } from "../../components/FailureNote";
import { Field } from "../../components/Field";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { TextButton } from "../../components/TextButton";
import { isBusy } from "../../lib/ops";
import { signal, Text, View } from "nsh";
import { Modal } from "../../components/Modal";
import { Input } from "../../components/Input";
import { newSpaceOpen } from "./dialogs";
import { createSpace, SPACE_NAME_MAX_LENGTH } from "./state";

const op = { kind: "space.create" } as const;
const pending = () => isBusy(op);
const close = () => newSpaceOpen.set(false);

/** The form: mounted only while the dialog is open, so the name starts empty each time. The `space.create` follow-up in nav.ts closes it. */
function NewSpaceForm() {
  const name = signal("");
  const create = () => {
    if (!name().trim()) return;
    void createSpace(name());
  };
  return (
    <View class="gap-4">
      <View class="flex-row items-center gap-2">
        <Icon name="lock" size={18} tone="muted-foreground" />
        <Text role="header" class="flex-1 text-lg font-semibold text-popover-foreground">
          New space
        </Text>
        <IconButton icon="x" label="Close" disabled={pending()} onPress={close} />
      </View>
      <Field label="Name">
        <Input
          value={name()}
          onChange={({ value }) => name.set(value)}
          onSubmit={create}
          readonly={pending()}
          autoFocus
          maxLength={SPACE_NAME_MAX_LENGTH}
          placeholder="Customer support"
          accessibilityLabel="Name"
        />
      </Field>
      <FailureNote {...op} />
      <View class="flex-row justify-end gap-2">
        <TextButton label="Cancel" disabled={pending()} onPress={close} />
        <View class={name().trim() ? "" : "opacity-40"}>
          <TextButton label="Create space" variant="primary" op={op} busyLabel="Creating…" onPress={create} />
        </View>
      </View>
    </View>
  );
}

export function NewSpaceDialog() {
  return (
    <Modal
      open={newSpaceOpen()}
      onOpenChange={({ open }) => !open && close()}
      closeOnEscape={!pending()}
      closeOnBackdropPress={!pending()}
      size="sm"
    >
      <If when={newSpaceOpen()}>
        <NewSpaceForm />
      </If>
    </Modal>
  );
}
