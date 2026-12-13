// An organization's shared logins: rakazo's `OrganizationVaultSettings` (apps/web/src/pages/settings/OrganizationVaultSettings.tsx).
import { signal, Text, View } from "nsh";
import { Button, Checkbox } from "nsh/base";
import { OrganizationDecoder, type SharedLogin, type SharedLoginAgent, type SharedLoginSettings } from "pairidaeza/native";
import { Field } from "../../../components/Field";
import { Icon } from "../../../components/Icon";
import { Input } from "../../../components/Input";
import { Notice } from "../../../components/Notice";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { Spinner } from "../../../components/Spinner";
import { TextButton } from "../../../components/TextButton";
import { answer, errorText } from "../../../lib/requests";

const failed = "Something went wrong. Try again.";

/** The page as the server answers it; null until the first read. */
const settings = signal<SharedLoginSettings | null>(null);
const settingsError = signal<string | null>(null);
const adding = signal(false);
const creating = signal(false);
const createError = signal<string | null>(null);
const selected = signal<string | null>(null);
const newName = signal("");
const newOrigin = signal("");
/** Counts reads: only the newest may land. */
let latestRead = 0;

const loginsPath = (organizationId: string) => `/api/v1/orgs/${encodeURIComponent(organizationId)}/shared-logins`;

async function load(organizationId: string) {
  const read = ++latestRead;
  try {
    const page = OrganizationDecoder.sharedLogins(await answer(loginsPath(organizationId)));
    if (read !== latestRead) return;
    settings.set(page);
    settingsError.set(null);
  } catch (error) {
    if (read === latestRead) settingsError.set(errorText(error, failed));
  }
}

async function createLogin(organizationId: string) {
  creating.set(true);
  createError.set(null);
  try {
    const login = OrganizationDecoder.sharedLogin(
      await answer(loginsPath(organizationId), "POST", { name: newName(), origin: newOrigin(), botIds: [] }),
    );
    adding.set(false);
    selected.set(login.id);
    void load(organizationId);
  } catch (error) {
    createError.set(errorText(error, failed));
  } finally {
    creating.set(false);
  }
}

/** What one login lets you do: choose the agents that may use it, revoke its session, delete it. */
function LoginActions(props: { organizationId: string; login: SharedLogin; agents: SharedLoginAgent[] }) {
  const editing = signal<"agents" | "revoke" | "remove" | null>(null);
  const picked = signal<string[]>(props.login.botIds);
  const pending = signal(false);
  const error = signal<string | null>(null);
  const edit = (action: "agents" | "revoke" | "remove" | null) => {
    error.set(null);
    picked.set(props.login.botIds);
    editing.set(action);
  };
  const submit = async () => {
    const action = editing();
    const path = `${loginsPath(props.organizationId)}/${encodeURIComponent(props.login.id)}`;
    pending.set(true);
    error.set(null);
    try {
      if (action === "agents") await answer(`${path}/agents`, "PUT", { botIds: picked(), expectedBotIds: props.login.botIds });
      if (action === "revoke") await answer(`${path}/session`, "DELETE");
      if (action === "remove") await answer(path, "DELETE");
      editing.set(null);
      void load(props.organizationId);
    } catch (cause) {
      error.set(errorText(cause, failed));
    } finally {
      pending.set(false);
    }
  };
  return (
    <View class="mt-3 gap-3">
      <Text class="text-[13px] text-muted-foreground">{props.login.origin}</Text>
      <If
        when={editing()}
        else={
          <View class="flex-row flex-wrap items-center justify-between gap-2">
            <View class="flex-row flex-wrap gap-2">
              <If when={props.login.hasSession}>
                <TextButton label="Revoke session" variant="ghost" onPress={() => edit("revoke")} />
              </If>
              <TextButton label="Delete login" variant="ghost" onPress={() => edit("remove")} />
            </View>
            <TextButton label="Manage access" variant="ghost" onPress={() => edit("agents")} />
          </View>
        }
      >
        <View class="gap-4">
          <If when={editing() === "agents"}>
            <View class="gap-2" accessibilityLabel="Allowed agents">
              <Text class="text-foreground">Allowed agents</Text>
              <Each of={props.agents} key={(agent) => agent.id}>
                {(agent) => (
                  <Checkbox
                    checked={picked().includes(agent().id)}
                    disabled={pending()}
                    onChange={({ checked }) =>
                      picked.update((all) => (checked ? [...all, agent().id] : all.filter((id) => id !== agent().id)))
                    }
                    accessibilityLabel={agent().name}
                    class="flex-row items-center gap-3"
                    indicatorClass="size-5 items-center justify-center rounded-sm border border-input checked:border-primary checked:bg-primary"
                    indicator={
                      <If when={picked().includes(agent().id)}>
                        <Icon name="check" size={14} tone="primary-foreground" />
                      </If>
                    }
                  >
                    <Text class="text-foreground">{agent().name}</Text>
                  </Checkbox>
                )}
              </Each>
            </View>
          </If>
          <If when={editing() === "revoke"}>
            <Text class="text-foreground">Remove this saved session?</Text>
          </If>
          <If when={editing() === "remove"}>
            <Text class="text-foreground">Delete this shared login and its session?</Text>
          </If>
          <If when={error()}>
            {(message) => (
              <Text role="alert" class="text-[13px] text-destructive">
                {message()}
              </Text>
            )}
          </If>
          <View class="flex-row justify-end gap-2">
            <TextButton label="Cancel" variant="ghost" disabled={pending()} onPress={() => edit(null)} />
            <TextButton
              label={editing() === "agents" ? "Save access" : editing() === "revoke" ? "Revoke session" : "Delete login"}
              variant={editing() === "agents" ? "primary" : "destructive"}
              disabled={pending()}
              onPress={() => void submit()}
            />
          </View>
        </View>
      </If>
    </View>
  );
}

/** The shared logins page: its logins, then the form or button that adds one. */
export function OrganizationVaultSettings(props: { organizationId: string; onBack: () => void }) {
  settings.set(null);
  settingsError.set(null);
  adding.set(false);
  selected.set(null);
  void load(props.organizationId);
  return (
    <View class="gap-4" testID="organization-vault">
      <SettingsPageHeader title="Shared logins" onBack={props.onBack} />
      <If when={settingsError()}>{(message) => <Notice>{message()}</Notice>}</If>
      <If when={settings() === null && settingsError() === null}>
        <Spinner />
      </If>
      <If when={settings()?.logins.length}>
        <SettingsGroup>
          <Each of={settings()?.logins ?? []} key={(login) => `${login.id}:${login.botIds.join()}`}>
            {(login, index) => (
              <View class={`px-4 py-3 ${index() === 0 ? "" : "border-t border-border"}`}>
                <Button
                  selected={selected() === login().id}
                  onPress={() => selected.set(selected() === login().id ? null : login().id)}
                  class="w-full flex-row items-center justify-between gap-4"
                >
                  <Text class="text-foreground">{login().name}</Text>
                  <Text class="text-[13px] text-muted-foreground">{login().hasSession ? "Session saved" : "No session"}</Text>
                </Button>
                <If when={selected() === login().id}>
                  <LoginActions organizationId={props.organizationId} login={login()} agents={settings()?.agents ?? []} />
                </If>
              </View>
            )}
          </Each>
        </SettingsGroup>
      </If>
      <If
        when={adding()}
        else={
          <If when={settings()?.signInAvailable}>
            <View class="items-start">
              <TextButton
                label="Add login"
                variant="secondary"
                onPress={() => {
                  createError.set(null);
                  newName.set("");
                  newOrigin.set("");
                  adding.set(true);
                }}
              />
            </View>
          </If>
        }
      >
        <View class="gap-4">
          <Field label="Name">
            <Input maxLength={100} disabled={creating()} value={newName()} onChange={({ value }) => newName.set(value)} />
          </Field>
          <Field label="Website">
            <Input
              maxLength={2048}
              keyboardType="url"
              autoCapitalize="none"
              disabled={creating()}
              value={newOrigin()}
              onChange={({ value }) => newOrigin.set(value)}
            />
          </Field>
          <If when={createError()}>
            {(message) => (
              <Text role="alert" class="text-[13px] text-destructive">
                {message()}
              </Text>
            )}
          </If>
          <View class="flex-row justify-end gap-2">
            <TextButton label="Cancel" variant="ghost" disabled={creating()} onPress={() => adding.set(false)} />
            <TextButton
              label="Add login"
              variant="primary"
              disabled={creating() || !newName().trim() || !newOrigin().trim()}
              onPress={() => void createLogin(props.organizationId)}
            />
          </View>
        </View>
      </If>
      <If when={settings() && !settings()?.signInAvailable && !adding()}>
        <Text class="text-[13px] text-muted-foreground">Protected sign-in is unavailable.</Text>
      </If>
    </View>
  );
}
