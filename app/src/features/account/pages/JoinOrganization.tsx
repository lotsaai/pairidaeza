import { platform, resource, signal, Text, View } from "nsh";
import { type InvitationPreview, OrganizationDecoder } from "pairidaeza/native";
import { send, workspaceChanged } from "../../../lib/auth";
import { TextButton } from "../../../components/TextButton";
import { go, type RouteDefs } from "../../shell";
import { switchOrganization } from "../organizations";

declare module "../../shell/nav" {
  interface Routes {
    join: { name: "join"; token: string };
  }
}

const failed = "Something went wrong. Try again.";
const offline = "Could not reach the server";

type Problem = { refused: boolean; message: string | null };

async function refusal(response: Response): Promise<string | null | undefined> {
  if (response.status < 400 || response.status >= 500) return undefined;
  return response.status === 404 ? null : response.text();
}

const invitationPath = (token: string) => `/api/v1/invitations/${encodeURIComponent(token)}`;

async function readInvitation(token: string): Promise<{ preview: InvitationPreview } | { problem: Problem }> {
  try {
    const response = await send(invitationPath(token), "GET");
    const refused = await refusal(response);
    if (refused !== undefined) return { problem: { refused: true, message: refused } };
    if (!response.ok) return { problem: { refused: false, message: failed } };
    return { preview: OrganizationDecoder.invitationPreview(await response.text()) };
  } catch {
    return { problem: { refused: false, message: offline } };
  }
}

function JoinOrganizationPage(props: { token: string }) {
  const invitation = resource(() => props.token, readInvitation);
  // A join the server refused replaces the invitation shown.
  const refusedJoin = signal<Problem | null>(null);
  const joining = signal(false);
  const joinError = signal<string | null>(null);
  const problem = () => {
    const read = invitation();
    return refusedJoin() ?? (read && "problem" in read ? read.problem : null);
  };
  const preview = () => {
    const read = invitation();
    return refusedJoin() || !read || !("preview" in read) ? null : read.preview;
  };
  const loading = () => invitation.loading();
  const read = () => {
    refusedJoin.set(null);
    invitation.refetch();
  };

  async function join(token: string) {
    joining.set(true);
    joinError.set(null);
    try {
      const response = await send(`${invitationPath(token)}/accept`, "POST");
      const refused = await refusal(response);
      if (refused !== undefined) refusedJoin.set({ refused: true, message: refused });
      else if (!response.ok) joinError.set(failed);
      else {
        switchOrganization(OrganizationDecoder.joined(await response.text()).organizationId);
        workspaceChanged();
        go([{ name: "home" }]);
      }
    } catch {
      joinError.set(offline);
    } finally {
      joining.set(false);
    }
  }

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
                onPress={() => (problem()?.refused ? go([{ name: "home" }]) : read())}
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

export const joinRoutes: RouteDefs = {
  join: { title: () => "Join", page: (route) => <JoinOrganizationPage token={route.token} /> },
};

export function openJoinAt(path: string) {
  const token = /^\/join\/([^/]+)$/u.exec(path)?.[1];
  if (token) go([{ name: "home" }, { name: "join", token: decodeURIComponent(token) }]);
}

let addressRead = false;
export function openJoinFromAddress() {
  if (addressRead || platform.os !== "web") return;
  addressRead = true;
  openJoinAt(globalThis.top?.location.pathname ?? "");
}
