// A new space: a private place with its own bots, groups and sections.
// Skipped: a second step choosing which skills and servers the space may use; no backend for those here.
import { FailureNote } from "../../components/FailureNote";
import { Field } from "../../components/Field";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { TextButton } from "../../components/TextButton";
import { failureText } from "../../components/FailureNote";
import { batch, signal, Text, View } from "nsh";
import { Modal } from "../../components/Modal";
import { Input } from "../../components/Input";
import { newSpaceOpen } from "./dialogs";
import { createSpace, SPACE_NAME_MAX_LENGTH, setCurrentSpace } from "./state";

/** Whether the space is being created: the dialog stays and refuses to close until the server answers. */
const creating = signal(false);
const close = () => newSpaceOpen.set(false);

/** The form: mounted only while the dialog is open, so the name starts empty each time. Once the space is saved it becomes the
 * current space and the dialog closes. */
function NewSpaceForm() {
  const name = signal("");
  const error = signal<string | null>(null);
  const create = async () => {
    if (!name().trim() || creating()) return;
    creating.set(true);
    error.set(null);
    try {
      const space = await createSpace(name());
      batch(() => {
        setCurrentSpace(space.id);
        close();
      });
    } catch (failure) {
      error.set(failureText(failure));
    } finally {
      creating.set(false);
    }
  };
  return (
    <View class="gap-4">
      <View class="flex-row items-center gap-2">
        <Icon name="lock" size={18} tone="muted-foreground" />
        <Text role="header" class="flex-1 text-lg font-semibold text-popover-foreground">
          New space
        </Text>
        <IconButton icon="x" label="Close" disabled={creating()} onPress={close} />
      </View>
      <Field label="Name">
        <Input
          value={name()}
          onChange={({ value }) => name.set(value)}
          onSubmit={() => void create()}
          readonly={creating()}
          autoFocus
          maxLength={SPACE_NAME_MAX_LENGTH}
          placeholder="Customer support"
          accessibilityLabel="Name"
        />
      </Field>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void create()} />
      <View class="flex-row justify-end gap-2">
        <TextButton label="Cancel" disabled={creating()} onPress={close} />
        <View class={name().trim() ? "" : "opacity-40"}>
          <TextButton label="Create space" variant="primary" loading={creating()} busyLabel="Creating…" onPress={() => void create()} />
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
      closeOnEscape={!creating()}
      closeOnBackdropPress={!creating()}
      size="sm"
    >
      <If when={newSpaceOpen()}>
        <NewSpaceForm />
      </If>
    </Modal>
  );
}
