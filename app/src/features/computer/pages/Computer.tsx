import { cleanup, computed, effect, linkedSignal, signal, Text, View } from "nsh";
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

type Phase = "idle" | "loading" | "recovered" | "unavailable" | "failure";

function ComputersUnavailableHint(props: {
  sandboxProvider: string | null;
  onRecovered: (provider: string) => void;
  onRecoveryDismissed: () => void;
}) {
  // The server's provider, until a check here reads a newer one.
  const provider = linkedSignal(() => props.sandboxProvider);
  const phase = signal<Phase>("idle");
  const failure = signal<string | null>(null);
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
          </View>
        </If>
      </View>
    </If>
  );
}

function ComputerSettingsPanel() {
  // Once computers were off, the hint stays until this panel goes, so a recovery can show.
  const hintShown = computed((shown: boolean | undefined) => shown === true || computersAreUnavailable(sandboxProvider()));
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

export function ComputerSettings() {
  cleanup(releaseComputerRecovery);
  return (
    <View class="gap-8">
      <ComputerSettingsPanel />
      <ComputerDeviceSettings />
    </View>
  );
}
