// A space's settings: its name, who belongs (invite links, removing people), and leaving or deleting it.
import { Clipboard, Scroll, signal, Text, View } from "nsh";
import { AlertDialog } from "nsh/base";
import { Modal } from "../components/ui/Modal";
import { Input } from "../components/ui/Input";
import { FailureNote } from "../components/ui/FailureNote";
import { Field } from "../components/ui/Field";
import { IconButton } from "../components/ui/IconButton";
import { SectionTitle } from "../components/ui/SectionTitle";
import { TextButton } from "../components/ui/TextButton";
import { isBusy, onConfirmed } from "../ops";
import { spaceSettingsId } from "../nav";
import {
  cancelInvites,
  createInvite,
  deleteSpace,
  leaveSpace,
  removeMember,
  renameSpace,
  SPACE_NAME_MAX_LENGTH,
  spaceById,
} from "../store";

const close = () => spaceSettingsId.set(null);

/** What is typed in the name field, or null to show the saved name. */
const draft = signal<string | null>(null);
/** Set by Escape so the blur that follows it doesn't save. */
let reverting = false;

// The link reaches the clipboard once the server has confirmed the invite.
onConfirmed<string>("pages/SpaceSettings", "space.invite", (link) => void Clipboard.writeText(link));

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

function Body(props: { id: string }) {
  const space = () => spaceById(props.id);
  const save = () => {
    const value = draft()?.trim();
    draft.set(null);
    if (!reverting && value) void renameSpace(props.id, value);
    reverting = false;
  };
  const inviteOps = () => ({ kind: ["space.invite", "space.cancelInvites"], target: props.id });
  const leaveOps = () => ({ kind: ["space.leave", "space.delete"], target: props.id });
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
              <FailureNote kind="space.rename" target={s().id} />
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
                  op={{ kind: "space.cancelInvites", target: s().id }}
                  busyLabel="Cancelling…"
                  onPress={() => void cancelInvites(s().id)}
                />
              </If>
              <TextButton
                label="Invite"
                op={{ kind: "space.invite", target: s().id }}
                busyLabel="Inviting…"
                onPress={() => void createInvite(s().id)}
              />
            </View>
            <FailureNote {...inviteOps()} class="px-1" />
            <Each of={s().members} key={(m) => m.id}>
              {(m) => (
                <View class={isBusy({ kind: "space.removeMember", target: `${s().id}:${m().id}` }) ? "opacity-60" : ""}>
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
                        op={{ kind: "space.removeMember", target: `${s().id}:${m().id}` }}
                        onPress={() => void removeMember(s().id, m().id)}
                      />
                    </If>
                  </View>
                  <FailureNote kind="space.removeMember" target={`${s().id}:${m().id}`} class="px-1" />
                </View>
              )}
            </Each>
          </View>
          <If when={!s().isDefault}>
            <View class="gap-2">
              <FailureNote {...leaveOps()} />
              <View class="flex-row justify-end gap-2">
                <TextButton
                  label="Leave space"
                  op={{ kind: "space.leave", target: s().id }}
                  busyLabel="Leaving…"
                  onPress={async () => {
                    if (await confirm(`Leave "${s().name}"?`, "It leaves your sidebar.", "Leave")) void leaveSpace(s().id);
                  }}
                />
                <TextButton
                  label="Delete space"
                  op={{ kind: "space.delete", target: s().id }}
                  busyLabel="Deleting…"
                  onPress={async () => {
                    const ok = await confirm(`Delete "${s().name}"?`, "Its bots, groups and chats are deleted too.", "Delete");
                    if (ok) void deleteSpace(s().id);
                  }}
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
