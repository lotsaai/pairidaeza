// A space's settings: its name, who belongs (invite links, removing people), and leaving or deleting it.
import { Clipboard, Scroll, signal, Text, View } from "nsh";
import { AlertDialog } from "nsh/base";
import { Modal } from "../../components/Modal";
import { Input } from "../../components/Input";
import { FailureNote } from "../../components/FailureNote";
import { Field } from "../../components/Field";
import { IconButton } from "../../components/IconButton";
import { SectionTitle } from "../../components/SectionTitle";
import { TextButton } from "../../components/TextButton";
import { failureText } from "../../components/FailureNote";
import { spaceSettingsId } from "./dialogs";
import { cancelInvites, createInvite, deleteSpace, leaveSpace, removeMember, renameSpace, SPACE_NAME_MAX_LENGTH, spaceById } from "./state";

const close = () => spaceSettingsId.set(null);

/** What is typed in the name field, or null to show the saved name. */
const draft = signal<string | null>(null);
/** Set by Escape so the blur that follows it doesn't save. */
let reverting = false;

async function confirm(title: string, description: string, verb: string) {
  const { action } = await AlertDialog.show({
    title,
    description,
    actions: [
      { label: "Cancel", role: "cancel", id: "cancel" },
      { label: verb, role: "destructive", id: "yes" },
    ],
  });
  return action === "yes";
}

/** What one of the space's own actions is doing: which runs, and why the last one failed. */
type SpaceAction = "rename" | "invite" | "cancelInvites" | "leave" | "delete";

function Body(props: { id: string }) {
  const space = () => spaceById(props.id);
  const running = signal<SpaceAction | null>(null);
  const failed = signal<{ action: SpaceAction; message: string } | null>(null);
  /** Members being removed, and why a removal failed, by member id. */
  const removing = signal<ReadonlySet<string>>(new Set());
  const removeErrors = signal<Readonly<Record<string, string>>>({});
  const errorOf = (...actions: SpaceAction[]) => {
    const failure = failed();
    return failure && actions.includes(failure.action) ? failure.message : null;
  };
  const rename = async (name: string) => {
    running.set("rename");
    failed.set(null);
    try {
      await renameSpace(props.id, name);
    } catch (error) {
      failed.set({ action: "rename", message: failureText(error) });
    } finally {
      running.set(null);
    }
  };
  const save = () => {
    const value = draft()?.trim();
    draft.set(null);
    if (!reverting && value) void rename(value);
    reverting = false;
  };
  const inviteSomeone = async () => {
    running.set("invite");
    failed.set(null);
    try {
      void Clipboard.writeText(await createInvite(props.id));
    } catch (error) {
      failed.set({ action: "invite", message: failureText(error) });
    } finally {
      running.set(null);
    }
  };
  const cancelAll = async () => {
    running.set("cancelInvites");
    failed.set(null);
    try {
      await cancelInvites(props.id);
    } catch (error) {
      failed.set({ action: "cancelInvites", message: failureText(error) });
    } finally {
      running.set(null);
    }
  };
  const leave = async (name: string) => {
    if (!(await confirm(`Leave "${name}"?`, "It leaves your sidebar.", "Leave"))) return;
    running.set("leave");
    failed.set(null);
    try {
      await leaveSpace(props.id);
      close();
    } catch (error) {
      failed.set({ action: "leave", message: failureText(error) });
    } finally {
      running.set(null);
    }
  };
  const remove = async (name: string) => {
    if (!(await confirm(`Delete "${name}"?`, "Its bots, groups and chats are deleted too.", "Delete"))) return;
    running.set("delete");
    failed.set(null);
    try {
      await deleteSpace(props.id);
      close();
    } catch (error) {
      failed.set({ action: "delete", message: failureText(error) });
    } finally {
      running.set(null);
    }
  };
  const removeSomeone = async (memberId: string) => {
    removing.update((ids) => new Set([...ids, memberId]));
    removeErrors.update((all) => Object.fromEntries(Object.entries(all).filter(([id]) => id !== memberId)));
    try {
      await removeMember(props.id, memberId);
    } catch (error) {
      removeErrors.update((all) => ({ ...all, [memberId]: failureText(error) }));
    } finally {
      removing.update((ids) => new Set([...ids].filter((id) => id !== memberId)));
    }
  };
  return (
    <If when={space()}>
      {(s) => (
        <Scroll class="max-h-[32rem]" contentClass="gap-5">
          <Field label="Name">
            <>
              <Input
                value={draft() ?? s().name}
                onChange={({ value }) => draft.set(value)}
                onSubmit={save}
                onBlur={save}
                onKeyPress={({ key }) => {
                  if (key === "Escape") reverting = true;
                }}
                maxLength={SPACE_NAME_MAX_LENGTH}
                accessibilityLabel="Name"
              />
              <FailureNote message={errorOf("rename")} onDismiss={() => failed.set(null)} />
            </>
          </Field>
          <View class="gap-2">
            <SectionTitle>Members</SectionTitle>
            <View class="flex-row items-center gap-2 px-1">
              <Text class="flex-1 text-sm text-muted-foreground">
                {s().openInvites > 0 ? `${s().openInvites} open invite${s().openInvites === 1 ? "" : "s"}` : "No open invites"}
              </Text>
              <If when={s().openInvites > 0}>
                <TextButton
                  label="Cancel invites"
                  variant="ghost"
                  loading={running() === "cancelInvites"}
                  busyLabel="Cancelling…"
                  onPress={() => void cancelAll()}
                />
              </If>
              <TextButton label="Invite" loading={running() === "invite"} busyLabel="Inviting…" onPress={() => void inviteSomeone()} />
            </View>
            <FailureNote message={errorOf("invite", "cancelInvites")} onDismiss={() => failed.set(null)} class="px-1" />
            <Each of={s().members} key={(m) => m.id}>
              {(m) => (
                <View class={removing().has(m().id) ? "opacity-60" : ""}>
                  <View class="min-h-11 flex-row items-center gap-3 px-1">
                    <View class="flex-1">
                      <Text class="text-foreground">{m().name}</Text>
                      <Text class="text-sm text-muted-foreground">{m().email}</Text>
                    </View>
                    <Text class="text-sm text-muted-foreground">{m().role === "owner" ? "Owner" : "Member"}</Text>
                    <If when={m().role !== "owner"}>
                      <IconButton
                        icon="x"
                        label={`Remove ${m().name}`}
                        loading={removing().has(m().id)}
                        onPress={() => void removeSomeone(m().id)}
                      />
                    </If>
                  </View>
                  <FailureNote
                    message={removeErrors()[m().id]}
                    onDismiss={() => removeErrors.update((all) => Object.fromEntries(Object.entries(all).filter(([id]) => id !== m().id)))}
                    onRetry={() => void removeSomeone(m().id)}
                    class="px-1"
                  />
                </View>
              )}
            </Each>
          </View>
          <If when={!s().isDefault}>
            <View class="gap-2">
              <FailureNote message={errorOf("leave", "delete")} onDismiss={() => failed.set(null)} />
              <View class="flex-row justify-end gap-2">
                <TextButton label="Leave space" loading={running() === "leave"} busyLabel="Leaving…" onPress={() => void leave(s().name)} />
                <TextButton
                  label="Delete space"
                  loading={running() === "delete"}
                  busyLabel="Deleting…"
                  onPress={() => void remove(s().name)}
                />
              </View>
            </View>
          </If>
        </Scroll>
      )}
    </If>
  );
}

export function SpaceSettingsDialog() {
  return (
    <Modal
      open={spaceSettingsId() !== null}
      onOpenChange={({ open }) => !open && close()}
      size="md"
      class="gap-4"
      title="Space settings"
      dismissLabel="Close"
      onDismiss={close}
    >
      <If when={spaceSettingsId()}>{(id) => <Body id={id()} />}</If>
    </Modal>
  );
}
