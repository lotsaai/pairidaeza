import { type JSX, resource, Text, UrlScheme, View } from "nsh";
import { type Bootstrap, Decode } from "pairidaeza/native";
import { Spinner } from "../../components/Spinner";
import { TextButton } from "../../components/TextButton";
import { finishSignIn, loadSessionToken, RequestError, send, sessionUser } from "../../lib/auth";
import { loadSidebarCollapsed, type RouteDefs, useRouteDefs } from "./nav";
import { Shell } from "./Shell";

async function loadBootstrap(abort: AbortSignal): Promise<Bootstrap | null> {
  if (!(await loadSessionToken())) return null;
  const response = await send("/api/v1/data/bootstrap", "GET", undefined, abort);
  if (response.status === 401) return null;
  if (!response.ok) throw new RequestError("http", response.status);
  return Decode.bootstrap(await response.text());
}
export function Root(props: {
  routes: RouteDefs;
  layers: readonly (() => JSX.Element)[];
  signedOut: () => JSX.Element;
  onLoad: (bootstrap: Bootstrap) => Promise<void>;
}) {
  useRouteDefs(props.routes);
  UrlScheme.on("open", ({ url }) => {
    void finishSignIn(url, async () => boot.refetch());
  });
  const boot = resource(async ({ signal: abort }) => {
    const bootstrap = await loadBootstrap(abort);
    if (abort.aborted) return null;
    if (!bootstrap) {
      sessionUser.set(null);
      return null;
    }
    await Promise.all([props.onLoad(bootstrap), loadSidebarCollapsed(bootstrap.user.id)]);
    if (abort.aborted) return null;
    sessionUser.set(bootstrap.user);
    return bootstrap;
  });
  const stage = (): "loading" | "error" | "ready" =>
    boot() === undefined
      ? boot.state() === "errored"
        ? "error"
        : "loading"
      : boot.loading() && sessionUser() === null
        ? "loading"
        : "ready";
  return (
    <View class="flex-1 bg-background">
      <If
        when={stage() === "ready"}
        else={
          <View class="flex-1 items-center justify-center gap-3 p-6">
            <If
              when={stage() === "error"}
              else={
                <>
                  <Spinner size={20} />
                  <Text class="text-muted-foreground">Loading workspace</Text>
                </>
              }
            >
              <Text class="text-destructive">Couldn't load your workspace. Check your connection and try again.</Text>
              <TextButton label="Retry" loading={boot.loading()} onPress={() => void boot.refetch()} />
            </If>
          </View>
        }
      >
        <If when={sessionUser() && boot()} else={props.signedOut()}>
          {(bootstrap) => <Shell bootstrap={bootstrap()} layers={props.layers} />}
        </If>
      </If>
    </View>
  );
}
