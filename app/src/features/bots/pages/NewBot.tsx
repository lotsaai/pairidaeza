// Creating a bot: a name and an identity color, then its chat opens (the `bot.create` follow-up in nav.ts).
import { signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Modal } from "../../../components/Modal";
import { Input } from "../../../components/Input";
import { BotFace } from "../components/BotFace";
import { FailureNote } from "../../../components/FailureNote";
import { IconButton } from "../../../components/IconButton";
import { TextButton } from "../../../components/TextButton";
import { isBusy } from "../../../lib/ops";
import { newBotOpen } from "../panel";
import { botColors, createBot } from "../state";

const op = { kind: "bot.create" } as const;
const pending = () => isBusy(op);
const close = () => newBotOpen.set(false);

/** The form: mounted only while the dialog is open, so the name and color start fresh each time. */
function NewBotForm() {
  const name = signal("");
  const color = signal(botColors[0]);
  const create = () => {
    if (!name().trim()) return;
    void createBot({ name: name(), color: color() });
  };
  return (
    <View class="gap-5">
      <View class="flex-row items-center justify-between">
        <Text role="header" class="text-lg font-semibold text-popover-foreground">
          New bot
        </Text>
        <IconButton icon="x" label="Close" disabled={pending()} onPress={close} />
      </View>
      <View class="items-center">
        <BotFace bot={{ name: name(), color: color() }} size={64} />
      </View>
      <Input
        value={name()}
        onChange={({ value }) => name.set(value)}
        onSubmit={create}
        readonly={pending()}
        maxLength={80}
        autoFocus
        placeholder="Name"
        accessibilityLabel="Bot name"
      />
      <View class="flex-row flex-wrap justify-center gap-2">
        <Each of={botColors} key={(c) => c}>
          {(c) => (
            <Button
              accessibilityLabel={`Color ${c()}`}
              selected={color() === c()}
              disabled={pending()}
              onPress={() => color.set(c())}
              class="size-8 items-center justify-center rounded-full border-2 border-transparent selected:border-foreground"
            >
              <View class="size-6 rounded-full" style={{ backgroundColor: c() }} />
            </Button>
          )}
        </Each>
      </View>
      <FailureNote {...op} />
      <View class="flex-row justify-end gap-2">
        <TextButton label="Cancel" disabled={pending()} onPress={close} />
        <TextButton
          label="Create"
          accessibilityLabel={pending() ? "Creating…" : "Create bot"}
          variant="primary"
          op={op}
          busyLabel="Creating…"
          disabled={!name().trim()}
          onPress={create}
        />
      </View>
    </View>
  );
}

export function NewBotDialog() {
  return (
    <Modal
      open={newBotOpen()}
      onOpenChange={({ open }) => !open && close()}
      closeOnEscape={!pending()}
      closeOnBackdropPress={!pending()}
      size="md"
    >
      <If when={newBotOpen()}>
        <NewBotForm />
      </If>
    </Modal>
  );
}
