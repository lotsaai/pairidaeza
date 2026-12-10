// A new group chat: a name and 2–10 bots. In the panel beside or over the chat on wide windows, a page on phones.
import { Scroll, signal, Text, View } from "nsh";
import { Checkbox } from "nsh/base";
import { Input } from "../../../components/Input";
import { BotFace } from "../../bots";
import { FailureNote } from "../../../components/FailureNote";
import { Field } from "../../../components/Field";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import { openChat } from "../navigation";
import { closePanel } from "../../shell";
import { botsInSpace, createGroup, GROUP_NAME_MAX_LENGTH } from "../state";
import { currentSpaceId } from "../../spaces";
import { GROUP_MEMBER_MAX, GROUP_MEMBER_MIN } from "../../bots";

export function NewGroupForm(props: { onClose: () => void }) {
  const name = signal("");
  const filter = signal("");
  const picked = signal<string[]>([]);
  const onlySelected = signal(false);
  const creating = signal(false);
  const error = signal<string | null>(null);

  const shown = () => {
    const q = filter().trim().toLowerCase();
    return botsInSpace(currentSpaceId()).filter((b) => b.name.toLowerCase().includes(q) && (!onlySelected() || picked().includes(b.id)));
  };
  const ready = () => name().trim().length > 0 && picked().length >= GROUP_MEMBER_MIN && picked().length <= GROUP_MEMBER_MAX;
  const toggle = (id: string, on: boolean) =>
    picked.update((all) => (on ? (all.includes(id) || all.length >= GROUP_MEMBER_MAX ? all : [...all, id]) : all.filter((x) => x !== id)));
  const create = async () => {
    if (!ready() || creating()) return;
    creating.set(true);
    error.set(null);
    try {
      const group = await createGroup(name(), picked());
      openChat(group.id);
    } catch (cause) {
      error.set(failureText(cause));
    } finally {
      creating.set(false);
    }
  };

  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center gap-3 px-4 pt-3 pb-2">
        <Text role="header" class="flex-1 text-lg font-semibold text-foreground">
          New group
        </Text>
        <IconButton icon="x" label="Cancel new group" onPress={props.onClose} />
      </View>
      <Scroll class="flex-1" contentClass="gap-4 p-4">
        <Field label="Name">
          <Input
            value={name()}
            onChange={({ value }) => name.set(value)}
            readonly={creating()}
            placeholder="Name group"
            maxLength={GROUP_NAME_MAX_LENGTH}
            accessibilityLabel="Name"
          />
        </Field>
        <View class="gap-2">
          <View class="flex-row items-center justify-between px-1">
            <Text class="text-sm font-medium text-foreground">{`Members (${picked().length})`}</Text>
            <TextButton
              label={onlySelected() ? "Show all" : "Show selected"}
              variant="ghost"
              onPress={() => onlySelected.update((v) => !v)}
            />
          </View>
          <Input value={filter()} onChange={({ value }) => filter.set(value)} placeholder="Filter bots" accessibilityLabel="Filter bots" />
          <Text class="px-1 text-sm text-muted-foreground">{`Pick ${GROUP_MEMBER_MIN}–${GROUP_MEMBER_MAX}`}</Text>
          <If when={shown().length > 0} else={<Text class="px-1 py-3 text-sm text-muted-foreground">No bots match</Text>}>
            <View class="gap-1">
              <Each of={shown()} key={(b) => b.id}>
                {(bot) => (
                  <Checkbox
                    checked={picked().includes(bot().id)}
                    disabled={!picked().includes(bot().id) && picked().length >= GROUP_MEMBER_MAX}
                    onChange={({ checked }) => toggle(bot().id, checked)}
                    accessibilityLabel={picked().includes(bot().id) ? `Remove ${bot().name} from group` : `Add ${bot().name} group`}
                    class="min-h-11 flex-row items-center gap-3 rounded-(--radius) px-2 py-1.5 hover:bg-accent disabled:opacity-40"
                    indicatorClass="size-5 items-center justify-center rounded-sm border border-input checked:border-primary checked:bg-primary"
                    indicator={
                      <If when={picked().includes(bot().id)}>
                        <Icon name="check" size={14} tone="primary-foreground" />
                      </If>
                    }
                  >
                    <BotFace bot={bot()} size={32} />
                    <Text class="flex-1 text-foreground">{bot().name}</Text>
                  </Checkbox>
                )}
              </Each>
            </View>
          </If>
        </View>
      </Scroll>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void create()} class="px-3 pt-2" />
      <View class="flex-row justify-end border-t border-border p-3">
        <View class={ready() ? "" : "opacity-40"}>
          <TextButton label="Create group" variant="primary" loading={creating()} busyLabel="Creating…" onPress={() => void create()} />
        </View>
      </View>
    </View>
  );
}

/** The phone's page for the form. */
export function NewGroupPage() {
  return <NewGroupForm onClose={closePanel} />;
}
