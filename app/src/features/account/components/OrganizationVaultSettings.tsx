// An organization's shared logins: rakazo's `OrganizationVaultSettings` (apps/web/src/pages/settings/OrganizationVaultSettings.tsx).
import { signal, Text, View } from "nsh";
import { Button, Checkbox } from "nsh/base";
import { newId } from "../../../lib/id";
import { allBots } from "../../bots";
import { Field } from "../../../components/Field";
import { Icon } from "../../../components/Icon";
import { Input } from "../../../components/Input";
import { needsServer } from "../../../components/needsServer";
import { TextButton } from "../../../components/TextButton";

interface SharedLogin {
  id: string;
  name: string;
  origin: string;
  botIds: string[];
  hasSession: boolean;
}

/** The organization's shared logins. The server holds them; this build has none to read, so the list starts empty. */
const logins = signal<SharedLogin[]>([]);
/** Whether the server can sign in to a site for the organization (rakazo's `settings.data.signInAvailable`); this build has no server to ask. */
const signInAvailable = true;
const adding = signal(false);
const selected = signal<string | null>(null);
const newName = signal("");
const newOrigin = signal("");

function createLogin() {
  const name = newName().trim();
  const origin = newOrigin().trim();
  if (!name || !origin) return;
  const id = newId();
  logins.update((all) => [...all, { id, name, origin, botIds: [], hasSession: false }]);
  adding.set(false);
  selected.set(id);
}

/** What one login lets you do: sign in, choose the agents that may use it, revoke its session, delete it. */
function LoginActions(props: { login: SharedLogin }) {
  const editing = signal<"signIn" | "agents" | "revoke" | "remove" | null>(null);
  const picked = signal<string[]>(props.login.botIds);
  const fields = [
    { name: "url", label: "Sign-in page", masked: false, value: signal(props.login.origin) },
    { name: "usernameLabel", label: "Username field label", masked: false, value: signal("") },
    { name: "username", label: "Username", masked: false, value: signal("") },
    { name: "passwordLabel", label: "Password field label", masked: false, value: signal("") },
    { name: "password", label: "Password", masked: true, value: signal("") },
    { name: "submitLabel", label: "Sign-in button label", masked: false, value: signal("") },
    { name: "successHeading", label: "Heading after sign-in", masked: false, value: signal("") },
  ];
  const update = (change: Partial<SharedLogin>) =>
    logins.update((all) => all.map((login) => (login.id === props.login.id ? { ...login, ...change } : login)));
  const submit = () => {
    const action = editing();
    if (action === "signIn") {
      needsServer("Save session");
      return;
    }
    if (action === "agents") update({ botIds: picked() });
    if (action === "revoke") update({ hasSession: false });
    if (action === "remove") logins.update((all) => all.filter((login) => login.id !== props.login.id));
    editing.set(null);
  };
  return (
    <View class="mt-3 gap-3">
      <Text class="text-[13px] text-muted-foreground">{props.login.origin}</Text>
      <If
        when={editing()}
        else={
          <View class="flex-row flex-wrap gap-2">
            <If when={signInAvailable}>
              <TextButton label="Sign in" onPress={() => editing.set("signIn")} />
            </If>
            <TextButton label="Manage access" variant="ghost" onPress={() => editing.set("agents")} />
            <If when={props.login.hasSession}>
              <TextButton label="Revoke session" variant="ghost" onPress={() => editing.set("revoke")} />
            </If>
            <TextButton label="Delete login" variant="ghost" onPress={() => editing.set("remove")} />
          </View>
        }
      >
        <View class="gap-4">
          <If when={editing() === "signIn"}>
            <Each of={fields} key={(field) => field.name}>
              {(field) => (
                <Field label={field().label}>
                  <Input
                    masked={field().masked}
                    autoComplete="off"
                    autoCorrect={false}
                    value={field().value()}
                    onChange={({ value }) => field().value.set(value)}
                  />
                </Field>
              )}
            </Each>
          </If>
          <If when={editing() === "agents"}>
            <View class="gap-2">
              <Text class="text-foreground">Allowed agents</Text>
              <Each of={allBots()} key={(bot) => bot.id}>
                {(bot) => (
                  <Checkbox
                    checked={picked().includes(bot().id)}
                    onChange={({ checked }) => picked.update((all) => (checked ? [...all, bot().id] : all.filter((id) => id !== bot().id)))}
                    accessibilityLabel={bot().name}
                    class="flex-row items-center gap-3"
                    indicatorClass="size-5 items-center justify-center rounded-sm border border-input checked:border-primary checked:bg-primary"
                    indicator={
                      <If when={picked().includes(bot().id)}>
                        <Icon name="check" size={14} tone="primary-foreground" />
                      </If>
                    }
                  >
                    <Text class="text-foreground">{bot().name}</Text>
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
          <View class="flex-row gap-2">
            <TextButton
              label={
                editing() === "signIn"
                  ? "Save session"
                  : editing() === "agents"
                    ? "Save access"
                    : editing() === "revoke"
                      ? "Revoke session"
                      : "Delete login"
              }
              variant={editing() === "remove" || editing() === "revoke" ? "destructive" : "primary"}
              onPress={submit}
            />
            <TextButton label="Cancel" variant="ghost" onPress={() => editing.set(null)} />
          </View>
        </View>
      </If>
    </View>
  );
}

/** The shared logins page: its logins, then the form or button that adds one. */
export function OrganizationVaultSettings(props: { onBack: () => void }) {
  return (
    <View class="gap-4">
      <View class="items-start">
        <TextButton label="Back" variant="ghost" onPress={props.onBack} />
      </View>
      <Text role="header" class="text-base font-medium text-foreground">
        Shared logins
      </Text>
      <Each of={logins()} key={(login) => login.id}>
        {(login) => (
          <View class="rounded-lg border border-border p-3">
            <Button
              selected={selected() === login().id}
              onPress={() => selected.set(selected() === login().id ? null : login().id)}
              class="w-full flex-row items-center justify-between gap-4"
            >
              <Text class="text-foreground">{login().name}</Text>
              <Text class="text-[13px] text-muted-foreground">{login().hasSession ? "Session saved" : "No session"}</Text>
            </Button>
            <If when={selected() === login().id}>
              <LoginActions login={login()} />
            </If>
          </View>
        )}
      </Each>
      <If
        when={adding()}
        else={
          <If when={signInAvailable} else={<Text class="text-[13px] text-muted-foreground">Protected sign-in is unavailable.</Text>}>
            <View class="items-start">
              <TextButton
                label="Add login"
                onPress={() => {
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
            <Input maxLength={100} value={newName()} onChange={({ value }) => newName.set(value)} />
          </Field>
          <Field label="Website">
            <Input
              maxLength={2048}
              keyboardType="url"
              autoCapitalize="none"
              value={newOrigin()}
              onChange={({ value }) => newOrigin.set(value)}
            />
          </Field>
          <View class="flex-row gap-2">
            <TextButton label="Add login" variant="primary" disabled={!newName().trim() || !newOrigin().trim()} onPress={createLogin} />
            <TextButton label="Cancel" variant="ghost" onPress={() => adding.set(false)} />
          </View>
        </View>
      </If>
    </View>
  );
}
