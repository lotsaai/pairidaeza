import { resource, signal } from "nsh";
import { type ComputerSetup, ComputerDecoder } from "pairidaeza/native";
import { sessionUser } from "../../lib/auth";
import { answer } from "../../lib/requests";

export const readSetup = async (abort?: AbortSignal): Promise<ComputerSetup> =>
  ComputerDecoder.setup(await answer("/api/v1/me/computers", "GET", undefined, abort));

const setupRead = resource(sessionUser, (_, { signal: abort }) => readSetup(abort));
const devicesRead = resource(sessionUser, async (_, { signal: abort }) =>
  ComputerDecoder.devices(await answer("/api/v1/me/devices", "GET", undefined, abort)),
);

export const loadDevices = () => devicesRead.refetch();

export function setSandboxProvider(sandboxProvider: string): void {
  const current = setupRead();
  if (current) setupRead.mutate({ ...current, sandboxProvider });
}

export const sandboxProvider = () => setupRead()?.sandboxProvider ?? null;
export const computerSettingsEnabled = () => setupRead()?.computerSettingsEnabled ?? false;
export const devices = () => devicesRead()?.devices ?? [];
export const phones = () => devicesRead()?.phones ?? [];
export const devicesLoaded = () => devicesRead() !== undefined;
export const devicesReadFailed = () => devicesRead.error() !== undefined;
export const devicesLoadFailed = () => !devicesLoaded() && devicesReadFailed();
export const devicesFetching = () => devicesRead.loading();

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
