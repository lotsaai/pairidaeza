// `/invite/<token>`: rakazo's `InvitePage` (apps/web/src/pages/auth/Invite.tsx) with `SharedSpaceRules`
// (components/spaces/SharedSpaceRules.tsx). Reached by its address, as `/join` is, so only the browser opens it.
import { platform, signal, Text, View } from "nsh";
import { type SpaceInvitePreview, SpaceDecoder } from "pairidaeza/native";
import { Icon } from "../../../components/Icon";
import type { IconName } from "../../../components/icons";
import { TextButton } from "../../../components/TextButton";
import { send } from "../../../lib/auth";
import { switchOrganization } from "../../account";
import { go, type RouteDefs } from "../../shell";
import { refreshSpaces, setCurrentSpace } from "../state";

declare module "../../shell/nav" {
  interface Routes {
    /** `/invite/<token>`: a space's invite link. */
    invite: { name: "invite"; token: string };
  }
}

const failed = "Something went wrong. Try again.";
const offline = "Could not reach the server";
const loading = signal(true);
const preview = signal<SpaceInvitePreview | null>(null);
/** Why the page shows no invite: the server's refusal (null words for a gone link), or a failed read. */
const problem = signal<{ refused: boolean; message: string | null } | null>(null);
const joining = signal(false);
const joinError = signal<string | null>(null);

/** A refusal is not a failure to retry: only "not found" means the link is gone; any other says why (Invite.tsx:23-27). */
async function refusal(response: Response): Promise<string | null | undefined> {
  if (response.status < 400 || response.status >= 500) return undefined;
  return response.status === 404 ? null : response.text();
}

const invitePath = (token: string) => `/api/v1/space-invites/${encodeURIComponent(token)}`;

/** Shows the space joined (Invite.tsx:61-64). */
function openSpace(spaceId: string, organizationId?: string) {
  if (organizationId) switchOrganization(organizationId);
  setCurrentSpace(spaceId);
  refreshSpaces();
  go([{ name: "home" }]);
}

async function read(token: string) {
  loading.set(true);
  problem.set(null);
  preview.set(null);
  try {
    const response = await send(invitePath(token), "GET");
    const refused = await refusal(response);
    if (refused !== undefined) problem.set({ refused: true, message: refused });
    else if (!response.ok) problem.set({ refused: false, message: failed });
    else {
      const shown = SpaceDecoder.invitePreview(await response.text());
      if (shown.alreadyMember) openSpace(shown.spaceId);
      else preview.set(shown);
    }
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
    const response = await send(`${invitePath(token)}/accept`, "POST");
    const refused = await refusal(response);
    if (refused !== undefined) {
      problem.set({ refused: true, message: refused });
      preview.set(null);
    } else if (!response.ok) joinError.set(failed);
    else {
      const joined = SpaceDecoder.joined(await response.text());
      openSpace(joined.spaceId, joined.organizationId);
    }
  } catch {
    joinError.set(offline);
  } finally {
    joining.set(false);
  }
}

const RULES: { icon: IconName; text: string }[] = [
  { icon: "users", text: "Everyone here sees its chats, bots and memory" },
  { icon: "lock", text: "Your other spaces stay private" },
  { icon: "key-round", text: "Bots use the accounts of whoever messages them" },
];

function InvitePage(props: { token: string }) {
  joinError.set(null);
  void read(props.token);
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
                onPress={() => (problem()?.refused ? go([{ name: "home" }]) : void read(props.token))}
              />
            </View>
          }
        >
          {(shown) => (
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
          )}
        </If>
      </If>
    </View>
  );
}

/** How the invite route shows. */
export const inviteRoutes: RouteDefs = {
  invite: { title: () => "Join", page: (route) => <InvitePage token={route.token} /> },
};

/** Opens the invite page `path` names; any other path changes nothing. */
export function openInviteAt(path: string) {
  const token = /^\/invite\/([^/]+)$/u.exec(path)?.[1];
  if (token) go([{ name: "home" }, { name: "invite", token: decodeURIComponent(token) }]);
}

let addressRead = false;
/** In the browser, opens the invite page its address names, once per page load. */
export function openInviteFromAddress() {
  if (addressRead || platform.os !== "web") return;
  addressRead = true;
  openInviteAt(globalThis.top?.location.pathname ?? "");
}
