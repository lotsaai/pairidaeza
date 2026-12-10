// Naming a section: a new one (moving the chat it came from into it) or a rename.
import { type Signal, signal, Text, View } from "nsh";
import { Modal } from "../../../components/Modal";
import { Input } from "../../../components/Input";
import { FailureNote } from "../../../components/FailureNote";
import { IconButton } from "../../../components/IconButton";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import { sectionDialog, sectionName } from "../navigation";
import { createSection, renameSection } from "../state";

const close = () => sectionDialog.set(null);

/** The form: mounted only while the dialog is open. */
function SectionForm(props: { pending: Signal<boolean> }) {
  const error = signal<string | null>(null);
  const save = async () => {
    const edit = sectionDialog();
    if (!edit || !sectionName().trim() || props.pending()) return;
    props.pending.set(true);
    error.set(null);
    try {
      if (edit.id) await renameSection(edit.id, sectionName());
      else await createSection(sectionName(), { chatId: edit.chatId });
      close();
    } catch (cause) {
      error.set(failureText(cause));
    } finally {
      props.pending.set(false);
    }
  };
  return (
    <View class="gap-4">
      <View class="flex-row items-center justify-between">
        <Text role="header" class="text-lg font-semibold text-popover-foreground">
          {sectionDialog()?.id ? "Rename section" : "New section"}
        </Text>
        <IconButton icon="x" label="Close" disabled={props.pending()} onPress={close} />
      </View>
      <Input
        value={sectionName()}
        onChange={({ value }) => sectionName.set(value)}
        onSubmit={() => void save()}
        readonly={props.pending()}
        autoFocus
        placeholder="Section name"
        accessibilityLabel="Section name"
      />
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void save()} />
      <View class="flex-row justify-end gap-2">
        <TextButton label="Cancel" disabled={props.pending()} onPress={close} />
        <TextButton
          label={sectionDialog()?.id ? "Rename" : "Create"}
          variant="primary"
          loading={props.pending()}
          busyLabel="Saving…"
          onPress={() => void save()}
        />
      </View>
    </View>
  );
}

export function SectionDialog() {
  const pending = signal(false);
  return (
    <Modal
      open={sectionDialog() !== null}
      onOpenChange={({ open }) => !open && close()}
      closeOnEscape={!pending()}
      closeOnBackdropPress={!pending()}
      size="sm"
    >
      <If when={sectionDialog() !== null}>
        <SectionForm pending={pending} />
      </If>
    </Modal>
  );
}
