import { type JSX, PanResponder, platform, signal, Text, View } from "nsh";
import { Button, MenuItem, MenuSeparator } from "nsh/base";
import { AppMenu } from "../../../components/AppMenu";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { MenuRow, menuRowClass } from "../../../components/MenuRow";
import { Notice } from "../../../components/Notice";
import { SectionHeading } from "../../../components/SectionHeading";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { errorText } from "../../../lib/requests";
import type { ModelChoice as Choice, ModelThinkingLevel as ThinkingLevel } from "pairidaeza/native";
import {
  choiceKey,
  type ConnectableProvider,
  connectFor,
  connectionFor,
  currentOrganizationId,
  deploymentPrimary,
  entryFor,
  listPatch,
  loadOrganizationModels,
  MAX_MODEL_BACKUPS,
  type ModelRole,
  organization,
  providerLabel,
  refreshAccount,
  reopen,
  roleDefaultThinking,
  roleEntry,
  type RoleModelOption,
  roleOptions,
  roles,
  roleThinkingLevels,
  sameChoice,
  saveOrganization,
  saveRole,
  settingsEditable,
  thinkingLabel,
} from "../state";
import { modelMark } from "../model-marks";
import { ModelMarkIcon } from "./ModelMarkIcon";
import { RoleModelPicker, rolePickerTrigger } from "./RoleModelPicker";

/** Marks a picker option as one of the organization's shared models. */
const ORGANIZATION = "organization:";

/** One ordered list per model purpose: the first row runs, the rest take over in order. */
export function ModelRoleSettings(props: {
  modelRole: ModelRole;
  title: string;
  hideHeading?: boolean;
  /** What runs when the first slot is empty. */
  defaultLabel: string;
  providers: ConnectableProvider[];
  /** Opens one connection's page. */
  onManage: (credentialId: string) => void;
  /** Opens one model's settings on the connection that runs it. */
  onManageModel: (choice: { modelId: string; credentialId: string }) => void;
  /** Offer effort on each row whose model can think. */
  thinking?: boolean;
  /** The connection form, when it was opened from this list. */
  panel?: JSX.Element;
  /** Sits at the end of the heading row. */
  headerAction?: JSX.Element;
  /** Extra items in the first row's menu. */
  primaryMenuItems?: JSX.Element;
}) {
  const role = () => props.modelRole;
  // A refused save or a failed reload, in the server's words; Retry reads the list again.
  const error = signal<string | null>(null);
  const reloading = signal(false);
  const reload = () => {
    reloading.set(true);
    error.set(null);
    void refreshAccount()
      .catch((cause) => error.set(errorText(cause, "Could not load models")))
      .finally(() => reloading.set(false));
  };
  const save = (update: Parameters<typeof saveRole>[1]) => {
    error.set(null);
    return saveRole(role(), update).catch((cause) => error.set(errorText(cause, "Could not save models")));
  };
  const view = () => roles()[role()];
  const primary = () => view().primary;
  const backups = () => view().backups;
  const rows = () => {
    const first = primary();
    return first ? [first, ...backups()] : backups();
  };
  const options = () => roleOptions(role());
  // The organization's shared models can only run as the main model.
  const organizationId = () => (role() === "main" ? (organization().selectedId ?? null) : null);
  const organizationChoice = () => organization().connections.find((entry) => entry.id === organizationId());
  const primaryOptions = (): RoleModelOption[] =>
    role() === "main"
      ? [
          ...options(),
          ...organization().connections.map((entry) => ({
            provider: "",
            id: entry.id,
            label: entry.label,
            providerName: "Organization",
            credentialId: `${ORGANIZATION}${entry.id}`,
          })),
        ]
      : options();
  const modelLabel = (choice: Choice) => roleEntry(role(), choice)?.label ?? choice.modelId;
  const providerName = (choice: Choice) => {
    const named = choice.credentialId && options().find((option) => option.credentialId === choice.credentialId)?.providerName;
    return named || providerLabel(choice.provider);
  };
  // What runs when the member chose no first model; named in the empty row. Only the main role
  // has a deployment default here.
  const deployment = () => (role() === "main" ? deploymentPrimary() : null);
  const deploymentSource = () => {
    const choice = deployment();
    return choice ? providerName(choice) : undefined;
  };
  const defaultName = () => {
    const choice = deployment();
    return choice ? modelLabel(choice) : props.defaultLabel;
  };
  const canAdd = () => Boolean(primary() || deployment() || organizationId()) && backups().length < MAX_MODEL_BACKUPS;
  // Order only means something once there is more than one row.
  const ordered = () => rows().length + (primary() ? 0 : 1) > 1;
  // Behind an organization model the saved main model stays, unseen, until the organization model goes.
  const hiddenPrimaryCount = () => (organizationId() && primary() ? 1 : 0);
  const rowClass = () => `min-h-[52px] flex-row items-center gap-2.5 py-2 pe-2 ${ordered() ? "ps-2" : "ps-3"}`;
  const choiceOf = (option: { provider: string; id: string; credentialId?: string }): Choice => ({
    provider: option.provider,
    modelId: option.id,
    ...(option.credentialId ? { credentialId: option.credentialId } : {}),
  });
  const commit = (next: Choice[]) => save((current) => listPatch(current, next));
  const canMove = (index: number, target: number) =>
    target >= hiddenPrimaryCount() && target < rows().length && target !== index && index >= hiddenPrimaryCount();
  const moved = (list: Choice[], index: number, target: number) => {
    const next = [...list];
    const [item] = next.splice(index, 1);
    if (item) next.splice(target, 0, item);
    return next;
  };
  const move = (index: number, target: number) => {
    if (canMove(index, target)) commit(moved(rows(), index, target));
  };
  const place = (slot: Choice | "add", choice: Choice) =>
    save((current) => {
      const list = current.primary ? [current.primary, ...current.backups] : current.backups;
      // A pick made from rows that were still catching up may already be in the loaded list; it keeps its place.
      if (list.some((item) => sameChoice(item, choice))) return {};
      const at = slot === "add" ? -1 : list.findIndex((item) => sameChoice(item, slot));
      return listPatch(current, at < 0 ? [...list, choice] : list.map((item, index) => (index === at ? choice : item)));
    });
  const setPrimary = (choice: Choice | null) =>
    save((current) => ({
      primary: choice,
      backups: choice ? current.backups.filter((item) => !sameChoice(item, choice)) : current.backups,
    }));
  const selectOrganization = (id: string | null) =>
    void saveOrganization(currentOrganizationId(), { kind: "select", id }).catch((cause) =>
      toast(errorText(cause, "Could not save organization model")),
    );
  const pickPrimary = (option: RoleModelOption | null) => {
    const shared = option?.credentialId?.startsWith(ORGANIZATION) ? option.credentialId.slice(ORGANIZATION.length) : null;
    if (shared) return selectOrganization(shared);
    // Saving a main model replaces the organization model on the server.
    const replaced = organizationId();
    void setPrimary(option ? choiceOf(option) : null).then(() =>
      replaced ? loadOrganizationModels(currentOrganizationId()).catch(() => {}) : undefined,
    );
  };
  // The primary is sent only when it is the row, so a fallback's effort never rewrites the main model.
  const setThinking = (target: Choice, level: ThinkingLevel | null) =>
    save((current) => {
      const withLevel = (item: Choice) => (sameChoice(item, target) ? { ...item, thinkingLevel: level } : item);
      return current.primary && sameChoice(current.primary, target)
        ? { primary: withLevel(current.primary) }
        : { backups: current.backups.map(withLevel) };
    });
  const connect = (slot: "primary" | number | "add") =>
    connectFor(role(), slot, role() === "main" && slot === "primary" && !primary() && !organizationId(), providerName);
  const reopenFor = (slot: "primary" | number | "add") => {
    const request = reopen();
    return request && request.role === role() && request.slot === slot ? { query: request.query, key: request.key } : undefined;
  };
  // The list as it reads mid-drag: the dragged row moves through it, and the order saves on release.
  const drag = signal<{ key: string; from: number; to: number } | null>(null);
  let rowHeight = 52;
  const shownRows = () => {
    const dragging = drag();
    return dragging ? moved(rows(), dragging.from, dragging.to) : rows();
  };
  const draggable = () => rows().length > 1 && !organizationId();
  const panFor = (choice: () => Choice) =>
    PanResponder.create({
      onMoveShouldSetPanResponder: (_event, gesture) =>
        platform.desktop && draggable() && Math.abs(gesture.dy) > 8 && Math.abs(gesture.dy) > Math.abs(gesture.dx),
      onPanResponderGrant: () => {
        const from = rows().findIndex((item) => sameChoice(item, choice()));
        if (from >= 0) drag.set({ key: choiceKey(choice()), from, to: from });
      },
      onPanResponderMove: (_event, gesture) =>
        drag.update(
          (current) =>
            current && { ...current, to: Math.max(0, Math.min(rows().length - 1, current.from + Math.round(gesture.dy / rowHeight))) },
        ),
      onPanResponderRelease: () => {
        const dragging = drag();
        drag.set(null);
        if (dragging) move(dragging.from, dragging.to);
      },
      onPanResponderTerminate: () => drag.set(null),
    });
  const number = (index: number) => (
    <View class="size-5 shrink-0 items-center justify-center rounded-md bg-accent">
      <Text class="text-xs text-muted-foreground">{String(index + 1)}</Text>
    </View>
  );
  const border = (first: boolean) => (first ? "" : "border-t border-border");
  const organizationName = () => organizationChoice()?.label ?? "Unavailable organization model";

  return (
    <View class="gap-2.5" testID={`model-role-${role()}`}>
      <If when={!props.hideHeading}>
        <View class="min-h-7 flex-row items-center justify-between gap-3">
          <SectionHeading variant="heading">{props.title}</SectionHeading>
          {props.headerAction}
        </View>
      </If>
      <View class="overflow-hidden rounded-xl border border-border">
        <If when={organizationId() || !primary()}>
          <View
            class={`${rowClass()} ${ordered() ? "ps-8" : ""}`}
            testID={organizationId() ? "model-role-organization" : "model-role-default"}
          >
            <If when={ordered()}>{number(0)}</If>
            <RoleModelPicker
              trigger={rolePickerTrigger({
                label: organizationId() ? organizationName() : defaultName(),
                sub: organizationId() ? (organizationChoice() ? "Organization" : undefined) : deploymentSource(),
                accessibilityLabel: props.hideHeading && !organizationId() ? props.defaultLabel : `Change ${props.title}`,
                leading:
                  organizationChoice() || deployment() ? (
                    <ModelMarkIcon
                      size={16}
                      mark={modelMark(
                        organizationChoice()
                          ? { modelLabel: organizationChoice()?.label }
                          : { provider: deployment()?.provider, modelId: deployment()?.modelId, modelLabel: defaultName() },
                      )}
                    />
                  ) : undefined,
              })}
              options={primaryOptions()}
              current={
                organizationId()
                  ? { provider: "", modelId: organizationId() ?? "", credentialId: `${ORGANIZATION}${organizationId()}` }
                  : (deployment() ?? undefined)
              }
              providers={props.providers}
              onPick={(option) => (option ? pickPrimary(option) : undefined)}
              onConnect={connect("primary")}
              reopen={reopenFor("primary")}
              onReopened={() => reopen.set(null)}
            />
            <If when={organizationId() || (deployment() && props.primaryMenuItems)}>
              <AppMenu
                align="end"
                trigger={
                  <IconButton
                    icon="more-horizontal"
                    label={`${organizationId() ? (organizationChoice()?.label ?? props.title) : defaultName()} options`}
                  />
                }
              >
                {organizationId() ? (
                  <MenuRow label="Remove" destructive onSelect={() => selectOrganization(null)} />
                ) : (
                  props.primaryMenuItems
                )}
              </AppMenu>
            </If>
          </View>
        </If>
        <Each of={shownRows()} key={choiceKey}>
          {(choice, index) => {
            const isPrimary = () => Boolean(primary()) && index() === 0;
            const name = () => modelLabel(choice());
            const connection = () => connectionFor(choice());
            const offset = () => (primary() ? 0 : 1);
            const levels = () => (props.thinking ? roleThinkingLevels(choice(), roleEntry(role(), choice())?.thinkingLevels) : []);
            const defaultThinking = () => roleDefaultThinking(choice(), levels());
            const thinkingLevels = (): ThinkingLevel[] =>
              levels().length > 0 && defaultThinking() === "off" ? ["off", ...levels()] : levels();
            const effectiveThinking = () => choice().thinkingLevel ?? defaultThinking();
            const dragged = () => drag()?.key === choiceKey(choice());
            const pan = panFor(choice);
            return (
              <If when={index() >= hiddenPrimaryCount()}>
                <View
                  onLayout={({ bounds }) => {
                    rowHeight = bounds.size.height || rowHeight;
                  }}
                  {...pan.panHandlers}
                  class={`${rowClass()} ${border(index() === hiddenPrimaryCount() && !organizationId() && Boolean(primary()))}`}
                  classList={{ "rounded-lg bg-card shadow-lg": dragged() }}
                  testID={`model-role-row-${index() + offset() + 1}`}
                >
                  <If when={ordered()}>
                    <>
                      <View class={`shrink-0 opacity-60 ${rows().length > 1 ? "" : "opacity-0"}`} accessibilityElementsHidden>
                        <Icon name="grip-vertical" size={14} tone="muted-foreground" />
                      </View>
                      {number(index() + offset())}
                    </>
                  </If>
                  <RoleModelPicker
                    trigger={rolePickerTrigger({
                      label: name(),
                      sub: providerName(choice()),
                      accessibilityLabel: `Change ${name()}`,
                      leading: (
                        <ModelMarkIcon
                          size={16}
                          mark={modelMark({ provider: choice().provider, modelId: choice().modelId, modelLabel: name() })}
                        />
                      ),
                    })}
                    options={isPrimary() ? primaryOptions() : options()}
                    current={choice()}
                    providers={props.providers}
                    onPick={(option) => (isPrimary() ? pickPrimary(option) : option ? place(choice(), choiceOf(option)) : setPrimary(null))}
                    onConnect={connect(isPrimary() ? "primary" : index())}
                    reopen={reopenFor(isPrimary() ? "primary" : index())}
                    onReopened={() => reopen.set(null)}
                  />
                  <If when={thinkingLevels().length > 0}>
                    <AppMenu
                      align="end"
                      trigger={
                        <Button
                          accessibilityLabel={`Thinking: ${thinkingLabel(effectiveThinking())} (${name()})`}
                          class="h-6 shrink-0 flex-row items-center rounded-full bg-secondary px-2 hover:bg-accent"
                        >
                          <Text class="text-xs text-muted-foreground">{`Thinking: ${thinkingLabel(effectiveThinking())}`}</Text>
                        </Button>
                      }
                    >
                      <>
                        <Text class="px-2 py-1.5 text-xs font-medium text-muted-foreground">Thinking</Text>
                        <Each of={thinkingLevels()} key={(level) => level}>
                          {(level) => (
                            <MenuItem
                              role="menuitemradio"
                              checked={effectiveThinking() === level()}
                              onSelect={() => setThinking(choice(), level() === defaultThinking() ? null : level())}
                              class={menuRowClass}
                              indicator={<Icon name="check" size={16} tone="popover-foreground" />}
                              indicatorClass="size-4 opacity-0 checked:opacity-100"
                            >
                              <Text class="flex-1 text-sm text-popover-foreground">{thinkingLabel(level())}</Text>
                            </MenuItem>
                          )}
                        </Each>
                      </>
                    </AppMenu>
                  </If>
                  <AppMenu align="end" trigger={<IconButton icon="more-horizontal" label={`${name()} options`} />}>
                    <>
                      <If when={rows().length > 1}>
                        <>
                          <MenuRow label="Move up" disabled={!canMove(index(), index() - 1)} onSelect={() => move(index(), index() - 1)} />
                          <MenuRow
                            label="Move down"
                            disabled={!canMove(index(), index() + 1)}
                            onSelect={() => move(index(), index() + 1)}
                          />
                          <MenuSeparator class="my-1 h-px bg-border" />
                        </>
                      </If>
                      <If when={isPrimary() && props.primaryMenuItems}>
                        <>
                          {props.primaryMenuItems}
                          <MenuSeparator class="my-1 h-px bg-border" />
                        </>
                      </If>
                      <If when={connection()}>
                        {(owner) => (
                          <>
                            <If when={settingsEditable(owner(), entryFor(choice().provider, choice().modelId), choice().modelId)}>
                              <MenuRow
                                label="Manage model"
                                onSelect={() => props.onManageModel({ modelId: choice().modelId, credentialId: owner().id })}
                              />
                            </If>
                            <MenuRow label="Manage provider" onSelect={() => props.onManage(owner().id)} />
                          </>
                        )}
                      </If>
                      <MenuRow label="Remove" destructive onSelect={() => commit(rows().filter((_, item) => item !== index()))} />
                    </>
                  </AppMenu>
                </View>
              </If>
            );
          }}
        </Each>
        <If when={canAdd()}>
          <View class="border-t border-border">
            <RoleModelPicker
              trigger={
                <Button accessibilityLabel="Add fallback" class="group w-full flex-row items-center gap-2 px-3 py-3">
                  <Icon name="plus" size={16} tone="muted-foreground" />
                  <Text class="text-sm text-muted-foreground group-hover:text-foreground">Add fallback</Text>
                </Button>
              }
              options={options().filter((option) => rows().every((row) => !sameChoice(row, choiceOf(option))))}
              providers={props.providers}
              onPick={(option) => (option ? place("add", choiceOf(option)) : undefined)}
              onConnect={connect("add")}
              reopen={reopenFor("add")}
              onReopened={() => reopen.set(null)}
            />
          </View>
        </If>
      </View>
      {props.panel}
      <If when={error()}>
        {(message) => (
          <Notice tone="error" action={<TextButton label="Retry" variant="ghost" disabled={reloading()} onPress={reload} />}>
            {message()}
          </Notice>
        )}
      </If>
    </View>
  );
}
