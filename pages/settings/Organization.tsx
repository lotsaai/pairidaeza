// Settings > Organization: rakazo's `OrganizationSettingsPanel` and `OrganizationOptionsMenu`
// (apps/web/src/pages/settings/OrganizationSettingsPanel.tsx).
import { signal, Text, View } from "nsh";
import { AppMenu } from "../../components/ui/AppMenu";
import { AuditLog } from "../../components/settings/AuditLog";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { Field } from "../../components/ui/Field";
import { IconButton } from "../../components/ui/IconButton";
import { Input } from "../../components/ui/Input";
import { OrganizationMembersSettings } from "../../components/settings/OrganizationMembersSettings";
import { OrganizationVaultSettings } from "../../components/settings/OrganizationVaultSettings";
import { SettingsGroup } from "../../components/settings/SettingsGroup";
import { SettingsLinkRow } from "../../components/settings/SettingsLinkRow";
import { SettingsRow } from "../../components/settings/SettingsRow";
import { MenuRow } from "../../components/ui/MenuRow";
import { isPending } from "../../ops";
import {
  activeOrganization,
  allOrganizations,
  deleteOrganization,
  type Organization as OrganizationRecord,
  renameOrganization,
} from "../../store";

/** Which page of the organization shows: its settings, its members, its activity log, or its shared logins. */
type OrganizationPage = "main" | "members" | "log" | "vault";
const page = signal<OrganizationPage>("main");
/** The name being typed, or null while the field shows the organization's own. */
const draft = signal<string | null>(null);
const confirmingDelete = signal(false);
const typed = signal("");
const deleting = signal(false);
const deleteError = signal<string | null>(null);

const activeOrg = () => allOrganizations().find((o) => o.id === activeOrganization());

/** The owner and admins invite people, change their roles and remove them (rakazo's `canManageOrganizationMembers`, packages/core/src/account/organizations.ts:51). */
const canManageMembers = (organization: OrganizationRecord) => organization.role !== "member";

/** Its owner can delete it while nobody else belongs to it and they still own another organization to land in (organizations.ts:39). */
const canDelete = (organization: OrganizationRecord) =>
  organization.canManage && organization.memberCount === 1 && allOrganizations().filter((each) => each.canManage).length > 1;

/** The organization's activity log and, when allowed, its deletion. */
export function OrganizationOptionsMenu() {
  return (
    <If when={activeOrg()}>
      {(organization) => (
        <>
          <AppMenu align="end" trigger={<IconButton icon="more-horizontal" label="Organization options" />}>
            <MenuRow label="Activity log" onSelect={() => page.set("log")} />
            <If when={canDelete(organization())}>
              <MenuRow
                label="Delete organization"
                destructive
                onSelect={() => {
                  typed.set("");
                  deleteError.set(null);
                  confirmingDelete.set(true);
                }}
              />
            </If>
          </AppMenu>
          <If when={confirmingDelete()}>
            <ConfirmDialog
              onCancel={() => confirmingDelete.set(false)}
              title={`Delete ${organization().name}?`}
              description="This cannot be undone."
              error={deleteError()}
              busy={deleting()}
              confirmDisabled={typed() !== organization().name}
              confirmLabel={deleting() ? "Deleting…" : "Delete"}
              onConfirm={() => {
                deleting.set(true);
                deleteError.set(null);
                deleteOrganization(organization().id).then(
                  () => {
                    deleting.set(false);
                    confirmingDelete.set(false);
                  },
                  (reason: unknown) => {
                    deleteError.set(reason instanceof Error ? reason.message : "Could not continue");
                    deleting.set(false);
                  },
                );
              }}
            >
              <Field label={`Type ${organization().name} to confirm`}>
                <Input autoComplete="off" disabled={deleting()} value={typed()} onChange={({ value }) => typed.set(value)} />
              </Field>
            </ConfirmDialog>
          </If>
        </>
      )}
    </If>
  );
}

function Main(props: { organization: OrganizationRecord }) {
  const rename = () => ({ kind: "organization.rename", target: props.organization.id });
  const save = () => {
    const trimmed = draft()?.trim();
    if (isPending(rename())) return;
    draft.set(null);
    if (!trimmed || trimmed === props.organization.name) return;
    void renameOrganization(props.organization.id, trimmed);
  };
  // Alone in it, its owner is offered to invite someone instead of a count of one.
  const inviteFirst = () => props.organization.memberCount === 1 && canManageMembers(props.organization);
  return (
    <>
      <View class="flex-row justify-end">
        <OrganizationOptionsMenu />
      </View>
      <SettingsGroup>
        <>
          <SettingsRow
            first
            op={rename()}
            label="Name"
            control={
              <If when={props.organization.canManage} else={<Text>{props.organization.name}</Text>}>
                <View captureKeys={["escape"]} onKeyDown={(event) => event.key === "Escape" && draft.set(null)}>
                  <Input
                    class="w-56"
                    maxLength={60}
                    accessibilityLabel="Name"
                    disabled={isPending(rename())}
                    value={draft() ?? props.organization.name}
                    onChange={({ value }) => draft.set(value)}
                    onSubmit={save}
                    onBlur={save}
                  />
                </View>
              </If>
            }
          />
          <SettingsLinkRow
            label="Members"
            value={inviteFirst() ? "Invite people" : String(props.organization.memberCount)}
            onPress={() => page.set("members")}
          />
          <If when={canManageMembers(props.organization)}>
            <SettingsLinkRow label="Shared logins" onPress={() => page.set("vault")} />
          </If>
        </>
      </SettingsGroup>
    </>
  );
}

/** The organization the app is showing: its name, its members and, for its owner, renaming. */
export function OrganizationSettings() {
  return (
    <If when={activeOrg()}>
      {(organization) => (
        <If
          when={page() === "main" || (page() === "vault" && !canManageMembers(organization()))}
          else={<SubPage organization={organization()} />}
        >
          <Main organization={organization()} />
        </If>
      )}
    </If>
  );
}

/** The pages under the organization's settings: its members, its activity log, and its shared logins. */
function SubPage(props: { organization: OrganizationRecord }) {
  return (
    <If
      when={page() === "vault"}
      else={
        <If
          when={page() === "log"}
          else={<OrganizationMembersSettings canManage={canManageMembers(props.organization)} onBack={() => page.set("main")} />}
        >
          <AuditLog onBack={() => page.set("main")} />
        </If>
      }
    >
      <OrganizationVaultSettings onBack={() => page.set("main")} />
    </If>
  );
}
