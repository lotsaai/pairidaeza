import { effect, openUrl, signal, Text, View } from "nsh";
import { Collapsible } from "nsh/base";
import { failureText } from "../../../components/FailureNote";
import { FailureNote } from "../../../components/FailureNote";
import { computerState, saveProvider, setAllowed, removeDevice, setSize, type Scope } from "../state";
import { ComputerDeviceRow } from "../components/ComputerDeviceRow";
import { IconButton } from "../../../components/IconButton";
import { Field } from "../../../components/Field";
import { Input } from "../../../components/Input";
import { SelectField } from "../../../components/SelectField";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsRow } from "../../../components/SettingsRow";
import { SwitchSetting } from "../../../components/SwitchSetting";
import { TextButton } from "../../../components/TextButton";
import { needsServer } from "../../../components/needsServer";
import { type CloudComputer, type ComputerProviderField, type ComputerSize } from "pairidaeza/native";

type ProviderField = ComputerProviderField;
type Size = ComputerSize;
const sandboxProvider = () => computerState().sandboxProvider;
const canConfigureComputers = () => computerState().canConfigureComputers;
const computerSettingsEnabled = () => computerState().computerSettingsEnabled;
const providers = () => computerState().providers;
const settingsOf = { deployment: () => computerState().deployment, account: () => computerState().account };
const thisComputer = () => computerState().thisComputer;
const allowed = () => computerState().allowed;
const plainHttp = () => computerState().plainHttp;
const devices = () => computerState().devices;
const cloudComputers = () => computerState().cloudComputers;
const availableSizes = () => computerState().availableSizes;
const canManage = () => computerState().canManage;

// rakazo apps/web/src/lib/computers/computer-sandbox.ts
const computersAreUnavailable = (provider: string) => provider === "none" || provider === "";
const canChooseOwnComputer = (provider: string) =>
  !!provider && !computersAreUnavailable(provider) && provider !== "desktop" && provider !== "fake";

// rakazo's computerSizeLabel (packages/i18n/src/computer-usage.ts:23): the size's name with how many times faster than Standard it uses computer hours (billing.ts:13-17).
const sizeItems: { value: Size; title: string }[] = [
  { value: "standard", title: "Standard" },
  { value: "large", title: "Large (uses 2× hours)" },
  { value: "xlarge", title: "Extra large (uses 4× hours)" },
];
const sizeTitle = (size: Size) => sizeItems.find((item) => item.value === size)?.title ?? "";
const computerName = (item: CloudComputer) => (item.scope === "team" ? "Team Computer" : (item.botName ?? "Private Computer"));

function CloudComputerRow(props: { item: CloudComputer; first: boolean }) {
  const pending = signal(false);
  const error = signal<string | null>(null);
  const changed = signal(false);
  const beyondPlan = signal<Size | undefined>(undefined);
  const chosenSize = signal<Size | undefined>(undefined);
  const save = async (size: Size) => {
    pending.set(true);
    error.set(null);
    chosenSize.set(size);
    try {
      await setSize(props.item.id, size);
      changed.set(true);
    } catch (cause) {
      error.set(failureText(cause));
    } finally {
      pending.set(false);
    }
  };
  const name = () => computerName(props.item);
  const over = () => {
    const size = beyondPlan();
    return size && !availableSizes().includes(size) ? size : undefined;
  };
  const shown = () => over() ?? (pending() ? chosenSize() : undefined) ?? props.item.size;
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
            disabled={pending()}
            onChange={(value) => {
              const size = sizeItems.find((item) => item.value === value)?.value;
              if (!size) return;
              error.set(null);
              changed.set(false);
              const choice = !availableSizes().includes(size) ? "upgrade" : size === props.item.savedSize ? "unchanged" : "save";
              beyondPlan.set(choice === "upgrade" ? size : undefined);
              if (choice === "save") void save(size);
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
      <If when={changed()}>
        <Text class="mt-2 text-[13px] text-muted-foreground">Applies on its next start.</Text>
      </If>
      <If when={error()}>
        <FailureNote
          message={error() ?? ""}
          onDismiss={() => error.set(null)}
          onRetry={() => {
            const size = chosenSize();
            if (size) void save(size);
          }}
        />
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
  const pending = signal(false);
  const error = signal<string | null>(null);
  const saved = signal(false);
  const descriptor = () => offered().find((item) => item.id === provider());
  const set = (patch: { provider?: string; values?: Record<string, string> }) => {
    saved.set(false);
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
  const save = async () => {
    if ((descriptor()?.fields ?? []).some((field) => field.required && !savedSecret(field) && !(values()[field.key] ?? "").trim())) return;
    pending.set(true);
    error.set(null);
    try {
      await saveProvider(props.scope, provider(), values());
      saved.set(true);
    } catch (cause) {
      error.set(failureText(cause));
    } finally {
      pending.set(false);
    }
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
          <If when={error()}>
            <FailureNote message={error() ?? ""} onDismiss={() => error.set(null)} onRetry={() => void save()} />
          </If>
          <View class="flex-row items-center gap-3">
            <TextButton label="Save" variant="primary" loading={pending()} disabled={pending()} onPress={() => void save()} />
            <If when={saved()}>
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
  const pending = signal(false);
  const error = signal<string | null>(null);
  const retry = signal<(() => void) | null>(null);
  const changeAllowed = async (value: boolean) => {
    pending.set(true);
    error.set(null);
    retry.set(() => void changeAllowed(value));
    try {
      await setAllowed(value);
    } catch (cause) {
      error.set(failureText(cause));
    } finally {
      pending.set(false);
    }
  };
  const remove = async (id: string) => {
    pending.set(true);
    error.set(null);
    retry.set(() => void remove(id));
    try {
      await removeDevice(id);
    } catch (cause) {
      error.set(failureText(cause));
    } finally {
      pending.set(false);
    }
  };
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
                  onChange={(value) => void changeAllowed(value)}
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
                    onPress={() => void remove(device().id)}
                  />
                }
              />
            )}
          </Each>
          <If when={error()}>
            <FailureNote message={error() ?? ""} onDismiss={() => error.set(null)} onRetry={() => retry()?.()} />
          </If>
        </View>
      </SettingsGroup>
    </If>
  );
}

/** Settings > Computer: the provider card, the cloud computers' sizes and this account's devices. */
export function ComputerSettings() {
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
