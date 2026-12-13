// Settings > Organization > Members: rakazo's `OrganizationMembersSettings` (apps/web/src/components/spaces/OrganizationMembersSettings.tsx).
import { Clipboard, type JSX, signal, Text, View } from "nsh";
import { type OrganizationInvitation, OrganizationDecoder, type OrganizationMember, type OrganizationMembers } from "pairidaeza/native";
import { accountDisplay } from "../accountDisplay";
import { AppMenu } from "../../../components/AppMenu";
import { Badge } from "./Badge";
import { ConfirmDialog } from "../../../components/ConfirmDialog";
import { CopyTextFallback } from "./CopyTextFallback";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { MenuDivider } from "../../../components/MenuDivider";
import { PersonRow } from "./PersonRow";
import { SectionHeading } from "../../../components/SectionHeading";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { TextButton } from "../../../components/TextButton";
import { MenuRow } from "../../../components/MenuRow";
import { toast } from "../../../components/Toast";
import { answer, errorText } from "../../../lib/requests";
import { refreshOrganizations } from "../organizations";

/** A change a manager asks for (OrganizationMembersSettings.tsx:34-37). */
type Change =
  | { kind: "role"; member: OrganizationMember; role: "admin" | "member" }
  | { kind: "remove"; member: OrganizationMember }
  | { kind: "cancel"; invitation: OrganizationInvitation };

/** The organization's people; null while the first read is under way (rakazo `organizationMembersQuery`). */
const members = signal<OrganizationMembers | null>(null);
/** Why the list could not load (shown in place of "Loading…"). */
const membersError = signal<string | null>(null);
const email = signal("");
const inviting = signal(false);
const inviteError = signal<string | null>(null);
const changing = signal(false);
const changeError = signal<string | null>(null);
const removing = signal<OrganizationMember | null>(null);
const domain = signal("");
const domainsPending = signal(false);
const domainsError = signal<string | null>(null);
/** The last invite link the clipboard would not copy, offered to copy by hand until it is dismissed or a later copy works. */
const manualLink = signal<string | null>(null);
/** Counts copies and dismissals: only the newest copy may show its outcome. */
let latestCopy = 0;
/** Counts reads: only the newest may show, so a slower read of another organization never lands. */
let latestRead = 0;

const base = (organizationId: string) => `/api/v1/orgs/${encodeURIComponent(organizationId)}`;

async function copyLink(url: string) {
  const attempt = ++latestCopy;
  const result = await Clipboard.writeText(url);
  if (attempt !== latestCopy) return;
  manualLink.set(result === "failed" ? url : null);
  if (result !== "failed") toast("Invite link copied");
}

function dismissManualLink() {
  latestCopy += 1;
  manualLink.set(null);
}

async function load(organizationId: string) {
  const read = ++latestRead;
  try {
    const listed = OrganizationDecoder.members(await answer(`${base(organizationId)}/members`));
    if (read === latestRead) members.set(listed);
  } catch (error) {
    if (read === latestRead && members() === null) membersError.set(errorText(error, "Could not load members"));
  }
}

/** Reads the people again with the organization list, whose member count they change. */
function stale(organizationId: string) {
  void load(organizationId);
  refreshOrganizations();
}

async function invite(organizationId: string) {
  const address = email().trim();
  if (!address || inviting()) return;
  inviting.set(true);
  inviteError.set(null);
  try {
    const sent = OrganizationDecoder.invitationLink(await answer(`${base(organizationId)}/invitations`, "POST", { email: address }));
    email.set("");
    stale(organizationId);
    // No email is sent here, so the link is shared by hand.
    await copyLink(sent.url);
  } catch (error) {
    inviteError.set(errorText(error, "Could not invite"));
  } finally {
    inviting.set(false);
  }
}

async function change(organizationId: string, ask: Change) {
  if (changing()) return;
  changing.set(true);
  changeError.set(null);
  try {
    if (ask.kind === "cancel") {
      await answer(`${base(organizationId)}/invitations/${encodeURIComponent(ask.invitation.id)}`, "DELETE");
    } else if (ask.kind === "remove") {
      await answer(`${base(organizationId)}/members/${encodeURIComponent(ask.member.userId)}`, "DELETE");
    } else {
      await answer(`${base(organizationId)}/members/${encodeURIComponent(ask.member.userId)}/role`, "PUT", { role: ask.role });
    }
    removing.set(null);
    stale(organizationId);
  } catch (error) {
    changeError.set(
      ask.kind === "remove" ? errorText(error, "Could not remove member") : errorText(error, "Something went wrong. Try again."),
    );
  } finally {
    changing.set(false);
  }
}

async function changeDomain(organizationId: string, ask: { add: string } | { remove: string }) {
  if (domainsPending()) return;
  domainsPending.set(true);
  domainsError.set(null);
  try {
    await ("add" in ask
      ? answer(`${base(organizationId)}/allowed-domains`, "POST", { domain: ask.add })
      : answer(`${base(organizationId)}/allowed-domains/${encodeURIComponent(ask.remove)}`, "DELETE"));
    if ("add" in ask) domain.set("");
    stale(organizationId);
  } catch (error) {
    domainsError.set(errorText(error, "Could not update allowed domains"));
  } finally {
    domainsPending.set(false);
  }
}

function RoleBadge(props: { role: OrganizationMember["role"] }) {
  return (
    <If when={props.role === "owner" || props.role === "admin"}>
      <Badge variant="secondary" label={props.role === "owner" ? "Owner" : "Admin"} />
    </If>
  );
}

function RowMenu(props: { label: string; children: JSX.Element }) {
  return (
    <AppMenu align="end" trigger={<IconButton icon="more-horizontal" label={`Actions for ${props.label}`} />}>
      {props.children}
    </AppMenu>
  );
}

/** Everyone in the organization; its owner and admins also invite, change roles, remove and limit the allowed domains. */
export function OrganizationMembersSettings(props: { organizationId: string; onBack: () => void }) {
  members.set(null);
  membersError.set(null);
  inviteError.set(null);
  changeError.set(null);
  domainsError.set(null);
  removing.set(null);
  void load(props.organizationId);
  const canManage = () => members()?.canManage === true;
  const allowedDomains = () => members()?.allowedDomains ?? [];
  const addDomain = () => {
    const added = domain().trim();
    if (added) void changeDomain(props.organizationId, { add: added });
  };
  return (
    <View class="gap-6" testID="organization-members">
      <SettingsPageHeader title="Members" onBack={props.onBack} />
      <If when={canManage()}>
        <View class="flex-row gap-2">
          <Input
            accessibilityLabel="Email"
            placeholder="Email"
            keyboardType="email-address"
            autoCapitalize="none"
            autoComplete="off"
            class="flex-1"
            disabled={inviting()}
            value={email()}
            onChange={({ value }) => {
              email.set(value);
              inviteError.set(null);
            }}
            onSubmit={() => void invite(props.organizationId)}
          />
          <TextButton
            label="Invite"
            variant="primary"
            disabled={inviting() || !email().trim()}
            onPress={() => void invite(props.organizationId)}
          />
        </View>
      </If>
      <If when={inviteError()}>
        {(message) => (
          <Text role="alert" class="-mt-4 text-[13px] text-destructive">
            {message()}
          </Text>
        )}
      </If>
      <SettingsGroup>
        <If when={members()} else={<Text class="px-4 py-3 text-[13px] text-muted-foreground">{membersError() ?? "Loading…"}</Text>}>
          {(list) => (
            <View accessibilityLabel="Members">
              <Each of={list().members} key={(member) => member.userId}>
                {(member, index) => (
                  <PersonRow
                    first={index() === 0}
                    person={{ name: member().name, email: member().email, image: member().image ?? null }}
                    badge={<RoleBadge role={member().role} />}
                    trailing={
                      <If when={member().manageable}>
                        <RowMenu label={accountDisplay(member(), member().email).label}>
                          <If when={member().roleChangeable}>
                            <MenuRow
                              label={member().role === "admin" ? "Make member" : "Make admin"}
                              disabled={changing()}
                              onSelect={() =>
                                void change(props.organizationId, {
                                  kind: "role",
                                  member: member(),
                                  role: member().role === "admin" ? "member" : "admin",
                                })
                              }
                            />
                            <MenuDivider />
                          </If>
                          <MenuRow
                            label="Remove"
                            destructive
                            onSelect={() => {
                              changeError.set(null);
                              removing.set(member());
                            }}
                          />
                        </RowMenu>
                      </If>
                    }
                  />
                )}
              </Each>
              <Each of={list().invitations} key={(invitation) => invitation.id}>
                {(invitation, index) => (
                  <PersonRow
                    first={list().members.length === 0 && index() === 0}
                    person={{ name: "", email: invitation().email, image: null }}
                    badge={<Badge variant="outline" label="Invited" />}
                    trailing={
                      <RowMenu label={invitation().email}>
                        <MenuRow label="Copy invite link" onSelect={() => void copyLink(invitation().url)} />
                        <MenuRow
                          label="Cancel invitation"
                          destructive
                          disabled={changing()}
                          onSelect={() => void change(props.organizationId, { kind: "cancel", invitation: invitation() })}
                        />
                      </RowMenu>
                    }
                  />
                )}
              </Each>
            </View>
          )}
        </If>
      </SettingsGroup>
      <If when={changeError() && !removing()}>
        <Text role="alert" class="text-[13px] text-destructive">
          {changeError()}
        </Text>
      </If>
      <If when={canManage() || allowedDomains().length > 0}>
        <View class="gap-2.5" accessibilityLabel="Allowed domains">
          <SectionHeading variant="heading">Allowed domains</SectionHeading>
          <If when={canManage()}>
            <View class="flex-row gap-2">
              <Input
                accessibilityLabel="Allowed domain"
                placeholder="example.com"
                autoComplete="off"
                autoCapitalize="none"
                autoCorrect={false}
                class="flex-1"
                disabled={domainsPending()}
                value={domain()}
                onChange={({ value }) => domain.set(value)}
                onSubmit={addDomain}
              />
              <TextButton label="Add" disabled={domainsPending() || !domain().trim()} onPress={addDomain} />
            </View>
          </If>
          <If when={domainsError()}>
            {(message) => (
              <Text role="alert" class="text-[13px] text-destructive">
                {message()}
              </Text>
            )}
          </If>
          <If when={allowedDomains().length > 0}>
            <SettingsGroup>
              <Each of={allowedDomains()} key={(allowed) => allowed}>
                {(allowed, index) => (
                  <View class={`min-h-11 flex-row items-center gap-2 ps-4 pe-2 ${index() === 0 ? "" : "border-t border-border"}`}>
                    <Text class="min-w-0 flex-1 text-sm text-foreground">{allowed()}</Text>
                    <If when={canManage()}>
                      <IconButton
                        icon="x"
                        small
                        label={`Remove ${allowed()}`}
                        disabled={domainsPending()}
                        onPress={() => void changeDomain(props.organizationId, { remove: allowed() })}
                      />
                    </If>
                  </View>
                )}
              </Each>
            </SettingsGroup>
            <Text class="text-[13px] text-muted-foreground">Only email addresses on these domains can join.</Text>
          </If>
        </View>
      </If>
      <If when={removing()}>
        {(member) => (
          <ConfirmDialog
            onCancel={() => {
              changeError.set(null);
              removing.set(null);
            }}
            title={`Remove ${accountDisplay(member(), member().email).label}?`}
            description="Spaces only they use pass to you."
            error={changeError()}
            busy={changing()}
            confirmLabel="Remove"
            onConfirm={() => void change(props.organizationId, { kind: "remove", member: member() })}
          />
        )}
      </If>
      <If when={manualLink()}>{(link) => <CopyTextFallback onDismiss={dismissManualLink} text={link()} label="Invite link" />}</If>
    </View>
  );
}
