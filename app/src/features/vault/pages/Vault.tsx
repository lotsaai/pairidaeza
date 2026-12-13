import { cleanup, effect, Picker, type PickedFile, resource, signal, Text, View } from "nsh";
import { Button, MenuItem } from "nsh/base";
import type { VaultItem, VaultRevealed } from "pairidaeza/native";
import { AppMenu } from "../../../components/AppMenu";
import { FilterChip } from "../../../components/FilterChip";
import { Icon } from "../../../components/Icon";
import { ListSearchInput } from "../../../components/ListSearchInput";
import { MenuDivider } from "../../../components/MenuDivider";
import { menuRowClass } from "../../../components/MenuRow";
import { Notice } from "../../../components/Notice";
import { SectionHeading } from "../../../components/SectionHeading";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { errorText } from "../../../lib/requests";
import { setSettingsBusy } from "../../settings";
import { VaultImportPage } from "../components/VaultImportPage";
import { VaultItemDetail } from "../components/VaultItemDetail";
import { VaultItemEditorPage } from "../components/VaultItemEditor";
import { VaultTile } from "../components/VaultTile";
import { importLogins, putItem, readItems, removeItem, revealItem } from "../state";
import { parseVaultCsv, sendVaultImport, VAULT_IMPORT_FILE_LIMIT, type VaultCsv, type VaultImportRow } from "../vaultImport";
import {
  type BillingContact,
  kindMany,
  kindOne,
  newHeading,
  VAULT_KINDS,
  vaultBotsChoosable,
  type VaultEditorInitial,
  type VaultEditorResult,
  vaultItemSubtitle,
  type VaultKind,
  vaultKind,
} from "../vaultModel";

/** Filters and search appear only once a vault holds enough to need them. */
const SEARCH_FROM = 8;

/** Lowercasing can create new composable sequences, so normalize again afterward (VaultSettings.tsx:57-60). */
const vaultSearchKey = (value: string) => value.normalize("NFC").toLowerCase().normalize("NFC");

type Editing = { kind: VaultKind; mode: "new" | "edit"; initial?: VaultEditorInitial };
type Importing = { read: number; csv: VaultCsv };

/** The items in the account's vault, whose bots are chosen across every Space that uses it, or a space's own with `spaceId` (rakazo
 * `VaultSettings`, scope "account" or "space"). Embedded, its busy state goes to `onBusyChange` instead of settings. */
export function VaultSettings(props: { spaceId?: string; onBusyChange?: (busy: boolean) => void } = {}) {
  const list = resource(({ signal: abort }) => readItems(props.spaceId, abort));
  const items = () => list() ?? [];
  const filter = signal<VaultKind | "all">("all");
  const search = signal("");
  const opened = signal<string | null>(null);
  const editing = signal<Editing | null>(null);
  const importing = signal<Importing | null>(null);
  const busy = signal(false);
  // The list could not be read again after a change, so it may be out of date.
  const rereadFailed = signal(false);
  // Counts file picks: only the last one's read is shown, whichever finishes first.
  let reads = 0;
  // A reveal whose item closed while it waited is dropped.
  let revealAttempt = 0;

  // Saving keeps settings open on this page until it ends (VaultSettings.tsx:105-108).
  const reportBusy = props.onBusyChange ?? setSettingsBusy;
  effect(() => reportBusy(busy()));
  cleanup(() => reportBusy(false));

  async function refresh(): Promise<boolean> {
    try {
      list.mutate(await readItems(props.spaceId));
      return true;
    } catch {
      return false;
    }
  }

  async function save(result: VaultEditorResult) {
    busy.set(true);
    let saved: VaultItem;
    try {
      saved = await putItem(props.spaceId, result);
    } finally {
      busy.set(false);
    }
    const fresh = await refresh();
    rereadFailed.set(!fresh);
    // Which bots may use it is shown as saved even when the list can't be read again, so it never reads as blocked once bots can use it.
    if (!fresh && (result.policy || result.allBots !== undefined))
      list.mutate([...items().filter((row) => row.name !== saved.name), saved]);
  }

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
    busy.set(true);
    try {
      return await sendVaultImport(rows, (batch) => importLogins(props.spaceId, batch));
    } finally {
      busy.set(false);
      await refresh();
    }
  }

  async function reveal(name: string): Promise<VaultRevealed | null> {
    const attempt = revealAttempt;
    try {
      const shown = await revealItem(props.spaceId, name);
      return attempt === revealAttempt ? shown : null;
    } catch (error) {
      if (attempt === revealAttempt) toast(errorText(error, "Could not show the credential"));
      return null;
    }
  }

  /** Leaves the opened item; a reveal still waiting for it is dropped. */
  function closeItem() {
    revealAttempt += 1;
    opened.set(null);
  }

  async function remove(name: string) {
    if (busy()) return false;
    busy.set(true);
    try {
      await removeItem(props.spaceId, name);
    } catch (error) {
      toast(errorText(error, "Could not remove the credential"));
      return false;
    } finally {
      busy.set(false);
    }
    closeItem();
    if (!(await refresh())) {
      list.mutate(items().filter((row) => row.name !== name));
      rereadFailed.set(true);
    }
    return true;
  }

  function startEdit(item: VaultItem, revealed?: VaultRevealed) {
    const auth = item.auth;
    if (!auth) return;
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
        ...(revealed && "fields" in revealed
          ? { loginFields: revealed.fields.map((field) => ({ ...field })), otp: revealed.otp ?? undefined }
          : {}),
        ...(revealed && "card" in revealed ? { card: revealed.card } : {}),
        ...(item.preview?.contact ? { contact: item.preview.contact } : {}),
        policy: item.policy,
        access: { allBots: item.allBots, botIds: item.botIds },
        ...(item.alsoOn ? { alsoOn: item.alsoOn } : {}),
      },
    });
  }

  // A new item can be limited to chosen bots unless the saved ones show this server can't.
  const newItem = (kind: VaultKind): Editing => ({
    kind,
    mode: "new",
    ...(vaultBotsChoosable(list()) ? { initial: { access: { allBots: true, botIds: [] } } } : {}),
  });

  const contacts = (): BillingContact[] =>
    items().flatMap((item) => (item.auth?.type === "contact" ? [{ name: item.name, title: item.title }] : []));
  const counts = () => {
    const found = new Map<VaultKind, number>();
    for (const item of items()) if (item.auth) found.set(vaultKind(item.auth.type), (found.get(vaultKind(item.auth.type)) ?? 0) + 1);
    return found;
  };
  const kindsShown = () => VAULT_KINDS.filter((kind) => counts().has(kind));
  const activeFilter = () => {
    const current = filter();
    return current !== "all" && counts().has(current) ? current : "all";
  };
  const searching = () => items().length >= SEARCH_FROM;
  const needle = () => (searching() ? vaultSearchKey(search().trim()) : "");
  const shown = () =>
    items().filter(
      (item) =>
        (activeFilter() === "all" || (item.auth && vaultKind(item.auth.type) === activeFilter())) &&
        (!needle() ||
          [item.title, vaultItemSubtitle(item), item.origin, item.name].some((text) => vaultSearchKey(text).includes(needle()))),
    );
  const openedItem = () => items().find((item) => item.name === opened());
  const itemKind = (item: VaultItem) => (item.auth ? vaultKind(item.auth.type) : null);
  // A review plans against the Vault as read, so it waits for a good read.
  const listRead = () => list() !== undefined && list.error() === undefined;

  function NewMenu() {
    return (
      <AppMenu align="end" trigger={<TextButton testID="vault-new" label="New" icon="plus" variant="secondary" disabled={busy()} />}>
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
          <MenuItem testID="vault-import" disabled={!listRead()} onSelect={() => void readExport()} class={menuRowClass}>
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
        <View class="flex-row items-center justify-between gap-3">
          <SectionHeading variant="heading">Items</SectionHeading>
          <NewMenu />
        </View>
        <If when={kindsShown().length > 1 || searching()}>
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
          </View>
        </If>
        <If when={list.error() !== undefined || rereadFailed()}>
          <Notice>Could not load credentials.</Notice>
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
                  onPress={() => opened.set(item().name)}
                  class={`w-full flex-row items-center gap-3 px-3.5 py-2.5 hover:bg-accent focus:bg-accent ${index() === 0 ? "" : "border-t border-border"}`}
                >
                  <VaultTile kind={itemKind(item())} title={item().title} origin={item().origin} />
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
                          <Text class={`truncate text-[13px] text-muted-foreground ${itemKind(item()) === "variable" ? "font-mono" : ""}`}>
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
      </View>
    );
  }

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
                    item={item()}
                    contactTitles={Object.fromEntries(contacts().map((contact) => [contact.name, contact.title]))}
                    busy={busy()}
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
                failureText={(error) =>
                  // On two lines: joining the two would need punctuation each language writes its way.
                  `${errorText(error, "Could not import")}\nSome logins may have been saved. Importing the file again skips them.`
                }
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
            initial={current().initial}
            contacts={contacts()}
            onBack={() => editing.set(null)}
            onSave={save}
            failureText={(error) => errorText(error, "Could not save the credential")}
          />
        </View>
      )}
    </If>
  );
}
