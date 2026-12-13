// Settings > Computers (rakazo apps/web/src/pages/settings/SettingsOverlay.tsx:476-495): the setup panel with its unavailable hint
// (AccountSettingsOverlay.tsx:498-544, ComputersUnavailableHint.tsx) and this account's devices (ComputerDeviceSettings.tsx). Phone access
// (PhonePairingSettings.tsx) needs the desktop app's phone bridge, and the cloud computer group's rows need a sandbox provider and plan
// sizes: neither exists here, so neither shows, as in the reference without them.
import { cleanup, effect, openUrl, signal, Text, View } from "nsh";
import { IconButton } from "../../../components/IconButton";
import { Notice } from "../../../components/Notice";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { Spinner } from "../../../components/Spinner";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { errorText } from "../../../lib/requests";
import { ComputerDeviceRow } from "../components/ComputerDeviceRow";
import {
  computersAreUnavailable,
  devices,
  devicesFetching,
  devicesLoaded,
  devicesLoadFailed,
  holdComputerRecovery,
  loadDevices,
  phones,
  readSetup,
  releaseComputerRecovery,
  removeDevice,
  sandboxProvider,
  setSandboxProvider,
  showComputerSetup,
} from "../state";

const setupHelp = "https://github.com/elie222/rakazo/blob/main/docs/self-host-sandbox-providers.md";

type Phase = "idle" | "loading" | "recovered" | "unavailable" | "failure";

/** Shown while computers are off on this server, with Check again (ComputersUnavailableHint.tsx:28-143). */
function ComputersUnavailableHint(props: {
  sandboxProvider: string | null;
  onRecovered: (provider: string) => void;
  onRecoveryDismissed: () => void;
}) {
  const provider = signal(props.sandboxProvider);
  const phase = signal<Phase>("idle");
  const failure = signal<string | null>(null);
  effect(() => provider.set(props.sandboxProvider));
  effect(() => {
    if (phase() !== "recovered") return;
    const timer = setTimeout(() => {
      props.onRecoveryDismissed();
      phase.set("idle");
    }, 4000);
    return () => clearTimeout(timer);
  });
  const unavailable = () => computersAreUnavailable(provider());
  async function checkAgain() {
    if (phase() === "loading") return;
    phase.set("loading");
    failure.set(null);
    try {
      const setup = await readSetup();
      provider.set(setup.sandboxProvider);
      if (computersAreUnavailable(setup.sandboxProvider)) {
        phase.set("unavailable");
        return;
      }
      props.onRecovered(setup.sandboxProvider);
      phase.set("recovered");
    } catch (error) {
      phase.set("failure");
      failure.set(errorText(error, "Could not reach the server"));
      // Do not treat stale cached provider as authoritative after a failed check.
      provider.set(null);
    }
  }
  const showUnavailableCopy = () => phase() === "failure" || (unavailable() && (phase() === "idle" || phase() === "unavailable"));
  return (
    <If when={showUnavailableCopy() || phase() === "loading" || phase() === "recovered"}>
      <View class="gap-3">
        <If when={phase() === "loading"}>
          <View accessibilityLabel="Checking computer setup…">
            <Spinner />
          </View>
        </If>
        <If when={phase() === "recovered"}>
          <Notice tone="success">Computers are available. Reload or open a bot to continue.</Notice>
        </If>
        <If when={showUnavailableCopy()}>
          <Text role={phase() === "failure" ? "alert" : undefined} class="text-[13px] leading-relaxed text-muted-foreground">
            {failure()
              ? `Could not verify computer setup (${failure()}). Fix the connection, then check again.`
              : "Computers are off on this server."}
          </Text>
        </If>
        <If when={unavailable() || phase() === "failure" || phase() === "loading"}>
          <View class="flex-row flex-wrap items-center gap-2">
            <TextButton
              label="Check again"
              busyLabel="Checking…"
              variant="secondary"
              loading={phase() === "loading"}
              onPress={() => void checkAgain()}
            />
            <TextButton label="Setup help" variant="ghost" onPress={() => void openUrl(setupHelp)} />
          </View>
        </If>
      </View>
    </If>
  );
}

/** The setup panel: the unavailable hint, which stays once shown so a successful check can show its confirmation
 * (AccountSettingsOverlay.tsx:498-544). */
function ComputerSettingsPanel() {
  const hintShown = signal(computersAreUnavailable(sandboxProvider()));
  effect(() => {
    if (computersAreUnavailable(sandboxProvider())) hintShown.set(true);
  });
  return (
    <If when={showComputerSetup() && hintShown()}>
      <ComputersUnavailableHint
        sandboxProvider={sandboxProvider()}
        onRecovered={(next) => {
          setSandboxProvider(next);
          holdComputerRecovery();
        }}
        onRecoveryDismissed={releaseComputerRecovery}
      />
    </If>
  );
}

/** The computers and phones paired to this account; devices belong to the person, not to a space (ComputerDeviceSettings.tsx:77-225). */
function ComputerDeviceSettings() {
  const pending = signal(false);
  async function remove(id: string) {
    pending.set(true);
    try {
      await removeDevice(id);
    } catch (error) {
      toast(errorText(error, "Could not remove"));
    } finally {
      pending.set(false);
    }
  }
  const rows = () => [
    ...devices().map((device) => ({
      id: device.deviceId,
      name: device.name,
      status: device.connected ? (device.bound ? "Bound to bots" : "Connected") : "Offline",
    })),
    ...phones().map((phone) => ({ id: phone.deviceId, name: phone.name, status: "Phone" })),
  ];
  return (
    <SettingsGroup title="Your devices">
      <View>
        <If when={devicesLoadFailed()}>
          <View class="px-4 py-3">
            <Notice action={<TextButton label="Retry" variant="secondary" disabled={devicesFetching()} onPress={loadDevices} />}>
              Could not load
            </Notice>
          </View>
        </If>
        {/* Only once the list has answered, so loading never looks like having none. */}
        <If when={devicesLoaded() && rows().length === 0}>
          <Text class="px-4 py-3 text-[13px] text-muted-foreground">Sign in to the desktop app on a computer to let your bots use it.</Text>
        </If>
        <Each of={rows()} key={(row) => row.id}>
          {(row, index) => (
            <ComputerDeviceRow
              first={index() === 0 && !devicesLoadFailed()}
              name={row().name}
              status={row().status}
              control={
                <IconButton
                  destructive
                  icon="trash"
                  label={`Remove ${row().name}`}
                  disabled={pending()}
                  onPress={() => void remove(row().id)}
                />
              }
            />
          )}
        </Each>
      </View>
    </SettingsGroup>
  );
}

/** Settings > Computers: the setup panel and this account's devices. Opening it reads the devices again. */
export function ComputerSettings() {
  loadDevices();
  cleanup(releaseComputerRecovery);
  return (
    <View class="gap-8">
      <ComputerSettingsPanel />
      <ComputerDeviceSettings />
    </View>
  );
}
