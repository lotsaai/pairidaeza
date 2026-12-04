import { Clipboard, signal, Text, View } from "nsh";
import { ConfirmDialog } from "../../../components/ConfirmDialog";
import { Field } from "../../../components/Field";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { needsServer } from "../../../components/needsServer";
import { formatRelativeTime } from "../../../lib/relativeTime";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsNodeRow } from "../../../components/SettingsNodeRow";
import { TextButton } from "../../../components/TextButton";

/** The characters a key's name takes (rakazo's `API_KEY_NAME_LIMIT`, packages/contracts/src/bot-access/bot-access.ts:6). */
const API_KEY_NAME_LIMIT = 64;

const usedText = (lastUsedAt: string | null) => (lastUsedAt ? `Used ${formatRelativeTime(lastUsedAt)}` : "Never used");

interface ApiKey {
  id: string;
  name: string;
  /** The key's first characters, all the server shows once it is made. */
  start: string;
  lastUsedAt: string | null;
}

/** The account's keys. The server holds them; this build has none to read, so the list starts empty. */
const keys = signal<ApiKey[]>([]);
/** The name being typed, or null while the form is closed. */
const naming = signal<string | null>(null);
/** The key just made, shown once: the server keeps a hash. */
const created = signal<string | null>(null);
const deleting = signal<ApiKey | null>(null);

/** The new key, shown only now: the server keeps a hash. */
function NewKey(props: { created: string }) {
  const copied = signal(false);
  const copy = () => {
    void Clipboard.writeText(props.created);
    copied.set(true);
    setTimeout(() => copied.set(false), 1500);
  };
  return (
    <View class="mt-2 gap-1">
      <View class="flex-row items-center gap-1 rounded-lg bg-muted py-0.5 pr-0.5 pl-2.5">
        <Text class="min-w-0 flex-1 font-mono text-xs text-foreground/75">{props.created}</Text>
        <IconButton small icon={copied() ? "check" : "copy"} label={copied() ? "Copied" : "Copy key"} onPress={copy} />
      </View>
      <Text class="text-[13px] text-muted-foreground">Copy it now. It won't be shown again.</Text>
    </View>
  );
}

/** Keys that let scripts and other agents use this account's bots. They belong to the person (rakazo's `ApiKeysSettings`). */
export function ApiKeysSettings() {
  return (
    <SettingsGroup title="API keys">
      <>
        <SettingsNodeRow
          first
          label={<Text class="text-foreground">Use your bots from scripts and other agents</Text>}
          control={
            <If when={naming() === null}>
              <TextButton
                label="Create key"
                variant="secondary"
                onPress={() => {
                  created.set(null);
                  naming.set("");
                }}
              />
            </If>
          }
        >
          <>
            <If when={naming() !== null}>
              <View class="mt-2 gap-4">
                <Field label="Key name">
                  <Input
                    value={naming() ?? ""}
                    maxLength={API_KEY_NAME_LIMIT}
                    autoFocus
                    onChange={({ value }) => naming.set(value)}
                    onSubmit={() => {
                      if (naming()?.trim()) needsServer("Create key");
                    }}
                  />
                </Field>
                <View class="flex-row items-center gap-2">
                  <View class={naming()?.trim() ? "" : "opacity-40"}>
                    <TextButton label="Create" variant="primary" disabled={!naming()?.trim()} onPress={() => needsServer("Create key")} />
                  </View>
                  <TextButton label="Cancel" variant="ghost" onPress={() => naming.set(null)} />
                </View>
              </View>
            </If>
            <If when={created()}>{(key) => <NewKey created={key()} />}</If>
          </>
        </SettingsNodeRow>
        <Each of={keys()} key={(key) => key.id}>
          {(key) => (
            <SettingsNodeRow
              label={
                <View class="min-w-0 flex-row items-baseline gap-2">
                  <Text class="truncate min-w-0 shrink text-foreground">{key().name}</Text>
                  <Text class="shrink-0 font-mono text-[13px] text-muted-foreground">{`${key().start}…`}</Text>
                  <Text class="shrink-0 text-[13px] text-muted-foreground">{usedText(key().lastUsedAt)}</Text>
                </View>
              }
              control={<IconButton destructive icon="trash" label={`Delete ${key().name}`} onPress={() => deleting.set(key())} />}
            />
          )}
        </Each>
        <If when={deleting()}>
          {(key) => (
            <ConfirmDialog
              onCancel={() => deleting.set(null)}
              title={`Delete "${key().name}"?`}
              description="Anything using this key stops working."
              confirmLabel="Delete"
              onConfirm={() => {
                keys.update((all) => all.filter((k) => k.id !== key().id));
                deleting.set(null);
              }}
            />
          )}
        </If>
      </>
    </SettingsGroup>
  );
}
