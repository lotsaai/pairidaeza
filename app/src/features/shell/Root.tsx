import { type JSX, resource, Text, UrlScheme, View } from "nsh";
import type { Bootstrap } from "pairidaeza/native";
import { Spinner } from "../../components/Spinner";
import { TextButton } from "../../components/TextButton";
import { finishSignIn, loadSessionToken, openSession, readBootstrap, sessionUser } from "../../lib/auth";
import { loadSidebarCollapsed } from "./nav";
import { Shell } from "./Shell";

export function Root(props: {
  layers: readonly (() => JSX.Element)[];
  signedOut: () => JSX.Element;
  onLoad: (bootstrap: Bootstrap) => Promise<void>;
}) {
  UrlScheme.on("open", ({ url }) => {
    void finishSignIn(url, async () => boot.refetch());
  });
  const boot = resource(async ({ signal: abort }) => {
    const bootstrap = (await loadSessionToken()) ? await readBootstrap(abort) : null;
    if (abort.aborted) return null;
    if (!bootstrap) {
      openSession(null);
      return null;
    }
    await Promise.all([props.onLoad(bootstrap), loadSidebarCollapsed(bootstrap.user.id)]);
    if (abort.aborted) return null;
    openSession(bootstrap);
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
        <If when={sessionUser()} else={props.signedOut()}>
          {(user) => <Shell userId={user().id} layers={props.layers} />}
        </If>
      </If>
    </View>
  );
}
