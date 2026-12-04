// The window: a loading or retry screen until the workspace has loaded, then the shell for a signed-in user,
// else the signed-out page a feature registers.
import { type JSX, Text, UrlScheme, View } from "nsh";
import { Spinner } from "../../components/Spinner";
import { TextButton } from "../../components/TextButton";
import { boot, bootStage, reloadBoot } from "../../lib/api";
import { finishSignIn, sessionUser } from "../../lib/auth";
import { registry } from "../../lib/registry";
import { Shell } from "./Shell";

/** What shows while nobody is signed in. */
export const signedOutPages = registry<() => JSX.Element>();

export function Root() {
  // Registered before the workspace loads, so a sign-in callback that starts the app is not missed.
  UrlScheme.on("open", ({ url }) => {
    void finishSignIn(url, async () => reloadBoot());
  });
  return (
    <View class="flex-1 bg-background">
      <If
        when={bootStage() === "ready"}
        else={
          <View class="flex-1 items-center justify-center gap-3 p-6">
            <If
              when={bootStage() === "error"}
              else={
                <>
                  <Spinner size={20} />
                  <Text class="text-muted-foreground">Loading workspace</Text>
                </>
              }
            >
              <Text class="text-destructive">Couldn't load your workspace. Check your connection and try again.</Text>
              <TextButton
                label="Retry"
                busy={boot.loading()}
                onPress={() => {
                  void boot.refetch();
                }}
              />
            </If>
          </View>
        }
      >
        <If when={sessionUser()} else={<Each of={signedOutPages.items()}>{(draw) => draw()()}</Each>}>
          {(user) => <Shell userId={user().id} />}
        </If>
      </If>
    </View>
  );
}
