import { resource, signal, Text, View } from "nsh";
import { AccountDecoder, type ApiKey, type CreatedApiKey } from "pairidaeza/native";
import { ConfirmDialog } from "../../../components/ConfirmDialog";
import { Field } from "../../../components/Field";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsNodeRow } from "../../../components/SettingsNodeRow";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { useCopyText } from "../../../components/useCopyText";
import { formatRelativeTime } from "../../../lib/relativeTime";
import { answer, errorText } from "../../../lib/requests";

/** The characters a key's name takes (rakazo's `API_KEY_NAME_LIMIT`, packages/contracts/src/bot-access/bot-access.ts:6). */
const API_KEY_NAME_LIMIT = 64;

const usedText = (lastUsedAt?: string | null) => (lastUsedAt ? `Used ${formatRelativeTime(lastUsedAt)}` : "Never used");

/** The new key, shown only now: the server keeps a hash (rakazo ApiKeysSettings.tsx:154-180). */
function NewKey(props: { created: CreatedApiKey }) {
  const { copied, copy } = useCopyText();
  return (
    <View class="mt-2 gap-1" testID="api-key-created">
      <View class="flex-row items-center gap-1 rounded-lg bg-muted py-0.5 pr-0.5 pl-2.5">
        <Text class="min-w-0 flex-1 font-mono text-xs text-foreground/75">{props.created.key}</Text>
        <IconButton
          small
          icon={copied() ? "check" : "copy"}
          label={copied() ? "Copied" : "Copy key"}
          onPress={() => void copy(props.created.key)}
        />
      </View>
      <Text class="text-[13px] text-muted-foreground">Copy it now. It won't be shown again.</Text>
    </View>
  );
}

/** Keys that let scripts and other agents use this account's bots. They belong to the person (rakazo's `ApiKeysSettings`,
 * apps/web/src/components/settings/ApiKeysSettings.tsx:18-151). */
export function ApiKeysSettings() {
  const keys = resource(async ({ signal: abort }) => AccountDecoder.apiKeys(await answer("/api/v1/me/api-keys", "GET", undefined, abort)));
  /** The name being typed, or null while the form is closed. */
  const naming = signal<string | null>(null);
  const created = signal<CreatedApiKey | null>(null);
  const creating = signal(false);
  const deleting = signal<ApiKey | null>(null);
  const revoking = signal(false);
  const revokeError = signal<string | null>(null);

  async function create() {
    const name = naming()?.trim();
    if (!name || creating()) return;
    creating.set(true);
    try {
      const key = AccountDecoder.createdApiKey(await answer("/api/v1/me/api-keys", "POST", { name }));
      naming.set(null);
      created.set(key);
      keys.refetch();
    } catch (error) {
      toast(errorText(error, "Could not continue"));
    } finally {
      creating.set(false);
    }
  }

  async function revoke(key: ApiKey) {
    revoking.set(true);
    revokeError.set(null);
    try {
      await answer(`/api/v1/me/api-keys/${encodeURIComponent(key.id)}`, "DELETE");
      deleting.set(null);
      keys.refetch();
    } catch (error) {
      revokeError.set(errorText(error, "Could not continue"));
    } finally {
      revoking.set(false);
    }
  }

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
                    accessibilityLabel="Key name"
                    value={naming() ?? ""}
                    maxLength={API_KEY_NAME_LIMIT}
                    autoFocus
                    onChange={({ value }) => naming.set(value)}
                    onSubmit={() => void create()}
                  />
                </Field>
                <View class="flex-row items-center justify-end gap-2">
                  <TextButton label="Cancel" variant="ghost" onPress={() => naming.set(null)} />
                  <TextButton label="Create" variant="primary" disabled={creating() || !naming()?.trim()} onPress={() => void create()} />
                </View>
              </View>
            </If>
            <If when={created()}>{(key) => <NewKey created={key()} />}</If>
          </>
        </SettingsNodeRow>
        <Each of={keys() ?? []} key={(key) => key.id}>
          {(key) => (
            <SettingsNodeRow
              label={
                <View class="min-w-0 flex-row items-baseline gap-2">
                  <Text class="min-w-0 shrink truncate text-foreground">{key().name}</Text>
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
              onCancel={() => {
                deleting.set(null);
                revokeError.set(null);
              }}
              title={`Delete "${key().name}"?`}
              description="Anything using this key stops working."
              error={revokeError()}
              busy={revoking()}
              confirmLabel={revoking() ? "Deleting…" : "Delete"}
              onConfirm={() => void revoke(key())}
            />
          )}
        </If>
      </>
    </SettingsGroup>
  );
}
