import { Text, View } from "nsh";
import { IconButton } from "../../../components/ui/IconButton";
import { ConnectionFooter } from "./ConnectionFooter";
import { ConnectionPanel } from "./ConnectionPanel";
import { closeConnection, connected, selectedConnectionName, selectedProviderName } from "./state";

/** The new connection's form, framed under the list it was opened from (ModelSettingsOverlay.tsx:325). */
export function PanelFrame() {
  return (
    <View class="mt-3 rounded-xl border border-border px-4 py-4" testID="model-connection">
      <View class="mb-3 flex-row items-center justify-between gap-3">
        <Text role="header" class="min-w-0 shrink truncate text-base font-medium text-foreground" testID="model-connection-title">
          {connected() ? selectedConnectionName() : `Connect ${selectedProviderName()}`}
        </Text>
        <View class="-me-1.5 shrink-0">
          <IconButton small icon="x" label="Close" onPress={() => closeConnection()} />
        </View>
      </View>
      <ConnectionPanel />
      <ConnectionFooter />
    </View>
  );
}
