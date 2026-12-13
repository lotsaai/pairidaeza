// Settings > Spaces and one space's page: rakazo's `SpacesSettingsPanel`, `SpaceSettingsPanel`, `SpaceMembersSettings`,
// `SpacePolicySettings`, `SpaceSettingOverrides` and `ExportBotsDialog` (apps/web/src/pages/settings/, components/spaces/). Line
// numbers below are those files'.
import { Clipboard, cleanup, effect, keymap, resource, Scroll, signal, Text, View } from "nsh";
import { Button, Checkbox } from "nsh/base";
import type { SpaceMember, SpaceMembers, SpacePolicyView } from "pairidaeza/native";
import { AppMenu } from "../../../components/AppMenu";
import { ConfirmDialog } from "../../../components/ConfirmDialog";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { MenuDivider } from "../../../components/MenuDivider";
import { MenuRow } from "../../../components/MenuRow";
import { Notice } from "../../../components/Notice";
import { SectionHeading } from "../../../components/SectionHeading";
import { SelectField } from "../../../components/SelectField";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsRow } from "../../../components/SettingsRow";
import { SwitchRow } from "../../../components/SwitchRow";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { errorText } from "../../../lib/requests";
import { chats } from "../../../lib/sidebar";
import { accountDisplay, Badge, CopyTextFallback, PersonRow } from "../../account";
import { ApprovalsSettings } from "../../approvals";
import { allBots } from "../../bots";
import { disconnectMemoryProvider, MemoryProviderSettings, readMemoryProvider } from "../../memory";
import { deploymentPrimary, SpaceModelsSettings } from "../../models";
import { setSettingsBusy } from "../../settings";
import { VaultSettings } from "../../vault";
import { VoiceSettings } from "../../voice";
import { newSpaceOpen, settingsSpaceId } from "../dialogs";
import {
  addMember,
  cancelInvites,
  createInvite,
  deleteSpace,
  exportBots,
  leaveSpace,
  readMembers,
  readOverrides,
  readPolicy,
  removeMember,
  renameSpace,
  SPACE_NAME_MAX_LENGTH,
  type Space,
  type SpaceSetting,
  savePolicy,
  setOverride,
  allSpaces,
  spaceById,
} from "../state";

/** The most bots one export holds (rakazo `RAKAZO_BOTS_EXPORT_MAX`). */
const BOTS_EXPORT_MAX = 1000;

/** Every space this person can open, each by name, even when there is only one (SpacesSettingsPanel.tsx:6-47). */
function SpacesList() {
  return (
    <View testID="settings-spaces">
      <SettingsGroup
        action={<TextButton label="New private space" icon="plus" variant="secondary" onPress={() => newSpaceOpen.set(true)} />}
        title=" "
      >
        <Each of={allSpaces()} key={(space) => space.id}>
          {(space, index) => (
            <Button
              accessibilityLabel={`Manage ${space().name}`}
              onPress={() => settingsSpaceId.set(space().id)}
              class={`min-h-15 w-full flex-row items-center justify-between gap-4 px-4 py-3 hover:bg-accent active:bg-accent ${index() === 0 ? "" : "border-t border-border"}`}
            >
              <Text class="min-w-0 shrink text-foreground">{space().name}</Text>
              <Icon name="chevron-right" size={16} tone="muted-foreground" />
            </Button>
          )}
        </Each>
      </SettingsGroup>
    </View>
  );
}

/** Who an address typed into the invite belongs to (rakazo core `spaceInvitee`, account/organizations.ts:72-90). */
function spaceInvitee(
  list: SpaceMembers,
  email: string,
): { kind: "member" } | { kind: "addable"; userId: string } | { kind: "outside" } | null {
  const address = email.trim().toLowerCase();
  const [local, domain = "", extra] = address.split("@");
  const dot = domain.lastIndexOf(".");
  if (!local || extra !== undefined || address.length > 254 || /\s/u.test(address)) return null;
  if (dot < 1 || dot === domain.length - 1) return null;
  if (list.members.some((person) => person.email.toLowerCase() === address)) return { kind: "member" };
  const person = list.addable.find((other) => other.email.toLowerCase() === address);
  return person ? { kind: "addable", userId: person.userId } : { kind: "outside" };
}

type Confirm = { kind: "remove"; member: SpaceMember } | { kind: "leave" };

/** The space's people; its owner invites, adds and removes, anyone else leaves (SpaceMembersSettings.tsx:33-344). */
function SpaceMembersSettings(props: { space: Space; onLeft: () => void }) {
  const members = resource(({ signal: abort }) => readMembers(props.space.id, abort));
  const email = signal<string | null>(null);
  const confirm = signal<Confirm | null>(null);
  const confirming = signal(false);
  const confirmError = signal<string | null>(null);
  const running = signal<"link" | "cancel" | "add" | "email" | null>(null);
  const failure = signal<string | null>(null);
  const manualLink = signal<string | null>(null);
  const inviteUrl = signal<string | null>(null);
  let latestCopy = 0;

  async function copyLink(url: string) {
    const attempt = ++latestCopy;
    inviteUrl.set(url);
    const result = await Clipboard.writeText(url);
    if (attempt !== latestCopy) return;
    manualLink.set(result === "failed" ? url : null);
    if (result !== "failed") toast("Invite link copied");
  }

  async function run(kind: "link" | "cancel" | "add" | "email", work: () => Promise<void>, failed: string) {
    running.set(kind);
    failure.set(null);
    try {
      await work();
      members.refetch();
    } catch (error) {
      failure.set(errorText(error, failed));
    } finally {
      running.set(null);
    }
  }

  const invitee = () => {
    const list = members();
    const typed = email();
    return list && typed !== null ? spaceInvitee(list, typed) : null;
  };
  const canManage = () => members()?.canManage === true;

  function inviteByEmail() {
    const who = invitee();
    const typed = email();
    if (!who || typed === null) return;
    if (who.kind === "outside") {
      void run(
        "email",
        async () => {
          const sent = await createInvite(props.space.id, typed.trim());
          email.set(null);
          // Nothing sends email here, so the link is shared by hand (SpaceMembersSettings.tsx:98-104).
          await copyLink(sent.url);
        },
        "Could not invite",
      );
      return;
    }
    // Someone in the organization joins directly, and someone already here needs nothing.
    if (who.kind === "addable") void run("add", () => addMember(props.space.id, who.userId), "Could not add member");
    email.set(null);
  }

  async function confirmAction(ask: Confirm) {
    confirming.set(true);
    confirmError.set(null);
    try {
      if (ask.kind === "leave") {
        await leaveSpace(props.space.id);
        confirm.set(null);
        props.onLeft();
        return;
      }
      await removeMember(props.space.id, ask.member.userId);
      confirm.set(null);
      members.refetch();
    } catch (error) {
      confirmError.set(errorText(error, ask.kind === "remove" ? "Could not remove member" : "Could not leave space"));
    } finally {
      confirming.set(false);
    }
  }

  const action = () => (
    <If when={members()}>
      {(list) => (
        <If
          when={list().canManage}
          else={
            <TextButton
              label="Leave space"
              icon="log-out"
              variant="destructive-secondary"
              onPress={() => {
                confirmError.set(null);
                confirm.set({ kind: "leave" });
              }}
            />
          }
        >
          <View class="flex-row items-center gap-1">
            {/* People already in the organization come first; an email or a link is for anyone else. */}
            <AppMenu
              align="end"
              trigger={
                <View
                  role="button"
                  accessibilityLabel="Invite"
                  class="flex-row items-center gap-1.5 rounded-full px-3 py-1.5 hover:bg-accent"
                >
                  <Icon name="user-plus" size={14} tone="foreground" />
                  <Text class="text-sm font-medium text-foreground">Invite</Text>
                </View>
              }
            >
              <Each of={list().addable} key={(person) => person.userId}>
                {(person) => (
                  <MenuRow
                    label={accountDisplay(person(), person().email).label}
                    onSelect={() => void run("add", () => addMember(props.space.id, person().userId), "Could not add member")}
                  />
                )}
              </Each>
              <If when={list().addable.length > 0}>
                <MenuDivider />
              </If>
              <MenuRow icon="mail" label="Invite by email" disabled={running() === "cancel"} onSelect={() => email.set("")} />
              <MenuRow
                icon="link"
                label="Copy invite link"
                disabled={running() === "cancel"}
                onSelect={() =>
                  void run("link", async () => copyLink((await createInvite(props.space.id)).url), "Could not create invite link")
                }
              />
            </AppMenu>
            {/* Rare, so it waits in a menu and only while some link is still unused. */}
            <If when={list().openInvites > 0}>
              <AppMenu align="end" trigger={<IconButton icon="more-horizontal" label="More" small />}>
                <MenuRow
                  label="Cancel open invites"
                  disabled={running() !== null}
                  onSelect={() =>
                    void run(
                      "cancel",
                      async () => {
                        await cancelInvites(props.space.id);
                        inviteUrl.set(null);
                      },
                      "Could not cancel invites",
                    )
                  }
                />
              </AppMenu>
            </If>
          </View>
        </If>
      )}
    </If>
  );

  return (
    <View class="gap-2" testID="space-members-settings">
      <SettingsGroup title="Members" action={action()}>
        <If
          when={members()}
          else={
            <Text class="px-4 py-3 text-[13px] text-muted-foreground">
              {members.error() !== undefined ? errorText(members.error(), "Could not load members") : "Loading…"}
            </Text>
          }
        >
          {(list) => (
            <View accessibilityLabel="Members">
              <Each of={list().members} key={(member) => member.userId}>
                {(member, index) => (
                  <PersonRow
                    first={index() === 0}
                    person={{ name: member().name, email: member().email, image: member().image ?? null }}
                    badge={
                      <>
                        <If when={member().role === "owner"}>
                          <Badge variant="secondary" label="Owner" />
                        </If>
                        <If when={member().guest}>
                          <Badge variant="outline" label="External" />
                        </If>
                      </>
                    }
                    trailing={
                      <If when={list().canManage && member().role !== "owner"}>
                        <AppMenu
                          align="end"
                          trigger={
                            <IconButton icon="more-horizontal" label={`Actions for ${accountDisplay(member(), member().email).label}`} />
                          }
                        >
                          <MenuRow
                            label="Remove"
                            destructive
                            onSelect={() => {
                              confirmError.set(null);
                              confirm.set({ kind: "remove", member: member() });
                            }}
                          />
                        </AppMenu>
                      </If>
                    }
                  />
                )}
              </Each>
            </View>
          )}
        </If>
      </SettingsGroup>
      <If when={canManage() && email() !== null}>
        <View class="gap-1.5">
          <View class="flex-row gap-2">
            <Input
              class="flex-1"
              accessibilityLabel="Email"
              placeholder="Email"
              keyboardType="email-address"
              autoCapitalize="none"
              autoComplete="off"
              autoFocus
              value={email() ?? ""}
              disabled={running() === "email"}
              onChange={({ value }) => email.set(value)}
              onSubmit={inviteByEmail}
            />
            <TextButton label="Invite" variant="primary" disabled={running() !== null || !invitee()} onPress={inviteByEmail} />
          </View>
          <If when={invitee()?.kind === "outside"}>
            <Text class="px-1 text-[13px] text-muted-foreground">
              {`Not in ${members()?.organizationName ?? ""}. They'll only see this Space.`}
            </Text>
          </If>
        </View>
      </If>
      <If when={members() ? failure() : null}>
        {(message) => (
          <Text role="alert" class="px-1 text-[13px] text-destructive">
            {message()}
          </Text>
        )}
      </If>
      <If when={canManage() ? inviteUrl() : null}>
        {(url) => (
          <View class="flex-row items-center gap-2">
            <Input class="flex-1" readonly selectTextOnFocus accessibilityLabel="Invite link" value={url()} />
            <IconButton icon="copy" label="Copy invite link" small onPress={() => void copyLink(url())} />
          </View>
        )}
      </If>
      <If when={confirm()}>
        {(ask) => (
          <ConfirmDialog
            onCancel={() => confirm.set(null)}
            title={
              ask().kind === "leave"
                ? `Leave ${props.space.name}?`
                : `Remove ${(() => {
                    const shown = ask();
                    return shown.kind === "remove" ? accountDisplay(shown.member, shown.member.email).label : "";
                  })()}?`
            }
            error={confirmError()}
            busy={confirming()}
            confirmLabel={ask().kind === "remove" ? "Remove" : "Leave"}
            onConfirm={() => void confirmAction(ask())}
          />
        )}
      </If>
      <If when={manualLink()}>
        {(link) => (
          <CopyTextFallback
            onDismiss={() => {
              latestCopy += 1;
              manualLink.set(null);
            }}
            text={link()}
            label="Invite link"
          />
        )}
      </If>
    </View>
  );
}

/** The limits the owner sets for everyone: shown to owners once someone else belongs, or while a limit is set
 * (SpacePolicySettings.tsx:11-102, core model-providers.ts:518-562). */
function SpacePolicySettings(props: { spaceId: string; memberCount: number }) {
  const view = resource(({ signal: abort }) => readPolicy(props.spaceId, abort));
  const saving = signal(false);
  async function save(next: {
    model: { provider: string; modelId: string } | null;
    membersCreateBots: boolean;
    allowedTools: string[] | null;
  }) {
    saving.set(true);
    try {
      view.mutate(await savePolicy(props.spaceId, next));
    } catch (error) {
      toast(errorText(error, "Something went wrong. Try again."));
    } finally {
      saving.set(false);
    }
  }
  const shown = (current: SpacePolicyView) =>
    current.canEdit && (current.model !== null || !current.membersCreateBots || current.allowedTools !== null || props.memberCount >= 2);
  // The models every member can run without a connection of their own: the deployment's default here (core `spaceModelChoices`).
  const firstModel = () => {
    const deployment = deploymentPrimary();
    return deployment ? { provider: deployment.provider, modelId: deployment.modelId } : null;
  };
  const policyOf = (current: SpacePolicyView) => ({
    model: current.model ?? null,
    membersCreateBots: current.membersCreateBots,
    allowedTools: current.allowedTools ?? null,
  });
  return (
    <If when={view() && shown(view() as SpacePolicyView) ? view() : undefined}>
      {(current) => (
        <View testID="space-policy">
          <SettingsGroup title="Policies">
            <View class="px-4 py-3">
              <SwitchRow
                label="Same model for every bot"
                checked={current().model !== null}
                disabled={saving() || (current().model === null && !firstModel())}
                onChange={(on) => void save({ ...policyOf(current()), model: on ? firstModel() : null })}
              />
              <If when={current().model}>
                {(model) => (
                  <View class="pt-3">
                    <SelectField
                      label="Model"
                      value={`${model().provider}:${model().modelId}`}
                      disabled={saving()}
                      items={[
                        { value: `${model().provider}:${model().modelId}`, title: model().modelId },
                        ...(firstModel() &&
                        `${firstModel()?.provider}:${firstModel()?.modelId}` !== `${model().provider}:${model().modelId}`
                          ? [{ value: `${firstModel()?.provider}:${firstModel()?.modelId}`, title: firstModel()?.modelId ?? "" }]
                          : []),
                      ]}
                      onChange={(key) => {
                        const picked = firstModel();
                        if (picked && key === `${picked.provider}:${picked.modelId}`) void save({ ...policyOf(current()), model: picked });
                      }}
                    />
                  </View>
                )}
              </If>
            </View>
            <View class="border-t border-border px-4 py-3">
              <SwitchRow
                label="Members can create bots"
                checked={current().membersCreateBots}
                disabled={saving()}
                onChange={(on) => void save({ ...policyOf(current()), membersCreateBots: on })}
              />
            </View>
            <View class="border-t border-border px-4 py-3">
              <SwitchRow
                label="Limit tools"
                checked={current().allowedTools !== null}
                disabled={saving()}
                // Limiting starts from what is connected now, so nothing in use stops at once.
                onChange={(on) => void save({ ...policyOf(current()), allowedTools: on ? current().tools.map((tool) => tool.key) : null })}
              />
              <If when={current().allowedTools !== null && current().tools.length > 0}>
                <View class="mt-3 overflow-hidden rounded-xl border border-border">
                  <Each of={current().tools} key={(tool) => tool.key}>
                    {(tool, index) => (
                      <View class={`px-4 py-3 ${index() === 0 ? "" : "border-t border-border"}`}>
                        <SwitchRow
                          label={tool().name}
                          checked={(current().allowedTools ?? []).includes(tool().key)}
                          disabled={saving()}
                          onChange={(on) => {
                            const allowed = current().allowedTools ?? [];
                            void save({
                              ...policyOf(current()),
                              allowedTools: on ? [...allowed, tool().key] : allowed.filter((key) => key !== tool().key),
                            });
                          }}
                        />
                      </View>
                    )}
                  </Each>
                </View>
              </If>
            </View>
          </SettingsGroup>
        </View>
      )}
    </If>
  );
}

const OVERRIDES: { id: SpaceSetting; label: string; resetConfirmation?: string }[] = [
  { id: "models", label: "Models" },
  { id: "voice", label: "Voice" },
  { id: "confirmations", label: "Approvals" },
  // Going back to the defaults deletes the Space's own credentials.
  { id: "credentials", label: "Vault", resetConfirmation: "Delete this Space's credentials?" },
];

/** Account settings the space follows until the member customizes them here (SpaceSettingOverrides.tsx:25-226). */
function SpaceSettingOverrides(props: {
  spaceId: string;
  hideUntilCustomized: boolean;
  ownsSpace: boolean;
  onBusyChange: (busy: boolean) => void;
}) {
  const overrides = resource(({ signal: abort }) => readOverrides(props.spaceId, abort));
  const memory = props.ownsSpace ? resource(({ signal: abort }) => readMemoryProvider(props.spaceId, abort)) : null;
  const pending = signal(false);
  const confirmingReset = signal<SpaceSetting | null>(null);
  const voiceBusy = signal(false);
  const vaultBusy = signal(false);
  const memoryBusy = signal(false);
  const memoryCustomizing = signal(false);
  const memoryConfirming = signal(false);
  const memoryResetting = signal(false);
  effect(() => props.onBusyChange(voiceBusy() || memoryBusy() || memoryResetting()));
  cleanup(() => props.onBusyChange(false));

  async function change(setting: SpaceSetting, enabled: boolean) {
    pending.set(true);
    try {
      await setOverride(props.spaceId, setting, enabled);
      overrides.mutate(await readOverrides(props.spaceId));
    } catch (error) {
      toast(errorText(error, "Something went wrong. Try again."));
    } finally {
      pending.set(false);
      confirmingReset.set(null);
    }
  }

  async function resetMemory() {
    memoryResetting.set(true);
    try {
      await disconnectMemoryProvider(props.spaceId);
      memory?.mutate(null);
      memoryCustomizing.set(false);
    } catch (error) {
      toast(errorText(error, "Something went wrong. Try again."));
    } finally {
      memoryResetting.set(false);
      memoryConfirming.set(false);
    }
  }

  const panel = (id: SpaceSetting) =>
    id === "models" ? (
      <SpaceModelsSettings spaceId={props.spaceId} />
    ) : id === "voice" ? (
      <VoiceSettings spaceId={props.spaceId} onBusyChange={(busy) => voiceBusy.set(busy)} />
    ) : id === "confirmations" ? (
      <ApprovalsSettings spaceId={props.spaceId} />
    ) : (
      <VaultSettings spaceId={props.spaceId} onBusyChange={(busy) => vaultBusy.set(busy)} />
    );
  const memoryCustomized = () => Boolean(memory?.());
  const hidden = () =>
    props.hideUntilCustomized && (overrides() ?? []).length === 0 && !memoryCustomized() && memory?.error() === undefined;

  return (
    <If
      when={overrides() !== undefined}
      else={
        <If when={overrides.error() !== undefined}>
          <Notice action={<TextButton label="Retry" variant="ghost" onPress={() => overrides.refetch()} />}>
            {errorText(overrides.error(), "Something went wrong. Try again.")}
          </Notice>
        </If>
      }
    >
      <If when={!hidden()}>
        <View class="gap-3">
          <View testID="space-setting-overrides">
            <SettingsGroup title="Settings for this Space">
              <Each of={OVERRIDES} key={(setting) => setting.id}>
                {(setting, index) => (
                  <View testID={`space-setting-${setting().id}`}>
                    <SettingsRow
                      first={index() === 0}
                      label={setting().label}
                      detail={(overrides() ?? []).includes(setting().id) ? undefined : "Same as your account"}
                      control={
                        <TextButton
                          variant="secondary"
                          accessibilityLabel={
                            (overrides() ?? []).includes(setting().id)
                              ? `Use account settings for ${setting().label}`
                              : `Customize ${setting().label}`
                          }
                          label={(overrides() ?? []).includes(setting().id) ? "Use account settings" : "Customize"}
                          disabled={pending() || (setting().id === "credentials" && vaultBusy())}
                          onPress={() => {
                            const custom = (overrides() ?? []).includes(setting().id);
                            if (custom && setting().resetConfirmation) confirmingReset.set(setting().id);
                            else void change(setting().id, !custom);
                          }}
                        />
                      }
                    >
                      <If when={(overrides() ?? []).includes(setting().id)}>
                        <View class="pt-3">{panel(setting().id)}</View>
                      </If>
                    </SettingsRow>
                  </View>
                )}
              </Each>
              {/* The memory provider is the whole Space's, so only its owner customizes it (SpaceSettingOverrides.tsx:232-305). */}
              <If when={memory && memory() !== undefined}>
                <View testID="space-setting-memory">
                  <SettingsRow
                    label="Memory provider"
                    detail={memoryCustomized() || memoryCustomizing() ? undefined : "Same as your account"}
                    control={
                      <TextButton
                        variant="secondary"
                        accessibilityLabel={
                          memoryCustomized() || memoryCustomizing()
                            ? "Use account settings for Memory provider"
                            : "Customize Memory provider"
                        }
                        label={memoryCustomized() || memoryCustomizing() ? "Use account settings" : "Customize"}
                        disabled={memoryResetting() || memoryBusy()}
                        onPress={() => (memoryCustomized() ? memoryConfirming.set(true) : memoryCustomizing.update((on) => !on))}
                      />
                    }
                  >
                    <If when={memoryCustomized() || memoryCustomizing()}>
                      <View class="pt-3">
                        <MemoryProviderSettings spaceId={props.spaceId} onBusyChange={(busy) => memoryBusy.set(busy)} />
                      </View>
                    </If>
                  </SettingsRow>
                </View>
              </If>
              <If when={memory && memory() === undefined && memory.error() !== undefined}>
                <View class="px-4 py-3">
                  <Notice action={<TextButton label="Retry" variant="ghost" onPress={() => memory?.refetch()} />}>
                    {errorText(memory?.error(), "Something went wrong. Try again.")}
                  </Notice>
                </View>
              </If>
            </SettingsGroup>
          </View>
          <If when={confirmingReset()}>
            {(setting) => (
              <ConfirmDialog
                onCancel={() => confirmingReset.set(null)}
                title={OVERRIDES.find((entry) => entry.id === setting())?.resetConfirmation ?? ""}
                description="This can't be undone."
                busy={pending()}
                confirmLabel="Delete"
                onConfirm={() => void change(setting(), false)}
              />
            )}
          </If>
          <If when={memoryConfirming()}>
            <ConfirmDialog
              onCancel={() => memoryConfirming.set(false)}
              title="Disconnect this Space's memory provider?"
              description="This can't be undone."
              busy={memoryResetting()}
              confirmLabel="Disconnect"
              onConfirm={() => void resetMemory()}
            />
          </If>
        </View>
      </If>
    </If>
  );
}

/** The space's bots, all ticked, saved by the server as one zip; a group ticks or unticks its bots in one step
 * (ExportBotsDialog.tsx:16-139). */
function ExportBotsDialog(props: { spaceId: string; onClose: () => void }) {
  const bots = () => allBots().filter((bot) => bot.spaceId === props.spaceId);
  const groups = () =>
    chats()
      .filter((chat) => chat.spaceId === props.spaceId && !(chat.botIds.length === 1 && chat.botIds[0] === chat.id))
      .map((chat) => ({ id: chat.id, name: chat.title, botIds: chat.botIds.filter((id) => bots().some((bot) => bot.id === id)) }))
      .filter((group) => group.botIds.length > 0);
  const unticked = signal<ReadonlySet<string>>(new Set());
  const ticked = () => bots().filter((bot) => !unticked().has(bot.id));
  const tooMany = () => ticked().length > BOTS_EXPORT_MAX;
  const exporting = signal(false);
  const failure = signal<string | null>(null);
  let open = true;
  cleanup(() => (open = false));

  function tick(ids: readonly string[], checked: boolean) {
    const next = new Set(unticked());
    for (const id of ids) {
      if (checked) next.delete(id);
      else next.add(id);
    }
    unticked.set(next);
  }

  async function run() {
    exporting.set(true);
    failure.set(null);
    try {
      await exportBots(
        props.spaceId,
        ticked().map((bot) => bot.id),
      );
      if (open) props.onClose();
    } catch (error) {
      failure.set(errorText(error, "Something went wrong. Try again."));
    } finally {
      exporting.set(false);
    }
  }

  const row = (key: string, label: string, ids: readonly string[]) => {
    const count = () => ids.filter((id) => !unticked().has(id)).length;
    return (
      <Checkbox
        checked={count() === ids.length}
        disabled={exporting()}
        onChange={({ checked }) => tick(ids, checked)}
        accessibilityLabel={label}
        testID={`export-${key}`}
        class="min-h-9 flex-row items-center gap-3 rounded-(--radius) px-1 disabled:opacity-40"
        indicatorClass="size-5 items-center justify-center rounded-sm border border-input checked:border-primary checked:bg-primary"
        indicator={
          <If when={count() > 0}>
            <Icon name={count() === ids.length ? "check" : "minus"} size={14} tone="primary-foreground" />
          </If>
        }
      >
        <Text class="min-w-0 flex-1 text-foreground">{label}</Text>
      </Checkbox>
    );
  };

  return (
    <ConfirmDialog
      variant="primary"
      title="Export bots"
      busy={exporting()}
      confirmDisabled={ticked().length === 0 || tooMany()}
      error={failure()}
      confirmLabel={ticked().length === 1 ? "Export 1 bot" : `Export ${ticked().length} bots`}
      onCancel={props.onClose}
      onConfirm={() => void run()}
    >
      {/* The list scrolls in a box of its own, so Cancel and Export stay in view (ExportBotsDialog.tsx:119, max-h-80). */}
      <Scroll class="max-h-80" contentClass="gap-3" testID="export-bots">
        <If when={tooMany()}>
          <Text class="text-[13px] text-muted-foreground">{`Choose at most ${BOTS_EXPORT_MAX} bots at a time.`}</Text>
        </If>
        <If when={groups().length > 0}>
          <View>
            <SectionHeading variant="label">Groups</SectionHeading>
            <Each of={groups()} key={(group) => group.id}>
              {(group) => row(group().id, group().name, group().botIds)}
            </Each>
          </View>
        </If>
        <View>
          <If when={groups().length > 0}>
            <SectionHeading variant="label">Bots</SectionHeading>
          </If>
          <Each of={bots()} key={(bot) => bot.id}>
            {(bot) => row(bot().id, bot().name, [bot().id])}
          </Each>
        </View>
      </Scroll>
    </ConfirmDialog>
  );
}

/** One space's page: its name, members, policies, the account settings it customizes, its bots' export, and deletion for its
 * owner (SpaceSettingsPanel.tsx:20-160). */
function SpacePage(props: { space: Space }) {
  const canRename = () => props.space.role === "owner";
  const canDelete = () => props.space.role === "owner" && !props.space.isDefault;
  const draft = signal<string | null>(null);
  const renaming = signal(false);
  const renameError = signal<string | null>(null);
  const exportingBots = signal(false);
  const overridesBusy = signal(false);
  const confirmingDelete = signal(false);
  const deleting = signal(false);
  const deleteError = signal<string | null>(null);
  const hasBotsToExport = () => allBots().some((bot) => bot.spaceId === props.space.id);
  const botCount = () => allBots().filter((bot) => bot.spaceId === props.space.id).length;
  // A rename in flight, or the export dialog that shows its own outcome, holds this page open.
  const busy = () => renaming() || overridesBusy() || exportingBots();
  effect(() => setSettingsBusy(busy()));
  cleanup(() => setSettingsBusy(false));
  // Escape drops the edit, even from inside the field; the binding takes it before Settings would close on it.
  effect(() => {
    if (draft() !== null) cleanup(keymap.bind("escape", () => draft.set(null), { when: "always" }));
  });

  function save() {
    const trimmed = draft()?.trim();
    if (renaming()) return;
    draft.set(null);
    if (!trimmed || trimmed === props.space.name) return;
    renaming.set(true);
    renameError.set(null);
    renameSpace(props.space.id, trimmed)
      .catch((error: Error) => renameError.set(errorText(error, "Could not rename space")))
      .finally(() => renaming.set(false));
  }

  async function remove() {
    deleting.set(true);
    deleteError.set(null);
    try {
      await deleteSpace(props.space.id);
      confirmingDelete.set(false);
      settingsSpaceId.set(null);
    } catch (error) {
      deleteError.set(errorText(error, "Could not delete space"));
    } finally {
      deleting.set(false);
    }
  }

  return (
    <View class="gap-8" testID="space-settings">
      <If when={canRename()}>
        <SettingsGroup>
          <SettingsRow
            first
            label="Name"
            error={renameError()}
            onDismiss={() => renameError.set(null)}
            control={
              <View>
                <Input
                  class="w-56"
                  maxLength={SPACE_NAME_MAX_LENGTH}
                  accessibilityLabel="Name"
                  disabled={renaming()}
                  value={draft() ?? props.space.name}
                  onChange={({ value }) => draft.set(value)}
                  onSubmit={save}
                  onBlur={save}
                />
              </View>
            }
          />
        </SettingsGroup>
      </If>
      <SpaceMembersSettings space={props.space} onLeft={() => settingsSpaceId.set(null)} />
      <SpacePolicySettings spaceId={props.space.id} memberCount={props.space.members.length} />
      <SpaceSettingOverrides
        spaceId={props.space.id}
        hideUntilCustomized={allSpaces().length <= 1}
        ownsSpace={canRename()}
        onBusyChange={(on) => overridesBusy.set(on)}
      />
      <If when={hasBotsToExport()}>
        <SettingsGroup>
          <SettingsRow
            first
            label="Bots"
            control={
              <TextButton variant="secondary" label="Export" accessibilityLabel="Export bots" onPress={() => exportingBots.set(true)} />
            }
          />
        </SettingsGroup>
      </If>
      <If when={exportingBots()}>
        <ExportBotsDialog spaceId={props.space.id} onClose={() => exportingBots.set(false)} />
      </If>
      <If when={canDelete()}>
        <View class="flex-row">
          {/* A setting still saving would race the deletion. */}
          <TextButton
            label="Delete space"
            icon="trash"
            variant="destructive-secondary"
            disabled={busy()}
            onPress={() => {
              deleteError.set(null);
              confirmingDelete.set(true);
            }}
          />
        </View>
      </If>
      <If when={confirmingDelete()}>
        <ConfirmDialog
          onCancel={() => confirmingDelete.set(false)}
          title={
            botCount() > 0
              ? `Delete ${props.space.name} and its ${botCount()} ${botCount() === 1 ? "bot" : "bots"}?`
              : `Delete ${props.space.name}?`
          }
          description="This cannot be undone."
          error={deleteError()}
          busy={deleting()}
          confirmLabel={deleting() ? "Deleting…" : "Delete"}
          onConfirm={() => void remove()}
        />
      </If>
    </View>
  );
}

/** Settings > Spaces: the list, or the space `settingsSpaceId` names. */
export function SpacesSettings() {
  // Leaving the section shows the list when it opens again.
  cleanup(() => settingsSpaceId.set(null));
  return (
    <If when={settingsSpaceId() ? spaceById(settingsSpaceId() ?? "") : undefined} else={<SpacesList />}>
      {(space) => (
        <Each of={[space().id]} key={(id) => id}>
          {() => <SpacePage space={space()} />}
        </Each>
      )}
    </If>
  );
}

/** The space page's header: its name, with Back to Spaces (SettingsOverlay.tsx:245-252, 361-371). */
export function spacesSubpage() {
  const space = settingsSpaceId() ? spaceById(settingsSpaceId() ?? "") : undefined;
  return space ? { title: space.name, back: () => settingsSpaceId.set(null) } : null;
}
