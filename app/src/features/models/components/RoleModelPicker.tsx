import { cleanup, effect, type JSX, signal, Text, untracked, View } from "nsh";
import { Button, type CommandRef } from "nsh/base";
import { CommandMenu } from "../../../components/CommandMenu";
import { Icon } from "../../../components/Icon";
import { Popover } from "../../../components/Popover";
import type { ModelChoice as Choice } from "pairidaeza/native";
import { type ConnectableProvider, newestModelsFirst, type RoleModelOption, SEARCH_THRESHOLD } from "../state";

/** The row that opens a role's picker: the model's name, and what runs it beside (rakazo `rolePickerTrigger`). */
export function rolePickerTrigger(args: { label: string; sub?: string; accessibilityLabel: string; disabled?: boolean }) {
  return (
    <Button
      accessibilityLabel={args.accessibilityLabel}
      disabled={args.disabled}
      class="min-w-0 flex-1 flex-row items-baseline gap-2 rounded-md py-1 disabled:opacity-40"
    >
      <Text class="shrink truncate text-base text-foreground">{args.label}</Text>
      <If when={args.sub}>{(sub) => <Text class="shrink truncate text-[13px] text-muted-foreground">{sub()}</Text>}</If>
    </Button>
  );
}

const optionValue = (option: RoleModelOption) => `${option.provider}:${option.id}:${option.credentialId ?? ""}`;
const connectValue = (provider: ConnectableProvider) => `connect:${provider.id}:${provider.baseUrl ?? ""}`;

/**
 * One picker for every model a role can use: connected models pick directly, and providers that still need a connection
 * hand off to the connection form (rakazo role-model-picker.tsx).
 */
export function RoleModelPicker(props: {
  trigger: JSX.Element;
  options: RoleModelOption[];
  providers: ConnectableProvider[];
  /** The deployment's model, offered to clear the slot back to it; `included` when it pays. */
  defaultOption?: { label: string; included?: boolean };
  /** The model in use; its row is checked and active when the picker opens, and picking it only closes. */
  current?: Choice;
  onPick: (option: RoleModelOption | null) => void;
  onConnect: (provider: ConnectableProvider) => void;
  /** Opens the picker searching for `query`, e.g. a provider that just connected. */
  reopen?: { query: string; key: number };
  onReopened?: () => void;
}) {
  const open = signal(false);
  const query = signal("");
  let fromReopen = false;
  let command: CommandRef | undefined;
  const needle = () => query().trim().toLowerCase();
  const matches = (parts: string[]) => needle() === "" || parts.some((part) => part.toLowerCase().includes(needle()));
  const rowCount = () => props.options.length + props.providers.length;
  const showSearch = () => rowCount() > SEARCH_THRESHOLD || needle() !== "";
  const visibleOptions = () => props.options.filter((option) => matches([option.label, option.id, option.providerName]));
  const visibleProviders = () => props.providers.filter((provider) => matches([provider.name]));
  const grouped = () => {
    const byName = new Map<string, RoleModelOption[]>();
    for (const option of visibleOptions()) byName.set(option.providerName, [...(byName.get(option.providerName) ?? []), option]);
    return [...byName].map(
      ([name, entries]) => [name, newestModelsFirst(entries.map((entry) => ({ ...entry }))) as RoleModelOption[]] as const,
    );
  };
  const currentValue = () => {
    const current = props.current;
    const found =
      current &&
      props.options.find(
        (option) => option.provider === current.provider && option.id === current.modelId && option.credentialId === current.credentialId,
      );
    return found ? optionValue(found) : undefined;
  };
  const items = () => [
    ...(props.defaultOption && needle() === "" ? [{ id: "default", label: props.defaultOption.label }] : []),
    ...grouped().flatMap(([name, entries]) =>
      entries.map((option) => ({
        id: optionValue(option),
        label: option.label,
        keywords: [option.id, name],
        group: name,
        checked: optionValue(option) === currentValue(),
      })),
    ),
    ...visibleProviders().map((provider) => ({ id: connectValue(provider), label: provider.name, group: null as string | null })),
  ];
  const shortcut = (id: string) =>
    id === "default" ? (props.defaultOption?.included ? "Included" : "Default") : id.startsWith("connect:") ? "Connect" : null;
  const close = () => {
    open.set(false);
    if (!fromReopen) return;
    fromReopen = false;
    props.onReopened?.();
  };
  const choose = (id: string) => {
    if (id === "default") {
      props.onPick(null);
      close();
      return;
    }
    const provider = props.providers.find((entry) => connectValue(entry) === id);
    if (provider) {
      close();
      props.onConnect(provider);
      return;
    }
    const option = props.options.find((entry) => optionValue(entry) === id);
    // The model in use is already saved; picking it again changes nothing.
    if (option && id !== currentValue()) props.onPick(option);
    close();
  };
  // Keyed on the request, so later renders of the same request do not reopen it.
  effect(() => {
    const request = props.reopen;
    if (!request) return;
    untracked(() => {
      query.set(request.query);
      open.set(true);
      fromReopen = true;
    });
  });
  cleanup(() => (fromReopen = false));
  return (
    <Popover
      open={open()}
      onOpenChange={({ open: next }) => {
        if (!next) return close();
        query.set("");
        open.set(true);
      }}
      onOpen={() => {
        const value = currentValue();
        if (value && needle() === "") command?.highlight(value);
      }}
      placement="bottom"
      align="start"
      flush
      popupClass="w-[360px] max-w-full"
      trigger={props.trigger}
    >
      <CommandMenu
        ref={(ref) => (command = ref)}
        items={items()}
        query={query()}
        onQueryChange={({ query: next }) => query.set(next)}
        filterable={false}
        searchable={showSearch()}
        autoFocus
        placeholder="Search"
        accessibilityLabel="Model options"
        searchAccessibilityLabel="Search models"
        onSelect={({ id }) => choose(id)}
        onCancel={close}
        renderItem={(entry) => (
          <View class="flex-row items-center gap-2">
            <Text class="min-w-0 flex-1 shrink truncate text-sm text-popover-foreground">{entry.label}</Text>
            <If when={shortcut(entry.id)}>{(text) => <Text class="text-[13px] text-muted-foreground">{text()}</Text>}</If>
            <If when={entry.checked}>
              <Icon name="check" size={16} tone="popover-foreground" />
            </If>
          </View>
        )}
        emptyLabel="No matching models"
      />
    </Popover>
  );
}
