// Transcribed from rakazo apps/web/src/components/vault/VaultSettings.tsx (scope="account").
import { Picker, type PickedFile, signal, Text, View } from "nsh";
import { Button, MenuItem } from "nsh/base";
import { defineNamespace } from "../../api";
import { AppMenu } from "../../components/ui/AppMenu";
import { BotEmailAddresses } from "../../components/settings/BotEmailAddresses";
import { Icon } from "../../components/ui/Icon";
import { ListSearchInput } from "../../components/ui/ListSearchInput";
import { menuRowClass } from "../../components/ui/MenuRow";
import { MenuDivider } from "../../components/ui/MenuDivider";
import { FilterChip } from "../../components/ui/FilterChip";
import { VaultImportPage } from "../../components/settings/VaultImportPage";
import { VaultItemDetail } from "../../components/settings/VaultItemDetail";
import { VaultItemEditorPage } from "../../components/settings/VaultItemEditor";
import { VaultTile } from "../../components/settings/VaultTile";
import {
  type VaultCsv,
  type VaultImportResult,
  type VaultImportRow,
  noneSkipped,
  parseVaultCsv,
  sendVaultImport,
  VAULT_IMPORT_FILE_LIMIT,
} from "../../components/settings/vaultImport";
import {
  type BillingContact,
  type CardSecret,
  kindMany,
  kindOne,
  newHeading,
  newVaultItemName,
  originProblem,
  savedVaultItem,
  type VaultEditorInitial,
  type VaultEditorResult,
  type VaultItem,
  type VaultKind,
  type VaultRevealed,
  type VaultState,
  VAULT_KINDS,
  vaultBotsChoosable,
  vaultBotsNote,
  vaultItemSubtitle,
  vaultItemTitle,
  vaultKind,
  vaultOwnSpaceNote,
} from "../../components/settings/vaultModel";
import { isPending, reject } from "../../ops";
import { allSpaces } from "../../store";

/** Filters and search appear only once a vault holds enough to need them. */
const SEARCH_FROM = 8;

type Editing = { kind: VaultKind; mode: "new" | "edit"; initial?: VaultEditorInitial };
type Importing = { read: number; csv: VaultCsv };

const vault = defineNamespace<VaultState>("vault", { ownVault: false, items: [], secrets: {}, uses: {}, botEmails: [] });
const ownVault = vault.field("ownVault");
const items = vault.field("items");
const secrets = vault.field("secrets");
const uses = vault.field("uses");
const botEmails = vault.field("botEmails");

const filter = signal<VaultKind | "all">("all");
const search = signal("");
const opened = signal<string | null>(null);
const editing = signal<Editing | null>(null);
const importing = signal<Importing | null>(null);
const detailError = signal<string | null>(null);
// Counts file picks: only the last one's read is shown, whichever finishes first.
let reads = 0;

const byName = (a: VaultItem, b: VaultItem) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0);

// Saving, removing and importing change what bots may use: each waits for the server.
const putItem = (result: VaultEditorResult) => {
  const { origin, auth } = result.destination;
  // The server's rules on a destination: a site is HTTPS, without a path, credentials, query or fragment.
  if ((auth.type === "login" || auth.type === "bearer" || auth.type === "header" || auth.type === "basic") && originProblem(origin)) {
    return reject({ kind: "vault.save" }, "rejected");
  }
  return vault.run({
    kind: "vault.save",
    target: result.destination.name,
    mode: "pessimistic",
    fields: ["items", "secrets"],
    apply: (s) => {
      const { item, secret } = savedVaultItem(s.items, result, s.secrets);
      return {
        ...s,
        items: [...s.items.filter((other) => other.name !== item.name), item].sort(byName),
        secrets: secret ? { ...s.secrets, [item.name]: secret } : s.secrets,
      };
    },
  });
};
const dropItem = (name: string) =>
  vault.run({
    kind: "vault.remove",
    target: name,
    mode: "pessimistic",
    fields: ["items", "secrets", "uses"],
    apply: (s) => {
      const { [name]: _secret, ...otherSecrets } = s.secrets;
      const { [name]: _uses, ...otherUses } = s.uses;
      return { ...s, items: s.items.filter((item) => item.name !== name), secrets: otherSecrets, uses: otherUses };
    },
  });
/** The logins an import saves: each takes a free name from its title, and a title read from its site when it has none. */
const importLogins = (rows: VaultImportRow[]) =>
  vault.run<VaultImportResult>({
    kind: "vault.import",
    mode: "pessimistic",
    fields: ["items", "secrets"],
    result: { added: rows.length, skipped: noneSkipped(), notSaved: [] },
    apply: (s) => {
      const taken = s.items.map((item) => item.name);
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
      return { ...s, items: [...s.items, ...added].sort(byName), secrets: { ...s.secrets, ...addedSecrets } };
    },
  });

const busy = () => isPending({ kind: ["vault.save", "vault.remove", "vault.import"] });

/** Leaves the opened item. */
const closeItem = () => opened.set(null);

// Read on this device: the export file itself is never uploaded.
async function readExport() {
  let picked: PickedFile | undefined;
  try {
    [picked] = await Picker.pickFiles({ filters: [{ name: "CSV", extensions: ["csv"] }], maxSize: VAULT_IMPORT_FILE_LIMIT });
  } catch {
    return;
  }
  if (!picked) return;
  const read = ++reads;
  const tooLarge = picked.status === "tooLarge" || picked.size > VAULT_IMPORT_FILE_LIMIT;
  // A file that can't be read, such as one deleted since it was picked, says so.
  const text = tooLarge ? undefined : await picked.file?.text().catch(() => undefined);
  const csv: VaultCsv = text !== undefined ? parseVaultCsv(text) : { error: tooLarge ? "too_large" : "unreadable" };
  if (read === reads) importing.set({ read, csv });
}

async function importRows(rows: VaultImportRow[]) {
  return sendVaultImport(rows, (batch) => importLogins(batch));
}

async function reveal(name: string): Promise<VaultRevealed | null> {
  detailError.set(null);
  const shown = secrets()[name];
  if (!shown) {
    detailError.set("Could not show the credential");
    return null;
  }
  return shown;
}

async function remove(name: string) {
  if (busy()) return false;
  detailError.set(null);
  try {
    await dropItem(name);
  } catch {
    detailError.set("Could not remove the credential");
    return false;
  }
  closeItem();
  return true;
}

function startEdit(item: VaultItem, revealed?: VaultRevealed) {
  const auth = item.auth;
  if (!auth) return;
  const login = revealed && "fields" in revealed ? revealed : undefined;
  const card: CardSecret | undefined = revealed && "card" in revealed ? revealed.card : undefined;
  // The item stays opened underneath, so saving or going back returns to it.
  editing.set({
    kind: vaultKind(auth.type),
    mode: "edit",
    initial: {
      name: item.name,
      title: item.title,
      note: item.note,
      origin: item.origin,
      auth,
      ...(login ? { loginFields: login.fields.map((field) => ({ ...field })), otp: login.otp } : {}),
      ...(card ? { card } : {}),
      ...(item.preview?.contact ? { contact: item.preview.contact } : {}),
      ...(item.policy ? { policy: item.policy } : {}),
      ...(item.allBots !== undefined ? { access: { allBots: item.allBots, botIds: item.botIds ?? [] } } : {}),
      ...(item.alsoOn ? { alsoOn: item.alsoOn } : {}),
    },
  });
}

// A new item can be limited to chosen bots unless the saved ones show this server can't.
const newItem = (kind: VaultKind): Editing => ({
  kind,
  mode: "new",
  ...(vaultBotsChoosable(items()) ? { initial: { access: { allBots: true, botIds: [] } } } : {}),
});

const contacts = (): BillingContact[] =>
  items().flatMap((item) => (item.auth?.type === "contact" ? [{ name: item.name, title: item.title }] : []));
const counts = () => {
  const found = new Map<VaultKind, number>();
  for (const item of items()) if (item.auth) found.set(vaultKind(item.auth.type), (found.get(vaultKind(item.auth.type)) ?? 0) + 1);
  return found;
};
const kindsShown = () => VAULT_KINDS.filter((kind) => counts().has(kind));
const activeFilter = () => (filter() !== "all" && counts().has(filter() as VaultKind) ? filter() : "all");
const searching = () => items().length >= SEARCH_FROM;
const needle = () => (searching() ? search().trim().toLowerCase() : "");
const shown = () =>
  items().filter(
    (item) =>
      (activeFilter() === "all" || (item.auth && vaultKind(item.auth.type) === activeFilter())) &&
      (!needle() || [item.title, vaultItemSubtitle(item), item.origin, item.name].some((text) => text.toLowerCase().includes(needle()))),
  );
const openedItem = () => items().find((item) => item.name === opened());

// Bots are chosen in the Space they're in, and a Space with its own vault never uses the account's.
const noBots = () => ownVault();
const botsNote = () => vaultBotsNote({ ownVault: ownVault(), otherSpaces: !noBots() && allSpaces().length > 1 });
// Bots are offered once it's known this Space can use them, even in an editor already open.
const editingInitial = (): VaultEditorInitial | undefined => {
  const initial = editing()?.initial;
  return initial && { ...initial, access: noBots() ? undefined : initial.access, ...(initial.access ? { botsNote: botsNote() } : {}) };
};

function NewMenu() {
  return (
    <AppMenu
      align="end"
      trigger={
        <Button
          testID="vault-new"
          accessibilityLabel="New"
          disabled={busy()}
          class="min-h-8 flex-row items-center justify-center gap-1.5 rounded-full bg-primary px-3.5 py-1.5 active:bg-primary/80 disabled:opacity-40"
        >
          <Icon name="plus" size={14} tone="primary-foreground" />
          <Text class="text-sm font-medium text-primary-foreground">New</Text>
          <Icon name="chevron-down" size={14} tone="primary-foreground" />
        </Button>
      }
    >
      <>
        <Each of={VAULT_KINDS as VaultKind[]} key={(kind) => kind}>
          {(kind) => (
            <>
              <If when={kind() === "api_key"}>
                <MenuDivider />
              </If>
              <MenuItem testID={`vault-new-${kind()}`} onSelect={() => editing.set(newItem(kind()))} class={menuRowClass}>
                <VaultTile compact kind={kind()} title="" />
                <Text class="flex-1 text-sm text-popover-foreground">{kindOne[kind()]}</Text>
              </MenuItem>
            </>
          )}
        </Each>
        <MenuDivider />
        <MenuItem testID="vault-import" onSelect={() => void readExport()} class={menuRowClass}>
          <Icon name="file-up" size={16} tone="muted-foreground" />
          <Text class="flex-1 text-sm text-popover-foreground">Import CSV</Text>
        </MenuItem>
      </>
    </AppMenu>
  );
}

function VaultList() {
  return (
    <View class="gap-3" testID="vault">
      <View class="flex-row flex-wrap items-center gap-2">
        <If when={kindsShown().length > 1}>
          <View class="min-w-0 flex-row flex-wrap gap-1" accessibilityLabel="Show">
            <Each of={["all", ...kindsShown()] as (VaultKind | "all")[]} key={(kind) => kind}>
              {(kind) => (
                <FilterChip
                  variant="ghost"
                  testID={`vault-filter-${kind()}`}
                  label={kind() === "all" ? "All" : kindMany[kind() as VaultKind]}
                  count={kind() === "all" ? items().length : (counts().get(kind() as VaultKind) ?? 0)}
                  selected={activeFilter() === kind()}
                  onPress={() => filter.set(kind())}
                />
              )}
            </Each>
          </View>
        </If>
        <View class="flex-1" />
        <If when={searching()}>
          <View class="w-44">
            <ListSearchInput query={search()} onQueryChange={(query) => search.set(query)} label="Search Vault" placeholder="Search" />
          </View>
        </If>
        <NewMenu />
      </View>
      <If when={ownVault()}>
        <Text class="text-[13px] text-muted-foreground" testID="vault-own-space-note">
          {vaultOwnSpaceNote()}
        </Text>
      </If>
      <If
        when={shown().length > 0}
        else={
          <If when={needle() && items().length > 0}>
            <Text class="py-6 text-center text-[13px] text-muted-foreground">No matches</Text>
          </If>
        }
      >
        <View class="overflow-hidden rounded-xl bg-muted/50" testID="vault-card">
          <Each of={shown()} key={(item) => item.name}>
            {(item, index) => (
              <Button
                testID="vault-credential-row"
                accessibilityLabel={item().title}
                onPress={() => {
                  detailError.set(null);
                  opened.set(item().name);
                }}
                class={`w-full flex-row items-center gap-3 px-3.5 py-2.5 hover:bg-accent focus:bg-accent ${index() === 0 ? "" : "border-t border-border"}`}
              >
                <VaultTile kind={item().auth ? vaultKind(item().auth!.type) : null} title={item().title} origin={item().origin} />
                <View class="min-w-0 flex-1">
                  <Text class="truncate text-sm font-medium text-foreground">{item().title}</Text>
                  <If
                    when={item().auth}
                    else={
                      <Text class="truncate text-[13px] text-destructive">
                        These saved settings can't be read. Remove it and add it again.
                      </Text>
                    }
                  >
                    <If when={vaultItemSubtitle(item())}>
                      {(line) => (
                        <Text
                          class={`truncate text-[13px] text-muted-foreground ${item().auth && vaultKind(item().auth!.type) === "variable" ? "font-mono" : ""}`}
                        >
                          {line()}
                        </Text>
                      )}
                    </If>
                  </If>
                </View>
                <Icon name="chevron-right" size={16} tone="muted-foreground" />
              </Button>
            )}
          </Each>
        </View>
      </If>
      <BotEmailAddresses emails={botEmails()} />
    </View>
  );
}

/** The items in the account's vault (rakazo `VaultSettings`, `scope="account"`). */
export function VaultSettings() {
  return (
    // An item or form takes the list's place in this panel instead of opening a dialog over Settings.
    <If
      when={editing()}
      else={
        <If
          when={importing()}
          else={
            <If when={openedItem()} else={<VaultList />}>
              {(item) => (
                <View testID="vault">
                  <VaultItemDetail
                    ownVault={ownVault()}
                    item={item()}
                    contactTitles={Object.fromEntries(contacts().map((contact) => [contact.name, contact.title]))}
                    uses={uses()[item().name] ?? []}
                    busy={busy()}
                    error={detailError()}
                    onClose={closeItem}
                    onReveal={() => reveal(item().name)}
                    onEdit={(revealed) => startEdit(item(), revealed)}
                    onRemove={() => remove(item().name)}
                  />
                </View>
              )}
            </If>
          }
        >
          {(current) => (
            <View testID="vault">
              <VaultImportPage
                csv={current().csv}
                saved={items()}
                onImport={importRows}
                failureText={() => "Could not import\nSome logins may have been saved. Importing the file again skips them."}
                onBack={() => {
                  reads += 1;
                  importing.set(null);
                }}
              />
            </View>
          )}
        </If>
      }
    >
      {(current) => (
        <View testID="vault">
          <VaultItemEditorPage
            kind={current().kind}
            mode={current().mode}
            heading={current().mode === "edit" ? (current().initial?.title ?? kindOne[current().kind]) : newHeading[current().kind]}
            initial={editingInitial()}
            contacts={contacts()}
            onBack={() => editing.set(null)}
            onSave={putItem}
            failureText={() => "Could not save the credential"}
          />
        </View>
      )}
    </If>
  );
}
