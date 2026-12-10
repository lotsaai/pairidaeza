// Creating a bot: a name and an identity color, then its chat opens once the bot is saved.
import { batch, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Modal } from "../../../components/Modal";
import { Input } from "../../../components/Input";
import { BotFace } from "../components/BotFace";
import { FailureNote } from "../../../components/FailureNote";
import { IconButton } from "../../../components/IconButton";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import { newBotOpen } from "../panel";
import { botColors, createBot } from "../state";

/** Whether the bot is being created: the dialog stays and refuses to close until the server answers. */
const creating = signal(false);
const close = () => newBotOpen.set(false);

/** The form: mounted only while the dialog is open, so the name and color start fresh each time. */
function NewBotForm(props: { onCreated: (botId: string) => void }) {
  const name = signal("");
  const color = signal(botColors[0]);
  const error = signal<string | null>(null);
  const create = async () => {
    if (!name().trim() || creating()) return;
    creating.set(true);
    error.set(null);
    try {
      const bot = await createBot({ name: name(), color: color() });
      batch(() => {
        close();
        props.onCreated(bot.id);
      });
    } catch (failure) {
      error.set(failureText(failure));
    } finally {
      creating.set(false);
    }
  };
  return (
    <View class="gap-5">
      <View class="flex-row items-center justify-between">
        <Text role="header" class="text-lg font-semibold text-popover-foreground">
          New bot
        </Text>
        <IconButton icon="x" label="Close" disabled={creating()} onPress={close} />
      </View>
      <View class="items-center">
        <BotFace bot={{ name: name(), color: color() }} size={64} />
      </View>
      <Input
        value={name()}
        onChange={({ value }) => name.set(value)}
        onSubmit={() => void create()}
        readonly={creating()}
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
              disabled={creating()}
              onPress={() => color.set(c())}
              class="size-8 items-center justify-center rounded-full border-2 border-transparent selected:border-foreground"
            >
              <View class="size-6 rounded-full" style={{ backgroundColor: c() }} />
            </Button>
          )}
        </Each>
      </View>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void create()} />
      <View class="flex-row justify-end gap-2">
        <TextButton label="Cancel" disabled={creating()} onPress={close} />
        <TextButton
          label="Create"
          accessibilityLabel={creating() ? "Creating…" : "Create bot"}
          variant="primary"
          loading={creating()}
          busyLabel="Creating…"
          disabled={!name().trim()}
          onPress={() => void create()}
        />
      </View>
    </View>
  );
}

/** The New bot dialog; `onCreated` gets the new bot's id once the server saved it (the shell opens its chat). */
export function NewBotDialog(props: { onCreated: (botId: string) => void }) {
  return (
    <Modal
      open={newBotOpen()}
      onOpenChange={({ open }) => !open && close()}
      closeOnEscape={!creating()}
      closeOnBackdropPress={!creating()}
      size="md"
    >
      <If when={newBotOpen()}>
        <NewBotForm onCreated={props.onCreated} />
      </If>
    </Modal>
  );
}
