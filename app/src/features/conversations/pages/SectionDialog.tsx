// Naming a section: a new one (moving the chat it came from into it) or a rename. The `section.create` and `section.rename`
// follow-ups in nav.ts close the dialog.
import { Text, View } from "nsh";
import { Modal } from "../../../components/Modal";
import { Input } from "../../../components/Input";
import { FailureNote } from "../../../components/FailureNote";
import { IconButton } from "../../../components/IconButton";
import { TextButton } from "../../../components/TextButton";
import { isBusy } from "../../../lib/ops";
import { sectionDialog, sectionName } from "../navigation";
import { createSection, renameSection } from "../state";

const op = { kind: ["section.create", "section.rename"] } as const;
const pending = () => isBusy(op);
const close = () => sectionDialog.set(null);

/** The form: mounted only while the dialog is open. */
function SectionForm() {
  const save = () => {
    const edit = sectionDialog();
    if (!edit || !sectionName().trim()) return;
    if (edit.id) void renameSection(edit.id, sectionName());
    else void createSection(sectionName(), { chatId: edit.chatId });
  };
  return (
    <View class="gap-4">
      <View class="flex-row items-center justify-between">
        <Text role="header" class="text-lg font-semibold text-popover-foreground">
          {sectionDialog()?.id ? "Rename section" : "New section"}
        </Text>
        <IconButton icon="x" label="Close" disabled={pending()} onPress={close} />
      </View>
      <Input
        value={sectionName()}
        onChange={({ value }) => sectionName.set(value)}
        onSubmit={save}
        readonly={pending()}
        autoFocus
        placeholder="Section name"
        accessibilityLabel="Section name"
      />
      <FailureNote {...op} />
      <View class="flex-row justify-end gap-2">
        <TextButton label="Cancel" disabled={pending()} onPress={close} />
        <TextButton label={sectionDialog()?.id ? "Rename" : "Create"} variant="primary" op={op} busyLabel="Saving…" onPress={save} />
      </View>
    </View>
  );
}

export function SectionDialog() {
  return (
    <Modal
      open={sectionDialog() !== null}
      onOpenChange={({ open }) => !open && close()}
      closeOnEscape={!pending()}
      closeOnBackdropPress={!pending()}
      size="sm"
    >
      <If when={sectionDialog() !== null}>
        <SectionForm />
      </If>
    </Modal>
  );
}
