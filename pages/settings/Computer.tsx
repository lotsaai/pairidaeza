import { cleanup, effect, openUrl, signal, Text, View } from "nsh";
import { Collapsible } from "nsh/base";
import { defineNamespace } from "../../api";
import { ComputerDeviceRow } from "../../components/settings/ComputerDeviceRow";
import { IconButton } from "../../components/ui/IconButton";
import { Field } from "../../components/ui/Field";
import { Input } from "../../components/ui/Input";
import { SelectField } from "../../components/ui/SelectField";
import { SettingsGroup } from "../../components/settings/SettingsGroup";
import { SettingsRow } from "../../components/settings/SettingsRow";
import { SwitchSetting } from "../../components/settings/SwitchSetting";
import { TextButton } from "../../components/ui/TextButton";
import { dismiss, failedOp, isPending, onConfirmed, type OpRef } from "../../ops";
import { needsServer } from "../../components/settings/needsServer";

type ProviderField = {
  key: string;
  label: string;
  kind: "text" | "secret" | "url" | "select";
  required: boolean;
  options?: { value: string; label: string }[];
};
type Provider = { id: string; displayName: string; fields: ProviderField[]; capabilities: { perAccount: boolean } };
type ProviderSettings = {
  provider: string;
  defaultProvider: string;
  values: Record<string, string>;
  savedSecrets: Record<string, boolean>;
};
type Scope = "deployment" | "account";
type Device = { id: string; name: string; connected: boolean; bound: boolean };
type Size = "standard" | "large" | "xlarge";
type CloudComputer = { id: string; scope: "team" | "dedicated"; botName: string | null; size: Size; savedSize: Size };

type ComputerState = {
  /** The deployment's sandbox provider; "none" or "" means computers are off. */
  sandboxProvider: string;
  canConfigureComputers: boolean;
  computerSettingsEnabled: boolean;
  providers: Provider[];
  deployment: ProviderSettings;
  account: ProviderSettings;
  /** This window can offer the switch that lets bots use this computer. */
  thisComputer: boolean;
  allowed: boolean;
  plainHttp: boolean;
  devices: Device[];
  cloudComputers: CloudComputer[];
  /** The sizes the plan includes. */
  availableSizes: Size[];
  canManage: boolean;
};

const empty: ProviderSettings = { provider: "default", defaultProvider: "", values: {}, savedSecrets: {} };
const computer = defineNamespace<ComputerState>("computer", {
  sandboxProvider: "",
  canConfigureComputers: false,
  computerSettingsEnabled: false,
  providers: [],
  deployment: empty,
  account: empty,
  thisComputer: false,
  allowed: false,
  plainHttp: false,
  devices: [],
  cloudComputers: [],
  availableSizes: [],
  canManage: false,
});
const sandboxProvider = computer.field("sandboxProvider");
const canConfigureComputers = computer.field("canConfigureComputers");
const computerSettingsEnabled = computer.field("computerSettingsEnabled");
const providers = computer.field("providers");
const settingsOf = { deployment: computer.field("deployment"), account: computer.field("account") };
const thisComputer = computer.field("thisComputer");
const allowed = computer.field("allowed");
const plainHttp = computer.field("plainHttp");
const devices = computer.field("devices");
const cloudComputers = computer.field("cloudComputers");
const availableSizes = computer.field("availableSizes");
const canManage = computer.field("canManage");

// rakazo apps/web/src/lib/computers/computer-sandbox.ts
const computersAreUnavailable = (provider: string) => provider === "none" || provider === "";
const canChooseOwnComputer = (provider: string) =>
  !!provider && !computersAreUnavailable(provider) && provider !== "desktop" && provider !== "fake";

// Saving the provider, letting bots use this computer, changing a size and removing a computer change what bots may do: each waits for the server.
const saveProvider = (scope: Scope, provider: string, values: Record<string, string>) =>
  computer.run({
    kind: "computer.saveProvider",
    target: scope,
    mode: "pessimistic",
    fields: [scope, "sandboxProvider"],
    apply: (s) => {
      const fields = s.providers.find((item) => item.id === provider)?.fields ?? [];
      const secrets = fields.filter((field) => field.kind === "secret");
      const previous = s[scope];
      // Secrets are never stored in the document: only that one is saved.
      const next: ProviderSettings = {
        ...previous,
        provider,
        values: Object.fromEntries(Object.entries(values).filter(([key]) => !secrets.some((field) => field.key === key))),
        savedSecrets: Object.fromEntries(
          secrets
            .filter((field) => values[field.key]?.trim() || (previous.provider === provider && previous.savedSecrets[field.key]))
            .map((field) => [field.key, true]),
        ),
      };
      // An account's choice covers only its Team Computers, never what the deployment runs.
      return {
        ...s,
        [scope]: next,
        sandboxProvider: scope === "deployment" ? (provider === "default" ? previous.defaultProvider : provider) : s.sandboxProvider,
      };
    },
  });
const setAllowed = (value: boolean) =>
  computer.run({
    kind: "computer.setAllowed",
    mode: "pessimistic",
    fields: ["allowed"],
    apply: (s) => (s.allowed === value ? s : { ...s, allowed: value }),
  });
const removeDevice = (id: string) =>
  computer.run({
    kind: "computer.removeDevice",
    target: id,
    mode: "pessimistic",
    fields: ["devices"],
    apply: (s) => ({ ...s, devices: s.devices.filter((device) => device.id !== id) }),
  });
const setSize = (id: string, size: Size) =>
  computer.run({
    kind: "computer.setSize",
    target: id,
    mode: "pessimistic",
    fields: ["cloudComputers"],
    // rakazo's applySavedCloudComputerSize: the saved size is recorded, the shown one stays within the plan.
    apply: (s) => ({
      ...s,
      cloudComputers: s.cloudComputers.map((item) =>
        item.id === id ? { ...item, size: s.availableSizes.includes(size) ? size : item.size, savedSize: size } : item,
      ),
    }),
  });

/** "Saved" shows next to Save until the next edit or until the page closes, per scope. */
const saved = signal<Record<string, boolean>>({});
onConfirmed("pages/settings/Computer", "computer.saveProvider", (_result, record) =>
  saved.update((current) => ({ ...current, [record.target]: true })),
);

// rakazo's computerSizeLabel (packages/i18n/src/computer-usage.ts:23): the size's name with how many times faster than Standard it uses computer hours (billing.ts:13-17).
const sizeItems: { value: Size; title: string }[] = [
  { value: "standard", title: "Standard" },
  { value: "large", title: "Large (uses 2× hours)" },
  { value: "xlarge", title: "Extra large (uses 4× hours)" },
];
const sizeTitle = (size: Size) => sizeItems.find((item) => item.value === size)?.title ?? "";
const computerName = (item: CloudComputer) => (item.scope === "team" ? "Team Computer" : (item.botName ?? "Private Computer"));

/** Sizes the plan lacks are chosen only to see that it needs an upgrade: nothing is saved. Per-row notes live here until the page closes. */
const beyondPlan = signal<Record<string, Size | undefined>>({});
const changedSizes = signal<Record<string, boolean>>({});
const chosenSize = signal<Record<string, Size | undefined>>({});
onConfirmed("pages/settings/Computer", "computer.setSize", (_result, record) =>
  changedSizes.update((current) => ({ ...current, [record.target]: true })),
);

function CloudComputerRow(props: { item: CloudComputer; first: boolean }) {
  const op = (): OpRef => ({ kind: "computer.setSize", target: props.item.id });
  const name = () => computerName(props.item);
  const over = () => {
    const size = beyondPlan()[props.item.id];
    return size && !availableSizes().includes(size) ? size : undefined;
  };
  const shown = () => over() ?? (isPending(op()) ? chosenSize()[props.item.id] : undefined) ?? props.item.size;
  const failure = () => failedOp(op());
  return (
    <SettingsRow
      first={props.first}
      label={name()}
      control={
        canManage() ? (
          <SelectField
            label={`Size of ${name()}`}
            class="w-auto min-w-32 shrink-0"
            items={sizeItems}
            value={shown()}
            disabled={isPending(op())}
            onChange={(value) => {
              const size = sizeItems.find((item) => item.value === value)?.value;
              if (!size) return;
              const previous = failure();
              if (previous) dismiss(previous.id);
              changedSizes.update((current) => ({ ...current, [props.item.id]: false }));
              // rakazo's computerSizeChoice (packages/contracts/src/computers/computer.ts:153).
              const choice = !availableSizes().includes(size) ? "upgrade" : size === props.item.savedSize ? "unchanged" : "save";
              beyondPlan.update((current) => ({ ...current, [props.item.id]: choice === "upgrade" ? size : undefined }));
              if (choice === "save") {
                chosenSize.update((current) => ({ ...current, [props.item.id]: size }));
                void setSize(props.item.id, size);
              }
            }}
          />
        ) : (
          <Text class="text-sm text-muted-foreground">{sizeTitle(props.item.size)}</Text>
        )
      }
    >
      <If when={over()}>
        <Text class="mt-2 text-[13px] text-muted-foreground">Your plan does not include this size.</Text>
      </If>
      <If when={changedSizes()[props.item.id]}>
        <Text class="mt-2 text-[13px] text-muted-foreground">Applies on its next start.</Text>
      </If>
      <If when={failure()}>
        <Text role="alert" class="mt-2 text-[13px] text-destructive">
          Could not change computer size
        </Text>
      </If>
    </SettingsRow>
  );
}

/** Each of the Space's cloud computers with the size it starts at next (rakazo's CloudComputerSizes). */
function CloudComputerSizes() {
  return (
    <If when={cloudComputers().length > 0}>
      <SettingsGroup title="Cloud computers">
        <Each of={cloudComputers()} key={(item) => item.id}>
          {(item, index) => <CloudComputerRow item={item()} first={index() === 0} />}
        </Each>
      </SettingsGroup>
    </If>
  );
}

/** The provider computers run on, drawn from the fields the server describes (rakazo's ComputerProviderSettings). */
function ComputerProviderSettings(props: { scope: Scope; first?: boolean }) {
  const settings = settingsOf[props.scope];
  const offered = () => providers().filter((item) => props.scope === "deployment" || item.capabilities.perAccount);
  // Drafts start from the stored values each time the form opens.
  const provider = signal(settings().provider);
  const values = signal<Record<string, string>>({ ...settings().values });
  const saveOp = (): OpRef => ({ kind: "computer.saveProvider", target: props.scope });
  const pending = () => isPending(saveOp());
  const descriptor = () => offered().find((item) => item.id === provider());
  const set = (patch: { provider?: string; values?: Record<string, string> }) => {
    saved.update((current) => ({ ...current, [props.scope]: false }));
    if (patch.provider !== undefined) provider.set(patch.provider);
    if (patch.values) values.set(patch.values);
  };
  // A saved secret needs no new entry while nothing it can reach has changed.
  const savedSecret = (field: ProviderField) =>
    provider() === settings().provider &&
    settings().savedSecrets[field.key] &&
    !(descriptor()?.fields ?? []).some(
      (candidate) => candidate.kind === "url" && values()[candidate.key] !== settings().values[candidate.key],
    );
  const save = () => {
    if ((descriptor()?.fields ?? []).some((field) => field.required && !savedSecret(field) && !(values()[field.key] ?? "").trim())) return;
    void saveProvider(props.scope, provider(), values());
  };
  return (
    <If when={offered().length > 0}>
      <>
        <View class={`${props.first ? "" : "mt-4"} gap-3`}>
          <Field label="New computers run on">
            <SelectField
              label="New computers run on"
              items={[{ value: "default", title: "Default" }, ...offered().map((item) => ({ value: item.id, title: item.displayName }))]}
              value={provider()}
              disabled={pending()}
              onChange={(value) => set({ provider: value, values: value === settings().provider ? { ...settings().values } : {} })}
            />
          </Field>
          <Each of={descriptor()?.fields ?? []} key={(field) => field.key}>
            {(field) => (
              <Field label={field().label}>
                <If
                  when={field().kind === "select"}
                  else={
                    <Input
                      accessibilityLabel={field().label}
                      masked={field().kind === "secret"}
                      autoComplete={field().kind === "secret" ? "off" : undefined}
                      readonly={pending()}
                      value={values()[field().key] ?? ""}
                      placeholder={savedSecret(field()) ? "Saved" : undefined}
                      onChange={(e) => set({ values: { ...values(), [field().key]: e.value } })}
                    />
                  }
                >
                  <SelectField
                    label={field().label}
                    class="w-fit"
                    disabled={pending()}
                    value={values()[field().key] || (field().required ? null : "")}
                    items={[
                      ...(field().required ? [] : [{ value: "", title: "Default" }]),
                      ...(field().options ?? []).map((option) => ({ value: option.value, title: option.label })),
                    ]}
                    onChange={(value) => set({ values: { ...values(), [field().key]: value } })}
                  />
                </If>
              </Field>
            )}
          </Each>
          <If when={failedOp(saveOp())}>
            <Text role="alert" class="text-[13px] text-destructive">
              Could not save computer settings
            </Text>
          </If>
          <View class="flex-row items-center gap-3">
            <TextButton label="Save" variant="primary" disabled={pending()} onPress={save} />
            <If when={saved()[props.scope]}>
              <Text class="text-sm text-muted-foreground">Saved</Text>
            </If>
          </View>
        </View>
        <If when={props.scope === "deployment" && providers().some((item) => item.capabilities.perAccount)}>
          <MyComputers />
        </If>
      </>
    </If>
  );
}

/** The account's own provider, under the deployment's (rakazo's collapsible "My computers"). */
function MyComputers() {
  const open = signal(false);
  return (
    <View class="mt-4">
      <Collapsible open={open()} content={<ComputerProviderSettings scope="account" />}>
        <View
          role="button"
          accessibilityLabel="My computers"
          accessibilityState={{ expanded: open() }}
          onPress={() => open.update((value) => !value)}
          class="self-start py-0.5"
        >
          <Text class="text-[13px] text-muted-foreground">My computers</Text>
        </View>
      </Collapsible>
    </View>
  );
}

const setupHelp = "https://github.com/elie222/rakazo/blob/main/docs/self-host-sandbox-providers.md";

/** Shown while computers are off on this server (rakazo's ComputersUnavailableHint). */
function ComputersUnavailableHint() {
  return (
    <View class="gap-3">
      <Text class="text-[13px] leading-relaxed text-muted-foreground">Computers are off on this server.</Text>
      <View class="flex-row flex-wrap items-center gap-2">
        <TextButton label="Check again" variant="secondary" onPress={() => needsServer("Check again")} />
        <TextButton label="Setup help" variant="ghost" onPress={() => void openUrl(setupHelp)} />
      </View>
    </View>
  );
}

/** The provider card of the Computer page (rakazo's ComputerSettingsPanel). */
function ComputerSettingsPanel() {
  // Once shown, the hint stays mounted so a successful check can show its confirmation.
  const hintShown = signal(computersAreUnavailable(sandboxProvider()));
  effect(() => {
    if (computersAreUnavailable(sandboxProvider())) hintShown.set(true);
  });
  const scope = (): Scope => (canConfigureComputers() ? "deployment" : "account");
  return (
    <View class="rounded-xl border border-border px-4 py-4">
      <If when={hintShown()}>
        <ComputersUnavailableHint />
      </If>
      {/* The server decides what an account may change, including removing keys it saved. */}
      <If when={computerSettingsEnabled() && (canConfigureComputers() || sandboxProvider())}>
        <Each of={[scope()]} key={(item) => item}>
          {(item) => <ComputerProviderSettings scope={item()} first={!hintShown()} />}
        </Each>
      </If>
    </View>
  );
}

/** The computers paired to this account; devices belong to the user, not to a Space (rakazo's ComputerDeviceSettings). */
function ComputerDevices() {
  const pending = () => isPending({ kind: ["computer.setAllowed", "computer.removeDevice"] });
  const failure = () => failedOp({ kind: ["computer.setAllowed", "computer.removeDevice"] });
  return (
    <If when={devices().length > 0 || thisComputer() || plainHttp()}>
      <SettingsGroup title="Your devices">
        <View>
          <If
            when={plainHttp()}
            else={
              <If when={thisComputer()}>
                <SwitchSetting
                  first
                  label="Let bots use this computer"
                  checked={allowed()}
                  disabled={pending()}
                  onChange={(value) => {
                    const previous = failure();
                    if (previous) dismiss(previous.id);
                    void setAllowed(value);
                  }}
                />
              </If>
            }
          >
            <Text class="px-4 py-3 text-[13px] text-muted-foreground">
              Plain HTTP does not pair this computer. Use HTTPS, or a loopback server.
            </Text>
          </If>
          <Each of={devices()} key={(device) => device.id}>
            {(device, index) => (
              <ComputerDeviceRow
                first={index() === 0 && !plainHttp() && !thisComputer()}
                name={device().name}
                status={device().connected ? (device().bound ? "Bound to bots" : "Connected") : "Offline"}
                control={
                  <IconButton
                    destructive
                    icon="trash"
                    label={`Remove ${device().name}`}
                    disabled={pending()}
                    onPress={() => {
                      const previous = failure();
                      if (previous) dismiss(previous.id);
                      void removeDevice(device().id);
                    }}
                  />
                }
              />
            )}
          </Each>
          <If when={failure()}>
            {(record) => (
              <Text role="alert" class="px-4 py-3 text-[13px] text-destructive">
                {record().kind === "computer.removeDevice" ? "Could not remove" : "Could not change"}
              </Text>
            )}
          </If>
        </View>
      </SettingsGroup>
    </If>
  );
}

/** Settings > Computer: the provider card, the cloud computers' sizes and this account's devices. */
export function ComputerSettings() {
  cleanup(() => {
    saved.set({});
    beyondPlan.set({});
    changedSizes.set({});
    chosenSize.set({});
  });
  const showSetup = () =>
    computerSettingsEnabled() &&
    (canConfigureComputers() || canChooseOwnComputer(sandboxProvider()) || computersAreUnavailable(sandboxProvider()));
  return (
    <View class="gap-8">
      <If when={showSetup()}>
        <ComputerSettingsPanel />
      </If>
      <CloudComputerSizes />
      <ComputerDevices />
    </View>
  );
}
