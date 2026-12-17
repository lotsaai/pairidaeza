import { VaultDecoder, type VaultImportResult, type VaultItem, type VaultRevealed } from "pairidaeza/native";
import { answer } from "../../lib/requests";
import type { VaultImportRow } from "./vaultImport";
import type { VaultEditorResult } from "./vaultModel";

const base = (space?: string) => (space ? `/api/v1/spaces/${encodeURIComponent(space)}/vault` : "/api/v1/me/vault");
const item = (space: string | undefined, name: string) => `${base(space)}/items/${encodeURIComponent(name)}`;

export async function readItems(space?: string, abort?: AbortSignal): Promise<VaultItem[]> {
  return VaultDecoder.items(await answer(`${base(space)}/items`, "GET", undefined, abort));
}

export async function putItem(space: string | undefined, result: VaultEditorResult): Promise<VaultItem> {
  const value = result.contact ? { contact: result.contact } : result.secret;
  return VaultDecoder.item(
    await answer(`${base(space)}/items`, "PUT", {
      destination: result.destination,
      ...(value ? { value } : {}),
      ...(result.title !== undefined ? { title: result.title } : {}),
      ...(result.note !== undefined ? { note: result.note } : {}),
      ...(result.policy ? { policy: result.policy } : {}),
      ...(result.allBots !== undefined ? { allBots: result.allBots } : {}),
      ...(result.botIds ? { botIds: result.botIds } : {}),
      ...(result.alsoOn ? { alsoOn: result.alsoOn } : {}),
    }),
  );
}

export async function revealItem(space: string | undefined, name: string): Promise<VaultRevealed> {
  return VaultDecoder.revealed(await answer(`${item(space, name)}/reveal`, "POST"));
}

export async function removeItem(space: string | undefined, name: string): Promise<void> {
  await answer(item(space, name), "DELETE");
}

export async function importLogins(space: string | undefined, rows: VaultImportRow[]): Promise<VaultImportResult> {
  return VaultDecoder.imported(await answer(`${base(space)}/import`, "POST", { rows }));
}
