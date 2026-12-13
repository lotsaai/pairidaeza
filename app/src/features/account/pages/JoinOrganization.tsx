// `/join/<token>`: rakazo's `JoinOrganizationPage` (apps/web/src/pages/auth/JoinOrganization.tsx). Reached by its address, as the
// reference does, so only the browser opens it.
import { platform, signal, Text, View } from "nsh";
import { type InvitationPreview, OrganizationDecoder } from "pairidaeza/native";
import { send } from "../../../lib/auth";
import { TextButton } from "../../../components/TextButton";
import { go, type RouteDefs } from "../../shell";
import { refreshWorkspace, switchOrganization } from "../organizations";

declare module "../../shell/nav" {
  interface Routes {
    /** `/join/<token>`: an invitation's link. */
    join: { name: "join"; token: string };
  }
}

const failed = "Something went wrong. Try again.";
const offline = "Could not reach the server";
const loading = signal(true);
const preview = signal<InvitationPreview | null>(null);
/** Why the page shows no invitation: the server's refusal (null words for a gone invitation), or a failed read. */
const problem = signal<{ refused: boolean; message: string | null } | null>(null);
const joining = signal(false);
const joinError = signal<string | null>(null);

/** The server refusing in its own words, or null words for a 404: used, expired or unknown (JoinOrganization.tsx:22-27). */
async function refusal(response: Response): Promise<string | null | undefined> {
  if (response.status < 400 || response.status >= 500) return undefined;
  return response.status === 404 ? null : response.text();
}

const invitationPath = (token: string) => `/api/v1/invitations/${encodeURIComponent(token)}`;

async function read(token: string) {
  loading.set(true);
  problem.set(null);
  preview.set(null);
  try {
    const response = await send(invitationPath(token), "GET");
    const refused = await refusal(response);
    if (refused !== undefined) problem.set({ refused: true, message: refused });
    else if (!response.ok) problem.set({ refused: false, message: failed });
    else preview.set(OrganizationDecoder.invitationPreview(await response.text()));
  } catch {
    problem.set({ refused: false, message: offline });
  } finally {
    loading.set(false);
  }
}

async function join(token: string) {
  joining.set(true);
  joinError.set(null);
  try {
    const response = await send(`${invitationPath(token)}/accept`, "POST");
    const refused = await refusal(response);
    if (refused !== undefined) {
      problem.set({ refused: true, message: refused });
      preview.set(null);
    } else if (!response.ok) joinError.set(failed);
    else {
      switchOrganization(OrganizationDecoder.joined(await response.text()).organizationId);
      refreshWorkspace();
      go([{ name: "home" }]);
    }
  } catch {
    joinError.set(offline);
  } finally {
    joining.set(false);
  }
}

function JoinOrganizationPage(props: { token: string }) {
  joinError.set(null);
  void read(props.token);
  return (
    <View class="min-w-0 flex-1 items-center justify-center gap-6 bg-background px-4 py-6" testID="join-organization">
      <If when={!loading()} else={<Text class="text-muted-foreground">Loading…</Text>}>
        <If
          when={preview()}
          else={
            <View class="items-center gap-6">
              <Text role="header" class="text-center text-xl font-medium text-foreground">
                {problem()?.message ?? "This invitation is no longer valid."}
              </Text>
              <TextButton
                variant="primary"
                label={problem()?.refused ? "Open Pairidaeza" : "Retry"}
                onPress={() => (problem()?.refused ? go([{ name: "home" }]) : void read(props.token))}
              />
            </View>
          }
        >
          {(shown) => (
            <View class="items-center gap-6">
              <Text role="header" class="text-center text-xl font-medium text-foreground">{`Join ${shown().organizationName}`}</Text>
              <Text class="-mt-4 text-center text-muted-foreground">{`${shown().inviterName} invited you`}</Text>
              <If when={joinError()}>
                {(message) => (
                  <Text role="alert" class="text-[13px] text-destructive">
                    {message()}
                  </Text>
                )}
              </If>
              <TextButton variant="primary" label="Join" disabled={joining()} onPress={() => void join(props.token)} />
            </View>
          )}
        </If>
      </If>
    </View>
  );
}

/** How the join route shows. */
export const joinRoutes: RouteDefs = {
  join: { title: () => "Join", page: (route) => <JoinOrganizationPage token={route.token} /> },
};

/** Opens the join page `path` names; any other path changes nothing. */
export function openJoinAt(path: string) {
  const token = /^\/join\/([^/]+)$/u.exec(path)?.[1];
  if (token) go([{ name: "home" }, { name: "join", token: decodeURIComponent(token) }]);
}

let addressRead = false;
/** In the browser, opens the join page its address names, once per page load. */
export function openJoinFromAddress() {
  if (addressRead || platform.os !== "web") return;
  addressRead = true;
  openJoinAt(globalThis.top?.location.pathname ?? "");
}
