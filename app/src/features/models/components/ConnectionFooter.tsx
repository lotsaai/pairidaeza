import { View } from "nsh";
import { TextButton } from "../../../components/TextButton";
import { ConnectionNameField } from "./ConnectionNameField";
import { busy, confirmDisconnect, connected, credential, pendingKind } from "../state";

/** Always the last thing on a connection's page: rename and disconnect (ModelSettingsOverlay.tsx:213). */
export function ConnectionFooter() {
  return (
    <If when={connected() ? credential() : undefined}>
      {(entry) => (
        <View class="mt-8 flex-row flex-wrap items-center gap-2 border-t border-border pt-4">
          <Each of={[entry().id]} key={(id) => id}>
            {() => <ConnectionNameField credential={entry()} disabled={busy()} />}
          </Each>
          <TextButton
            variant="danger"
            label="Disconnect"
            busyLabel="Disconnecting…"
            loading={pendingKind() === "disconnect"}
            disabled={busy()}
            onPress={() => void confirmDisconnect()}
          />
        </View>
      )}
    </If>
  );
}
