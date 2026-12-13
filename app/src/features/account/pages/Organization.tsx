// Settings > Organization: rakazo's `OrganizationSettingsPanel` and `OrganizationOptionsMenu`
// (apps/web/src/pages/settings/OrganizationSettingsPanel.tsx).
import { cleanup, effect, keymap, signal, Text, View } from "nsh";
import { AppMenu } from "../../../components/AppMenu";
import { AuditLog } from "../components/AuditLog";
import { ConfirmDialog } from "../../../components/ConfirmDialog";
import { Field } from "../../../components/Field";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { OrganizationMembersSettings } from "../components/OrganizationMembersSettings";
import { OrganizationVaultSettings } from "../components/OrganizationVaultSettings";
import { OrganizationModelsSettings } from "../../models";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsLinkRow } from "../components/SettingsLinkRow";
import { SettingsRow } from "../../../components/SettingsRow";
import { MenuRow } from "../../../components/MenuRow";
import { setSettingsBusy } from "../../settings";
import { failureText } from "../../../components/FailureNote";
import {
  activeOrganization,
  allOrganizations,
  deleteOrganization,
  type Organization as OrganizationRecord,
  renameOrganization,
} from "../organizations";

/** Which page of the organization shows: its settings, its members, its activity log, its shared logins, or its models. */
type OrganizationPage = "main" | "members" | "log" | "vault" | "models";
const page = signal<OrganizationPage>("main");
/** The name being typed, or null while the field shows the organization's own. */
const draft = signal<string | null>(null);
const confirmingDelete = signal(false);
const typed = signal("");
const deleting = signal(false);
const deleteError = signal<string | null>(null);

const activeOrg = () => allOrganizations().find((o) => o.id === activeOrganization());

/** The owner and admins invite people, change their roles and remove them (rakazo's `canManageOrganizationMembers`, packages/core/src/account/organizations.ts:51). */
const canManageMembers = (organization: OrganizationRecord) => organization.role === "owner" || organization.role === "admin";

/** Its owner can delete it while nobody else belongs to it; their personal organization stays, so they always land in one (organizations.ts:39). */
const canDelete = (organization: OrganizationRecord) =>
  organization.role === "owner" && !organization.isPersonal && organization.memberCount === 1;

/** The organization's activity log and, when allowed, its deletion. */
export function OrganizationOptionsMenu() {
  return (
    <If when={page() === "main" ? activeOrg() : undefined}>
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
                  (error: Error) => {
                    deleteError.set(failureText(error));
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
  const renaming = signal(false);
  const renameError = signal<string | null>(null);
  const save = () => {
    const trimmed = draft()?.trim();
    if (renaming()) return;
    draft.set(null);
    if (!trimmed || trimmed === props.organization.name) return;
    renaming.set(true);
    renameError.set(null);
    renameOrganization(props.organization.id, trimmed)
      .catch((error: Error) => renameError.set(failureText(error)))
      .finally(() => renaming.set(false));
  };
  effect(() => setSettingsBusy(renaming()));
  // Escape drops the edit, even from inside the field; the binding takes it before Settings would close on it.
  effect(() => {
    if (draft() !== null) cleanup(keymap.bind("escape", () => draft.set(null), { when: "always" }));
  });
  // Alone in it, its owner is offered to invite someone instead of a count of one.
  const inviteFirst = () => props.organization.memberCount === 1 && canManageMembers(props.organization);
  return (
    <View class="gap-8" testID="organization-settings">
      <SettingsGroup>
        <>
          <SettingsRow
            first
            error={renameError()}
            onDismiss={() => renameError.set(null)}
            label="Name"
            control={
              <If when={props.organization.canManage} else={<Text>{props.organization.name}</Text>}>
                <View>
                  <Input
                    class="w-56"
                    maxLength={60}
                    accessibilityLabel="Name"
                    disabled={renaming()}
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
            <>
              <SettingsLinkRow label="Models" onPress={() => page.set("models")} />
              <SettingsLinkRow label="Shared logins" onPress={() => page.set("vault")} />
            </>
          </If>
        </>
      </SettingsGroup>
    </View>
  );
}

/** The organization the app is showing: its name, its members and, for its owner, renaming. */
export function OrganizationSettings() {
  // Leaving the section shows its main page when it opens again (SettingsOverlay.tsx:195-197).
  cleanup(() => {
    page.set("main");
    draft.set(null);
  });
  return (
    <If when={activeOrg()}>
      {(organization) => (
        <If
          when={page() === "main" || ((page() === "vault" || page() === "models") && !canManageMembers(organization()))}
          else={<SubPage organization={organization()} />}
        >
          <Main organization={organization()} />
        </If>
      )}
    </If>
  );
}

/** The pages under the organization's settings: its members, its activity log, its shared logins and its models. */
function SubPage(props: { organization: OrganizationRecord }) {
  return (
    <If
      when={page() === "models"}
      else={
        <If
          when={page() === "vault"}
          else={
            <If
              when={page() === "log"}
              else={<OrganizationMembersSettings organizationId={props.organization.id} onBack={() => page.set("main")} />}
            >
              <AuditLog organizationId={props.organization.id} onBack={() => page.set("main")} />
            </If>
          }
        >
          <OrganizationVaultSettings organizationId={props.organization.id} onBack={() => page.set("main")} />
        </If>
      }
    >
      <OrganizationModelsSettings organizationId={props.organization.id} onBack={() => page.set("main")} />
    </If>
  );
}
