import { batch, signal } from "nsh";
import { type ComputerSetup, ComputerDecoder, type UserDeviceList } from "pairidaeza/native";
import { answer } from "../../lib/requests";

const setup = signal<ComputerSetup | null>(null);
const deviceList = signal<UserDeviceList | null>(null);
const devicesFailed = signal(false);
const devicesReading = signal(false);

export const readSetup = async (): Promise<ComputerSetup> => ComputerDecoder.setup(await answer("/api/v1/me/computers"));

let setupReads = 0;
let deviceReads = 0;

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

export function loadComputer(): void {
  const read = ++setupReads;
  void readSetup().then(
    (next) => {
      if (read === setupReads) setup.set(next);
    },
    () => undefined,
  );
  loadDevices();
}

export const setSandboxProvider = (sandboxProvider: string) =>
  setup.update((current) => (current ? { ...current, sandboxProvider } : current));

export const sandboxProvider = () => setup()?.sandboxProvider ?? null;
export const computerSettingsEnabled = () => setup()?.computerSettingsEnabled ?? false;
export const devices = () => deviceList()?.devices ?? [];
export const phones = () => deviceList()?.phones ?? [];
export const devicesLoaded = () => deviceList() !== null;
export const devicesReadFailed = () => devicesFailed();
export const devicesLoadFailed = () => deviceList() === null && devicesFailed();
export const devicesFetching = () => devicesReading();

export async function removeDevice(id: string): Promise<void> {
  try {
    await answer(`/api/v1/me/devices/${encodeURIComponent(id)}`, "DELETE");
  } finally {
    loadDevices();
  }
}

export const computersAreUnavailable = (provider: string | null) => provider === "none" || provider === "";
export const canChooseOwnComputer = (provider: string | null) =>
  !!provider && !computersAreUnavailable(provider) && provider !== "desktop" && provider !== "fake";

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

export const showComputerSetup = () =>
  computerSettingsEnabled() &&
  (canChooseOwnComputer(sandboxProvider()) || keepComputerRecovery() || computersAreUnavailable(sandboxProvider()));
