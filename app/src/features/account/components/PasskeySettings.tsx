import { signal, Text, View } from "nsh";
import { ConfirmDialog } from "../../../components/ConfirmDialog";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { needsServer } from "../../../components/needsServer";
import { formatRelativeTime } from "../../../lib/relativeTime";
import { SettingsNodeRow } from "../../../components/SettingsNodeRow";
import { TextButton } from "../../../components/TextButton";

interface Passkey {
  id: string;
  name: string | null;
  createdAt: string;
}

/** The account's passkeys. The sign-in provider holds them; this build has none to read, so the list starts empty. */
const passkeys = signal<Passkey[]>([]);
const renaming = signal<{ id: string; name: string } | null>(null);
const deleting = signal<Passkey | null>(null);

const passkeyLabel = (passkey: Passkey) => passkey.name?.trim() || "Passkey";

function rename() {
  const edit = renaming();
  const name = edit?.name.trim();
  if (!edit || !name) return;
  needsServer("Rename passkey");
}

/** The account's passkeys (rakazo's `PasskeySettings`). */
export function PasskeySettings(props: { first?: boolean }) {
  return (
    <>
      <SettingsNodeRow
        first={props.first}
        label={<Text class="text-foreground">Passkeys</Text>}
        control={<TextButton label="Add passkey" variant="secondary" onPress={() => needsServer("Add passkey")} />}
      />
      <Each of={passkeys()} key={(passkey) => passkey.id}>
        {(passkey) => (
          <View class="min-h-15 flex-row items-center gap-2 border-t border-border px-4 py-3">
            <If
              when={renaming()?.id === passkey().id}
              else={
                <>
                  <View class="min-w-0 flex-1 flex-row items-baseline gap-2">
                    <Text class="truncate min-w-0 shrink text-foreground">{passkeyLabel(passkey())}</Text>
                    <Text class="shrink-0 text-[13px] text-muted-foreground">{formatRelativeTime(passkey().createdAt)}</Text>
                  </View>
                  <IconButton icon="pencil" label="Rename" onPress={() => renaming.set({ id: passkey().id, name: passkey().name ?? "" })} />
                  <IconButton destructive icon="trash" label="Delete" onPress={() => deleting.set(passkey())} />
                </>
              }
            >
              <View
                class="flex-1 flex-row items-center gap-2"
                captureKeys={["escape"]}
                onKeyDown={(event) => event.key === "Escape" && renaming.set(null)}
              >
                <Input
                  accessibilityLabel="Rename"
                  value={renaming()?.name ?? ""}
                  maxLength={100}
                  autoFocus
                  class="flex-1"
                  onChange={({ value }) => renaming.set({ id: passkey().id, name: value })}
                  onSubmit={rename}
                />
                <TextButton label="Save" variant="primary" disabled={!renaming()?.name.trim()} onPress={rename} />
                <TextButton label="Cancel" variant="ghost" onPress={() => renaming.set(null)} />
              </View>
            </If>
          </View>
        )}
      </Each>
      <If when={deleting()}>
        {(passkey) => (
          <ConfirmDialog
            onCancel={() => deleting.set(null)}
            title={`Delete "${passkeyLabel(passkey())}"?`}
            description="This can't be undone."
            confirmLabel="Delete"
            onConfirm={() => {
              deleting.set(null);
              needsServer("Delete passkey");
            }}
          />
        )}
      </If>
    </>
  );
}
