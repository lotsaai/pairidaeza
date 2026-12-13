import { batch, signal } from "nsh";
import { type ComputerSetup, ComputerDecoder, type UserDeviceList } from "pairidaeza/native";
import { answer } from "../../lib/requests";

/** Whether this deployment runs computers and shows their settings (rakazo `Me.sandboxProvider`, `Me.computerSettingsEnabled`); null
 * until the first read. */
const setup = signal<ComputerSetup | null>(null);
/** The computers and phones paired to the account (rakazo `userDevicesQuery`); null until the first read. */
const deviceList = signal<UserDeviceList | null>(null);
const devicesFailed = signal(false);
const devicesReading = signal(false);

export const readSetup = async (): Promise<ComputerSetup> => ComputerDecoder.setup(await answer("/api/v1/me/computers"));

let setupReads = 0;
let deviceReads = 0;

/** Reads the paired devices again; a failed read keeps the last list and says so (react-query `isError` beside `data`). */
export function loadDevices(): void {
  const read = ++deviceReads;
  devicesReading.set(true);
  void answer("/api/v1/me/devices").then(
    (text) => {
      if (read !== deviceReads) return;
      batch(() => {
        deviceList.set(ComputerDecoder.devices(text));
        devicesFailed.set(false);
        devicesReading.set(false);
      });
    },
    () => {
      if (read !== deviceReads) return;
      batch(() => {
        devicesFailed.set(true);
        devicesReading.set(false);
      });
    },
  );
}

/** Reads what decides whether Settings offers Computers (SettingsOverlay.tsx:143-156): the deployment's setup and the paired devices. */
export function loadComputer(): void {
  const read = ++setupReads;
  void readSetup().then(
    (next) => {
      if (read === setupReads) setup.set(next);
    },
    // Unread, the setup offers nothing, as a reference account without `Me` would; the next launch or Check again reads it again.
    () => undefined,
  );
  loadDevices();
}

/** Sets the setup a check read (`onSandboxProviderChange`). */
export const setSandboxProvider = (sandboxProvider: string) =>
  setup.update((current) => (current ? { ...current, sandboxProvider } : current));

export const sandboxProvider = () => setup()?.sandboxProvider ?? null;
export const computerSettingsEnabled = () => setup()?.computerSettingsEnabled ?? false;
export const devices = () => deviceList()?.devices ?? [];
export const phones = () => deviceList()?.phones ?? [];
/** The list has answered at least once (react-query `isSuccess`). */
export const devicesLoaded = () => deviceList() !== null;
/** The last read of the list failed (react-query `isError`). */
export const devicesReadFailed = () => devicesFailed();
/** The list never answered and its last read failed (ComputerDeviceSettings.tsx:91). */
export const devicesLoadFailed = () => deviceList() === null && devicesFailed();
export const devicesFetching = () => devicesReading();

/** Removes the device `id` from the account (rakazo `removeUserDevice`); the list is read again either way, since a failed removal may
 * still have changed it (ComputerDeviceSettings.tsx:98-106). */
export async function removeDevice(id: string): Promise<void> {
  try {
    await answer(`/api/v1/me/devices/${encodeURIComponent(id)}`, "DELETE");
  } finally {
    loadDevices();
  }
}

// rakazo apps/web/src/lib/computers/computer-sandbox.ts:16-29
export const computersAreUnavailable = (provider: string | null) => provider === "none" || provider === "";
export const canChooseOwnComputer = (provider: string | null) =>
  !!provider && !computersAreUnavailable(provider) && provider !== "desktop" && provider !== "fake";

/** Holds the setup panel open for four seconds after a check finds computers again (SettingsOverlay.tsx:135-137, 187-189). */
const recoveryHold = signal(false);
let recoveryTimer: number | undefined;
export const keepComputerRecovery = () => recoveryHold();
export function holdComputerRecovery(): void {
  clearTimeout(recoveryTimer);
  recoveryHold.set(true);
  recoveryTimer = setTimeout(() => recoveryHold.set(false), 4000);
}
export function releaseComputerRecovery(): void {
  clearTimeout(recoveryTimer);
  recoveryHold.set(false);
}

/** The setup panel shows (SettingsOverlay.tsx:138-142). */
export const showComputerSetup = () =>
  computerSettingsEnabled() &&
  (canChooseOwnComputer(sandboxProvider()) || keepComputerRecovery() || computersAreUnavailable(sandboxProvider()));
