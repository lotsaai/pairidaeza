// "Your apps": connected apps, installed plugins, MCP servers, and custom tool sources.
import { signal, View } from "nsh";
import { FailureNote } from "../../../components/FailureNote";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import type { ToolSource as Source } from "pairidaeza/native";
import { apps, connectorPlugins, isConnected, needsSignIn, removeSource, servers, signInPlugin, sources } from "../catalog";
import { AppTile, Cell, confirmRemove, ConnectionStatus, Grid, Row } from "../components/parts";
import { go } from "../route";

const kindLabel = { api: "OpenAPI", graphql: "GraphQL", mcp: "MCP" } as const;

function SourceRow(props: { source: Source }) {
  const loading = signal(false);
  const error = signal<string | null>(null);
  const remove = async () => {
    if (loading()) return;
    loading.set(true);
    error.set(null);
    try {
      await removeSource(props.source.id);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      loading.set(false);
    }
  };
  return (
    <View>
      <Row name={props.source.name} detail={`${kindLabel[props.source.kind]} ${props.source.url}`}>
        <TextButton
          variant="secondary"
          label="Remove"
          busyLabel="Removing…"
          loading={loading()}
          accessibilityLabel={`Remove ${props.source.name}`}
          onPress={() => void confirmRemove(props.source.name).then((yes) => yes && void remove())}
        />
      </Row>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void remove()} class="px-2.5" />
    </View>
  );
}

export function Manage() {
  const signingIn = signal<string | null>(null);
  const error = signal<string | null>(null);
  let retry: () => void = () => {};
  const signIn = async (source: string, servers: string[]) => {
    if (signingIn()) return;
    signingIn.set(source);
    error.set(null);
    retry = () => void signIn(source, servers);
    try {
      await signInPlugin(source, servers);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      signingIn.set(null);
    }
  };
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
                    loading={signingIn() === plugin().source}
                    disabled={!!signingIn()}
                    accessibilityLabel={`Sign in ${plugin().displayName}`}
                    onPress={() =>
                      void signIn(
                        plugin().source,
                        plugin().servers.map((s) => s.name),
                      )
                    }
                  />
                </If>
              </Row>
            </View>
          </Cell>
        )}
      </Each>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => retry()} class="px-2.5" />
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
