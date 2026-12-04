import { Clipboard, type JSX, signal, Text, View } from "nsh";
import { accountDisplay } from "../accountDisplay";
import { AppMenu } from "../../../components/AppMenu";
import { Badge } from "./Badge";
import { ConfirmDialog } from "../../../components/ConfirmDialog";
import { CopyTextFallback } from "./CopyTextFallback";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { MenuDivider } from "../../../components/MenuDivider";
import { needsServer } from "../../../components/needsServer";
import { PersonRow } from "./PersonRow";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { TextButton } from "../../../components/TextButton";
import { MenuRow } from "../../../components/MenuRow";
import { toast } from "../../../components/Toast";

/** One person in the organization (rakazo's `OrganizationMember`, packages/contracts/src/spaces/organization.ts). */
interface Member {
  userId: string;
  name: string;
  email: string;
  image: string | null;
  role: "owner" | "admin" | "member";
  /** The reader may act on this member. */
  manageable: boolean;
  /** The reader may change this member's role. */
  roleChangeable: boolean;
}

/** A pending invitation (rakazo's `OrganizationInvitation`). */
interface Invitation {
  id: string;
  email: string;
  url: string;
}

/**
 * The organization's people. The server holds them; this build has none to read, so the lists start empty.
 * `null` is rakazo's "still loading".
 */
const members = signal<{ members: Member[]; invitations: Invitation[] } | null>({ members: [], invitations: [] });
/** Why the list could not load (rakazo shows it in place of "Loading…"). */
const membersError = signal<string | null>(null);
const email = signal("");
const inviteError = signal<string | null>(null);
const changeError = signal<string | null>(null);
const removing = signal<Member | null>(null);
/** The last invite link the clipboard would not copy, offered to copy by hand until it is dismissed or a later copy works. */
const manualLink = signal<string | null>(null);
/** Counts copies and dismissals: only the newest copy may show its outcome. */
let latestCopy = 0;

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

function invite() {
  const address = email().trim();
  if (address) needsServer("Invite");
}

function RoleBadge(props: { role: Member["role"] }) {
  return (
    <If when={props.role !== "member"}>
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

/** Everyone in the organization; its owner and admins also invite, change roles and remove (rakazo's `OrganizationMembersSettings`). */
export function OrganizationMembersSettings(props: { canManage: boolean; onBack: () => void }) {
  return (
    <View class="gap-6">
      <SettingsPageHeader title="Members" onBack={props.onBack} />
      <If when={props.canManage}>
        <View class="flex-row gap-2">
          <Input
            accessibilityLabel="Email"
            placeholder="Email"
            keyboardType="email-address"
            autoCapitalize="none"
            autoComplete="off"
            class="flex-1"
            value={email()}
            onChange={({ value }) => {
              email.set(value);
              inviteError.set(null);
            }}
            onSubmit={invite}
          />
          <TextButton label="Invite" variant="primary" disabled={!email().trim()} onPress={invite} />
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
                    person={member()}
                    badge={<RoleBadge role={member().role} />}
                    trailing={
                      <If when={member().manageable}>
                        <RowMenu label={accountDisplay(member(), member().email).label}>
                          <If when={member().roleChangeable}>
                            <MenuRow
                              label={member().role === "admin" ? "Make member" : "Make admin"}
                              onSelect={() => needsServer(member().role === "admin" ? "Make member" : "Make admin")}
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
                        <MenuRow label="Cancel invitation" destructive onSelect={() => needsServer("Cancel invitation")} />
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
      <If when={removing()}>
        {(member) => (
          <ConfirmDialog
            onCancel={() => removing.set(null)}
            title={`Remove ${accountDisplay(member(), member().email).label}?`}
            description="Spaces only they use pass to you."
            error={changeError()}
            confirmLabel="Remove"
            onConfirm={() => {
              removing.set(null);
              needsServer("Remove member");
            }}
          />
        )}
      </If>
      <If when={manualLink()}>{(link) => <CopyTextFallback onDismiss={dismissManualLink} text={link()} label="Invite link" />}</If>
    </View>
  );
}
