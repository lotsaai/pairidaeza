import { Text } from "nsh";
import { needsServer } from "./needsServer";
import { SettingsNodeRow } from "./SettingsNodeRow";
import { TextButton } from "../ui/TextButton";

/** Export and import of the account's data, and the agent import (rakazo's `AccountDataSettings`). Both need the server. */
export function AccountDataSettings() {
  return (
    <>
      <SettingsNodeRow
        first
        label={<Text class="text-foreground">Your data</Text>}
        control={
          <>
            <TextButton label="Export" accessibilityLabel="Export data" variant="secondary" onPress={() => needsServer("Export data")} />
            <TextButton label="Import" accessibilityLabel="Import data" variant="secondary" onPress={() => needsServer("Import data")} />
          </>
        }
      />
      <SettingsNodeRow
        label={<Text class="text-foreground">Agent from another app</Text>}
        control={
          <TextButton
            label="Import"
            accessibilityLabel="Import an agent"
            variant="secondary"
            onPress={() => needsServer("Import an agent")}
          />
        }
      />
    </>
  );
}
