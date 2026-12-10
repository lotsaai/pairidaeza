import { signal } from "nsh";
import { ComputerDecoder, type Bootstrap, type ComputerState, type ComputerSize, type ComputerProviderConfig } from "pairidaeza/native";
import { mockDocument } from "../../lib/fixtures";

export type Scope = "deployment" | "account";
const empty: ComputerProviderConfig = { provider: "default", defaultProvider: "", values: {}, savedSecrets: {} };
const state = signal<ComputerState>({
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
const document = mockDocument<ComputerState>("computer", (text) => ComputerDecoder.decode(text));
export const computerState = () => state();
export function loadComputer(bootstrap: Bootstrap): void {
  if (document.load(bootstrap.user.id, bootstrap.documents.computer)) state.set(bootstrap.documents.computer.state);
}

export async function saveProvider(scope: Scope, provider: string, values: Record<string, string>): Promise<void> {
  let changes: Partial<ComputerState> = {};
  await document.patch(() => {
    const current = state();
    const secrets = (current.providers.find((item) => item.id === provider)?.fields ?? []).filter((field) => field.kind === "secret");
    const previous = current[scope];
    const next: ComputerProviderConfig = {
      ...previous,
      provider,
      values: Object.fromEntries(Object.entries(values).filter(([key]) => !secrets.some((field) => field.key === key))),
      savedSecrets: Object.fromEntries(
        secrets
          .filter((field) => values[field.key]?.trim() || (previous.provider === provider && previous.savedSecrets[field.key]))
          .map((field) => [field.key, true]),
      ),
    };
    changes =
      scope === "deployment"
        ? { deployment: next, sandboxProvider: provider === "default" ? previous.defaultProvider : provider }
        : { account: next };
    return changes;
  });
  state.update((current) => ({ ...current, ...changes }));
}
export async function setAllowed(value: boolean): Promise<void> {
  if (state().allowed === value) return;
  await document.patch(() => ({ allowed: value }));
  state.update((current) => ({ ...current, allowed: value }));
}
export async function removeDevice(id: string): Promise<void> {
  await document.patch(() => ({ devices: state().devices.filter((device) => device.id !== id) }));
  state.update((current) => ({ ...current, devices: current.devices.filter((device) => device.id !== id) }));
}
export async function setSize(id: string, size: ComputerSize): Promise<void> {
  const update = (item: ComputerState["cloudComputers"][number]) =>
    item.id === id ? { ...item, size: state().availableSizes.includes(size) ? size : item.size, savedSize: size } : item;
  await document.patch(() => ({ cloudComputers: state().cloudComputers.map(update) }));
  state.update((current) => ({ ...current, cloudComputers: current.cloudComputers.map(update) }));
}
