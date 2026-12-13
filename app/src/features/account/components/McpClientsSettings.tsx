import { resource, signal, Text } from "nsh";
import { AccountDecoder } from "pairidaeza/native";
import { ConfirmDialog } from "../../../components/ConfirmDialog";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsNodeRow } from "../../../components/SettingsNodeRow";
import { TextButton } from "../../../components/TextButton";
import { answer } from "../../../lib/requests";

/** The MCP clients that act for the person, each with Disconnect; hidden while there are none (rakazo's `McpClientsSettings`,
 * apps/web/src/components/settings/McpClientsSettings.tsx:10-66). */
export function McpClientsSettings() {
  const clients = resource(async ({ signal: abort }) =>
    AccountDecoder.mcpClients(await answer("/api/v1/me/mcp-clients", "GET", undefined, abort)),
  );
  const selected = signal<{ id: string; label: string } | null>(null);
  const disconnecting = signal(false);
  const failed = signal(false);

  async function disconnect(id: string) {
    disconnecting.set(true);
    failed.set(false);
    try {
      await answer(`/api/v1/me/mcp-clients/${encodeURIComponent(id)}`, "DELETE");
      selected.set(null);
      clients.refetch();
    } catch {
      failed.set(true);
    } finally {
      disconnecting.set(false);
    }
  }

  return (
    <If when={(clients() ?? []).length > 0 || selected()}>
      <SettingsGroup title="MCP clients">
        <>
          <Each of={clients() ?? []} key={(client) => client.id}>
            {(client, index) => {
              const name = () => client().label ?? "MCP client";
              return (
                <SettingsNodeRow
                  first={index() === 0}
                  label={<Text class="text-foreground">{name()}</Text>}
                  control={
                    <TextButton
                      label="Disconnect"
                      variant="secondary"
                      accessibilityLabel={`Disconnect ${name()}`}
                      onPress={() => selected.set({ id: client().id, label: name() })}
                    />
                  }
                />
              );
            }}
          </Each>
          <If when={selected()}>
            {(client) => (
              <ConfirmDialog
                title={`Disconnect ${client().label}?`}
                onCancel={() => {
                  failed.set(false);
                  selected.set(null);
                }}
                busy={disconnecting()}
                error={failed() ? "Could not disconnect" : null}
                confirmLabel="Disconnect"
                onConfirm={() => void disconnect(client().id)}
              />
            )}
          </If>
        </>
      </SettingsGroup>
    </If>
  );
}
