import { signal } from "nsh";
import { VaultDecoder, type Bootstrap, type VaultState } from "pairidaeza/native";
import { mockDocument } from "../../lib/fixtures";
import { noneSkipped, type VaultImportRow, type VaultImportResult } from "./vaultImport";
import {
  newVaultItemName,
  originProblem,
  savedVaultItem,
  vaultItemTitle,
  type VaultEditorResult,
  type VaultItem,
  type VaultRevealed,
} from "./vaultModel";

const document = mockDocument<VaultState>("vault", (text) => VaultDecoder.decode(text));
const state = signal<VaultState>({ ownVault: false, items: [], secrets: {}, uses: {}, botEmails: [] });

export function loadVault(bootstrap: Bootstrap): void {
  if (document.load(bootstrap.user.id, bootstrap.documents.vault)) state.set(bootstrap.documents.vault.state);
}
export const vaultState = () => state();
const byName = (a: VaultItem, b: VaultItem) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0);

export async function putItem(result: VaultEditorResult): Promise<void> {
  const { origin, auth } = result.destination;
  if ((auth.type === "login" || auth.type === "bearer" || auth.type === "header" || auth.type === "basic") && originProblem(origin)) {
    throw new Error("Invalid origin");
  }
  let changes: Partial<VaultState> = {};
  await document.patch(() => {
    const current = state();
    const { item, secret } = savedVaultItem(current.items, result, current.secrets);
    changes = {
      items: [...current.items.filter((other) => other.name !== item.name), item].sort(byName),
      secrets: secret ? { ...current.secrets, [item.name]: secret } : current.secrets,
    };
    return changes;
  });
  state.update((value) => ({ ...value, ...changes }));
}

export async function dropItem(name: string): Promise<void> {
  let changes: Partial<VaultState> = {};
  await document.patch(() => {
    const current = state();
    const { [name]: _secret, ...secrets } = current.secrets;
    const { [name]: _uses, ...uses } = current.uses;
    changes = { items: current.items.filter((item) => item.name !== name), secrets, uses };
    return changes;
  });
  state.update((value) => ({ ...value, ...changes }));
}

export async function importLogins(rows: VaultImportRow[]): Promise<VaultImportResult> {
  let changes: Partial<VaultState> = {};
  await document.patch(() => {
    const current = state();
    const taken = current.items.map((item) => item.name);
    const added: VaultItem[] = [];
    const addedSecrets: Record<string, VaultRevealed> = {};
    for (const row of rows) {
      const preview = row.username.trim() ? { username: row.username } : {};
      const name = newVaultItemName(taken, row.title || vaultItemTitle({ name: "", title: "", origin: row.origin }, preview), "login");
      taken.push(name);
      added.push({
        name,
        origin: row.origin,
        auth: { type: "login" },
        title: vaultItemTitle({ name, title: row.title, origin: row.origin }, preview),
        note: "",
        preview,
        allBots: true,
        botIds: [],
      });
      addedSecrets[name] = {
        fields: [
          ...(row.username.trim() ? [{ label: "Username", value: row.username, hidden: false }] : []),
          { label: "Password", value: row.password, hidden: true },
        ],
      };
    }
    changes = { items: [...current.items, ...added].sort(byName), secrets: { ...current.secrets, ...addedSecrets } };
    return changes;
  });
  state.update((value) => ({ ...value, ...changes }));
  return { added: rows.length, skipped: noneSkipped(), notSaved: [] };
}
