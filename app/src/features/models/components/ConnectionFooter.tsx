import { View } from "nsh";
import { TextButton } from "../../../components/TextButton";
import { ConnectionNameField } from "./ConnectionNameField";
import { busy, confirmDisconnect, connected, credential, pendingKind } from "../state";

/** Always the last thing on a connection's page: Disconnect alone at the start, rename at the end (ModelSettingsOverlay.tsx:218-237). */
export function ConnectionFooter() {
  return (
    <If when={connected() ? credential() : undefined}>
      {(entry) => (
        <View class="mt-8 flex-row flex-wrap items-center gap-2 border-t border-border pt-4">
          <TextButton
            variant="destructive-secondary"
            icon="unplug"
            label="Disconnect"
            busyLabel="Disconnecting…"
            loading={pendingKind() === "disconnect"}
            disabled={busy()}
            onPress={() => void confirmDisconnect()}
          />
          <View class="ms-auto min-w-0 flex-row flex-wrap items-center justify-end gap-2">
            <Each of={[entry().id]} key={(id) => id}>
              {() => <ConnectionNameField credential={entry()} disabled={busy()} />}
            </Each>
          </View>
        </View>
      )}
    </If>
  );
}
