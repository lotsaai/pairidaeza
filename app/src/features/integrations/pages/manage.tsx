// "Your apps": connected apps, installed plugins, MCP servers, and custom tool sources.
import { View } from "nsh";
import { FailureNote } from "../../../components/FailureNote";
import { TextButton } from "../../../components/TextButton";
import type { ToolSource as Source } from "pairidaeza/native";
import { apps, connectorPlugins, isConnected, needsSignIn, removeSource, servers, signInPlugin, sources } from "../catalog";
import { AppTile, Cell, confirmRemove, ConnectionStatus, Grid, Row } from "../components/parts";
import { go } from "../route";

const kindLabel = { api: "OpenAPI", graphql: "GraphQL", mcp: "MCP" } as const;

function SourceRow(props: { source: Source }) {
  return (
    <View>
      <Row name={props.source.name} detail={`${kindLabel[props.source.kind]} ${props.source.url}`}>
        <TextButton
          variant="secondary"
          label="Remove"
          busyLabel="Removing…"
          op={{ kind: "source.remove", target: props.source.id }}
          accessibilityLabel={`Remove ${props.source.name}`}
          onPress={() => void confirmRemove(props.source.name).then((yes) => yes && void removeSource(props.source.id))}
        />
      </Row>
      <FailureNote kind="source.remove" target={props.source.id} class="px-2.5" />
    </View>
  );
}

export function Manage() {
  return (
    <Grid>
      <Each of={apps().filter((a) => isConnected(a.id))} key={(a) => a.id}>
        {(app) => (
          <Cell>
            <AppTile app={app()} />
          </Cell>
        )}
      </Each>
      <Each of={connectorPlugins()} key={(p) => p.source}>
        {(plugin) => (
          <Cell>
            <View>
              <Row
                name={plugin().displayName}
                detail={plugin().servers.length === 1 ? "1 connector" : `${plugin().servers.length} connectors`}
                status={<ConnectionStatus state={needsSignIn(plugin()) ? "needs-sign-in" : "connected"} />}
                openLabel={`Open ${plugin().displayName}`}
                onOpen={() => go({ name: "plugin", source: plugin().source })}
              >
                <If when={needsSignIn(plugin())}>
                  <TextButton
                    variant="secondary"
                    label="Sign in"
                    busyLabel="Signing in…"
                    op={{ kind: "plugin.signIn", target: plugin().source }}
                    accessibilityLabel={`Sign in ${plugin().displayName}`}
                    onPress={() =>
                      void signInPlugin(
                        plugin().source,
                        plugin().servers.map((s) => s.name),
                      )
                    }
                  />
                </If>
              </Row>
              <FailureNote kind="plugin.signIn" target={plugin().source} class="px-2.5" />
            </View>
          </Cell>
        )}
      </Each>
      <Each of={servers()} key={(s) => s.id}>
        {(server) => (
          <Cell>
            <Row name={server().name} status={<ConnectionStatus state="connected" />} />
          </Cell>
        )}
      </Each>
      <Each of={sources()} key={(s) => s.id}>
        {(source) => (
          <Cell>
            <SourceRow source={source()} />
          </Cell>
        )}
      </Each>
    </Grid>
  );
}
