import { type JSX, signal, Text, View } from "nsh";
import { Button, MenuItem, MenuSeparator, Submenu } from "nsh/base";
import { AppMenu } from "../../../components/AppMenu";
import { FailureNote } from "../../../components/FailureNote";
import { failureText } from "../../../components/FailureNote";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { MenuRow, menuRowClass } from "../../../components/MenuRow";
import { SectionHeading } from "../../../components/SectionHeading";
import type { ModelChoice as Choice, ModelThinkingLevel as ThinkingLevel } from "pairidaeza/native";
import {
  choiceKey,
  type ConnectableProvider,
  connectFor,
  connectionFor,
  entryFor,
  listPatch,
  MAX_MODEL_BACKUPS,
  type ModelRole,
  providerLabel,
  reopen,
  roleOptions,
  roles,
  roleThinkingLevels,
  sameChoice,
  saveRole,
  settingsEditable,
  thinkingLabel,
} from "../state";
import { RoleModelPicker, rolePickerTrigger } from "./RoleModelPicker";

const optionClass = menuRowClass;

/** One ordered list per model purpose: the first row runs, the rest take over in order (rakazo ModelRoleSettings.tsx). */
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
  /** Offer effort for the first row when its model can think. */
  thinking?: boolean;
  /** The connection form, when it was opened from this list. */
  panel?: JSX.Element;
  /** Sits at the end of the heading row. */
  headerAction?: JSX.Element;
  /** Extra items in the first row's menu. */
  primaryMenuItems?: JSX.Element;
}) {
  const role = () => props.modelRole;
  const error = signal<string | null>(null);
  let retry: (() => void) | null = null;
  const save = (update: Parameters<typeof saveRole>[1]) => {
    retry = () => save(update);
    error.set(null);
    void saveRole(role(), update).then(
      () => {
        retry = null;
      },
      (cause) => error.set(failureText(cause)),
    );
  };
  const view = () => roles()[role()];
  const primary = () => view().primary;
  const backups = () => view().backups;
  const rows = () => {
    const first = primary();
    return first ? [first, ...backups()] : backups();
  };
  const options = () => roleOptions(role());
  const deploymentChoice = () => view().deploymentPrimary ?? null;
  const modelLabel = (choice: Choice) => entryFor(choice.provider, choice.modelId)?.label ?? choice.modelId;
  const providerName = (choice: Choice) => {
    const named = choice.credentialId && options().find((option) => option.credentialId === choice.credentialId)?.providerName;
    return named || providerLabel(choice.provider);
  };
  const deploymentLabel = () => {
    const chosen = deploymentChoice();
    return chosen ? modelLabel(chosen) : undefined;
  };
  const deploymentSource = () => {
    const chosen = deploymentChoice();
    return chosen ? (view().deploymentIncluded ? "Included" : providerName(chosen)) : undefined;
  };
  const thinkingLevels = () => {
    const first = primary();
    return props.thinking && first ? roleThinkingLevels(first) : [];
  };
  const canAdd = () => Boolean(primary() || deploymentChoice()) && backups().length < MAX_MODEL_BACKUPS;
  // Order only means something once there is more than one row.
  const ordered = () => rows().length + (primary() ? 0 : 1) > 1;
  const rowClass = () => `min-h-[52px] flex-row items-center gap-2.5 py-2 pe-2 ${ordered() ? "ps-2" : "ps-3"}`;
  const choiceOf = (option: { provider: string; id: string; credentialId?: string }): Choice => ({
    provider: option.provider,
    modelId: option.id,
    ...(option.credentialId ? { credentialId: option.credentialId } : {}),
  });
  const commit = (next: Choice[]) => save((current) => listPatch(current, next));
  const canMove = (index: number, target: number) => target >= 0 && target < rows().length && target !== index;
  const move = (index: number, target: number) => {
    if (!canMove(index, target)) return;
    const next = [...rows()];
    const [item] = next.splice(index, 1);
    if (item) next.splice(target, 0, item);
    commit(next);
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
  const setThinking = (level: ThinkingLevel | null) =>
    save((current) => ({ primary: current.primary && { ...current.primary, thinkingLevel: level } }));
  const connect = (slot: "primary" | number | "add") =>
    connectFor(role(), slot, role() === "main" && slot === "primary" && !primary(), providerName);
  const reopenFor = (slot: "primary" | number | "add") => {
    const request = reopen();
    return request && request.role === role() && request.slot === slot ? { query: request.query, key: request.key } : undefined;
  };
  const number = (index: number) => (
    <View class="size-5 shrink-0 items-center justify-center rounded-md bg-accent">
      <Text class="text-xs text-muted-foreground">{String(index + 1)}</Text>
    </View>
  );
  const border = (first: boolean) => (first ? "" : "border-t border-border");

  return (
    <View class="gap-2.5" testID={`model-role-${role()}`}>
      <If when={!props.hideHeading}>
        <View class="min-h-7 flex-row items-center justify-between gap-3">
          <SectionHeading variant="heading">{props.title}</SectionHeading>
          {props.headerAction}
        </View>
      </If>
      <View class="overflow-hidden rounded-xl border border-border">
        <If when={!primary()}>
          <View class={`${rowClass()} ${ordered() ? "ps-8" : ""}`} testID="model-role-default">
            <If when={ordered()}>{number(0)}</If>
            <RoleModelPicker
              trigger={rolePickerTrigger({
                label: deploymentLabel() ?? props.defaultLabel,
                sub: deploymentSource(),
                accessibilityLabel: props.hideHeading ? props.defaultLabel : `Change ${props.title}`,
              })}
              options={options()}
              current={deploymentChoice() ?? undefined}
              providers={props.providers}
              onPick={(option) => (option ? setPrimary(choiceOf(option)) : undefined)}
              onConnect={connect("primary")}
              reopen={reopenFor("primary")}
              onReopened={() => reopen.set(null)}
            />
            <If when={deploymentChoice() && props.primaryMenuItems}>
              <AppMenu align="end" trigger={<IconButton icon="more-horizontal" label={`${deploymentLabel()} options`} />}>
                {props.primaryMenuItems}
              </AppMenu>
            </If>
          </View>
        </If>
        <Each of={rows()} key={choiceKey}>
          {(choice, index) => {
            const isPrimary = () => Boolean(primary()) && index() === 0;
            const name = () => modelLabel(choice());
            const connection = () => connectionFor(choice());
            const offset = () => (primary() ? 0 : 1);
            return (
              <View
                class={`${rowClass()} ${border(index() === 0 && Boolean(primary()))}`}
                testID={`model-role-row-${index() + offset() + 1}`}
              >
                <If when={ordered()}>{number(index() + offset())}</If>
                <RoleModelPicker
                  trigger={rolePickerTrigger({ label: name(), sub: providerName(choice()), accessibilityLabel: `Change ${name()}` })}
                  options={options()}
                  current={choice()}
                  defaultOption={
                    isPrimary() && role() !== "main" && deploymentLabel() !== undefined
                      ? { label: deploymentLabel() ?? "", included: view().deploymentIncluded ?? undefined }
                      : undefined
                  }
                  providers={props.providers}
                  onPick={(option) =>
                    option ? (isPrimary() ? setPrimary(choiceOf(option)) : place(choice(), choiceOf(option))) : setPrimary(null)
                  }
                  onConnect={connect(isPrimary() ? "primary" : index())}
                  reopen={reopenFor(isPrimary() ? "primary" : index())}
                  onReopened={() => reopen.set(null)}
                />
                <If when={isPrimary() && thinkingLevels().length > 0 ? choice().thinkingLevel : null}>
                  {(level) => (
                    <View class="shrink-0 rounded-full bg-accent px-2 py-0.5">
                      <Text class="text-[13px] text-muted-foreground">{`Thinking: ${thinkingLabel(level())}`}</Text>
                    </View>
                  )}
                </If>
                <AppMenu align="end" trigger={<IconButton icon="more-horizontal" label={`${name()} options`} />}>
                  <>
                    <If when={isPrimary() && thinkingLevels().length > 0}>
                      <>
                        <Submenu
                          offset={4}
                          trigger={
                            <View class={menuRowClass}>
                              <Text class="flex-1 text-sm text-popover-foreground">Thinking</Text>
                              <Icon name="chevron-right" size={14} tone="muted-foreground" />
                            </View>
                          }
                          back={
                            <View class={menuRowClass}>
                              <Icon name="chevron-left" size={16} tone="muted-foreground" />
                              <Text class="text-sm font-medium text-popover-foreground">Thinking</Text>
                            </View>
                          }
                        >
                          <>
                            <MenuItem
                              role="menuitemradio"
                              checked={!choice().thinkingLevel}
                              onSelect={() => setThinking(null)}
                              class={optionClass}
                              indicator={<Icon name="check" size={16} tone="popover-foreground" />}
                              indicatorClass="size-4"
                            >
                              <Text class="flex-1 text-sm text-popover-foreground">Default</Text>
                            </MenuItem>
                            <Each of={thinkingLevels()} key={(level) => level}>
                              {(level) => (
                                <MenuItem
                                  role="menuitemradio"
                                  checked={choice().thinkingLevel === level()}
                                  onSelect={() => setThinking(level())}
                                  class={optionClass}
                                  indicator={<Icon name="check" size={16} tone="popover-foreground" />}
                                  indicatorClass="size-4"
                                >
                                  <Text class="flex-1 text-sm text-popover-foreground">{thinkingLabel(level())}</Text>
                                </MenuItem>
                              )}
                            </Each>
                          </>
                        </Submenu>
                        <MenuSeparator class="my-1 h-px bg-border" />
                      </>
                    </If>
                    <If when={rows().length > 1}>
                      <>
                        <MenuRow label="Move up" disabled={!canMove(index(), index() - 1)} onSelect={() => move(index(), index() - 1)} />
                        <MenuRow label="Move down" disabled={!canMove(index(), index() + 1)} onSelect={() => move(index(), index() + 1)} />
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
            );
          }}
        </Each>
        <If when={canAdd()}>
          <View class="border-t border-border">
            <RoleModelPicker
              trigger={
                <Button accessibilityLabel="Add fallback" class="w-full flex-row items-center gap-2 px-3 py-3 hover:bg-accent/50">
                  <Icon name="plus" size={16} tone="muted-foreground" />
                  <Text class="text-sm text-muted-foreground">Add fallback</Text>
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
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => retry?.()} />
    </View>
  );
}
