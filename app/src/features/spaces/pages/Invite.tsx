import { platform, resource, signal, Text, View } from "nsh";
import { type SpaceInvitePreview, SpaceDecoder } from "pairidaeza/native";
import { Icon } from "../../../components/Icon";
import type { IconName } from "../../../components/icons";
import { TextButton } from "../../../components/TextButton";
import { send, workspaceChanged } from "../../../lib/auth";
import { switchOrganization } from "../../account";
import { go, type RouteDefs } from "../../shell";
import { setCurrentSpace } from "../state";

declare module "../../shell/nav" {
  interface Routes {
    invite: { name: "invite"; token: string };
  }
}

const failed = "Something went wrong. Try again.";
const offline = "Could not reach the server";

type Problem = { refused: boolean; message: string | null };

async function refusal(response: Response): Promise<string | null | undefined> {
  if (response.status < 400 || response.status >= 500) return undefined;
  return response.status === 404 ? null : response.text();
}

const invitePath = (token: string) => `/api/v1/space-invites/${encodeURIComponent(token)}`;

function openSpace(spaceId: string, organizationId?: string) {
  if (organizationId) switchOrganization(organizationId);
  setCurrentSpace(spaceId);
  go([{ name: "home" }]);
}

// A member is offered the space; anyone else sees the invite.
async function readInvite(token: string): Promise<{ preview: SpaceInvitePreview } | { problem: Problem }> {
  try {
    const response = await send(invitePath(token), "GET");
    const refused = await refusal(response);
    if (refused !== undefined) return { problem: { refused: true, message: refused } };
    if (!response.ok) return { problem: { refused: false, message: failed } };
    return { preview: SpaceDecoder.invitePreview(await response.text()) };
  } catch {
    return { problem: { refused: false, message: offline } };
  }
}

const RULES: { icon: IconName; text: string }[] = [
  { icon: "users", text: "Everyone here sees its chats, bots and memory" },
  { icon: "lock", text: "Your other spaces stay private" },
  { icon: "key-round", text: "Bots use the accounts of whoever messages them" },
];

function InvitePage(props: { token: string }) {
  const invite = resource(() => props.token, readInvite);
  // A join the server refused replaces the invite shown.
  const refusedJoin = signal<Problem | null>(null);
  const joining = signal(false);
  const joinError = signal<string | null>(null);
  const problem = () => {
    const read = invite();
    return refusedJoin() ?? (read && "problem" in read ? read.problem : null);
  };
  const preview = () => {
    const read = invite();
    return refusedJoin() || !read || !("preview" in read) ? null : read.preview;
  };
  const loading = () => invite.loading();
  const read = () => {
    refusedJoin.set(null);
    invite.refetch();
  };

  async function join(token: string) {
    joining.set(true);
    joinError.set(null);
    try {
      const response = await send(`${invitePath(token)}/accept`, "POST");
      const refused = await refusal(response);
      if (refused !== undefined) refusedJoin.set({ refused: true, message: refused });
      else if (!response.ok) joinError.set(failed);
      else {
        const joined = SpaceDecoder.joined(await response.text());
        workspaceChanged();
        openSpace(joined.spaceId, joined.organizationId);
      }
    } catch {
      joinError.set(offline);
    } finally {
      joining.set(false);
    }
  }

  return (
    <View class="min-w-0 flex-1 items-center justify-center gap-6 bg-background px-4 py-6" testID="space-invite">
      <If when={!loading()} else={<Text class="text-muted-foreground">Loading…</Text>}>
        <If
          when={preview()}
          else={
            <View class="items-center gap-6">
              <Text role="header" class="text-center text-xl font-medium text-foreground">
                {problem()?.message ?? "This invite link is no longer valid."}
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
            <If
              when={!shown().alreadyMember}
              else={
                <View class="w-full max-w-sm items-center gap-6">
                  <Text role="header" class="text-center text-xl font-medium text-foreground">{`You're in ${shown().spaceName}`}</Text>
                  <TextButton variant="primary" label="Open" onPress={() => openSpace(shown().spaceId)} />
                </View>
              }
            >
              <View class="w-full max-w-sm items-center gap-6">
                <Text role="header" class="text-center text-xl font-medium text-foreground">{`Join ${shown().spaceName}`}</Text>
                <Text class="-mt-4 text-center text-muted-foreground">{`${shown().inviterName} invited you`}</Text>
                <View class="w-full gap-3 rounded-xl border border-border px-4 py-3.5">
                  <Each of={RULES} key={(rule) => rule.icon}>
                    {(rule) => (
                      <View class="flex-row items-center gap-3">
                        <Icon name={rule().icon} size={16} tone="foreground" />
                        <Text class="min-w-0 flex-1 text-muted-foreground">{rule().text}</Text>
                      </View>
                    )}
                  </Each>
                </View>
                <If when={joinError()}>
                  {(message) => (
                    <Text role="alert" class="text-[13px] text-destructive">
                      {message()}
                    </Text>
                  )}
                </If>
                <TextButton variant="primary" label="Join" disabled={joining()} onPress={() => void join(props.token)} />
              </View>
            </If>
          )}
        </If>
      </If>
    </View>
  );
}

export const inviteRoutes: RouteDefs = {
  invite: { title: () => "Join", page: (route) => <InvitePage token={route.token} /> },
};

export function openInviteAt(path: string) {
  const token = /^\/invite\/([^/]+)$/u.exec(path)?.[1];
  if (token) go([{ name: "home" }, { name: "invite", token: decodeURIComponent(token) }]);
}

let addressRead = false;
export function openInviteFromAddress() {
  if (addressRead || platform.os !== "web") return;
  addressRead = true;
  openInviteAt(globalThis.top?.location.pathname ?? "");
}
