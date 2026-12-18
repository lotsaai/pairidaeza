import { resource, signal, Text, View } from "nsh";
import { AlertDialog } from "../../../components/AlertDialog";
import { Pressable } from "../../../components/Pressable";
import { AppMenu } from "../../../components/AppMenu";
import { failureText } from "../../../components/FailureNote";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { MenuRow } from "../../../components/MenuRow";
import { SelectField } from "../../../components/SelectField";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { TextButton } from "../../../components/TextButton";
import { ModelError } from "./ModelError";
import { OrganizationFormField } from "./OrganizationFormField";
import { allProviders, noOrganization, OPENAI_COMPATIBLE, readOrganizationModels, saveOrganization } from "../state";

const API_KEY_MIN_LENGTH = 8;

export function OrganizationModelsSettings(props: { organizationId: string; onBack: () => void }) {
  const read = resource(
    () => props.organizationId,
    (id, { signal: abort }) => readOrganizationModels(id, abort),
  );
  const organization = () => read() ?? noOrganization;
  const adding = signal(false);
  const provider = signal<string | null>(null);
  const baseUrl = signal("");
  const modelId = signal("");
  const label = signal("");
  const key = signal("");
  const pending = signal(false);
  const error = signal<string | null>(null);
  const loadFailure = () => {
    const cause = read.error();
    return cause === undefined ? null : failureText(cause);
  };
  const save = async (change: Parameters<typeof saveOrganization>[1]) => {
    if (pending()) return false;
    pending.set(true);
    error.set(null);
    try {
      await saveOrganization(props.organizationId, change);
      read.refetch();
      return true;
    } catch (cause) {
      error.set(failureText(cause));
      return false;
    } finally {
      pending.set(false);
    }
  };
  const remove = async (entry: { id: string; label: string }) => {
    const result = await AlertDialog.show({
      title: `Remove ${entry.label} for everyone in the organization?`,
      actions: [
        { label: "Cancel", role: "cancel", id: "cancel" },
        { label: "Remove", role: "destructive", id: "yes" },
      ],
    });
    if (result.action === "yes") void save({ kind: "remove", id: entry.id });
  };
  const submit = () => {
    const chosen = provider();
    if (
      !chosen ||
      !modelId().trim() ||
      !label().trim() ||
      key().trim().length < API_KEY_MIN_LENGTH ||
      (chosen === OPENAI_COMPATIBLE && !baseUrl().trim())
    )
      return;
    void save({
      kind: "create",
      provider: chosen,
      modelId: modelId().trim(),
      label: label().trim(),
      apiKey: key().trim(),
      ...(chosen === OPENAI_COMPATIBLE ? { baseUrl: baseUrl().trim() } : {}),
    }).then((saved) => {
      if (saved) adding.set(false);
    });
  };
  return (
    <View class="gap-4" testID="organization-models">
      <SettingsPageHeader title="Models" onBack={props.onBack} />
      <ModelError message={error() ?? loadFailure()} />
      <If when={organization().connections.length > 0 || !adding()}>
        <View class="overflow-hidden rounded-xl border border-border">
          <Each of={organization().connections} key={(entry) => entry.id}>
            {(entry, index) => (
              <View class={`min-h-[52px] flex-row items-center gap-2.5 py-2 ps-3 pe-2 ${index() === 0 ? "" : "border-t border-border"}`}>
                <Text class="min-w-0 flex-1 truncate text-base text-foreground">{entry().label}</Text>
                <AppMenu align="end" trigger={<IconButton icon="more-horizontal" label={`${entry().label} options`} />}>
                  <MenuRow label="Remove" destructive onSelect={() => void remove(entry())} />
                </AppMenu>
              </View>
            )}
          </Each>
          <If when={!adding()}>
            <View class={organization().connections.length > 0 ? "border-t border-border" : ""}>
              <Pressable
                variant="addRow"
                accessibilityLabel="Add model"
                disabled={pending()}
                onPress={() => {
                  error.set(null);
                  adding.set(true);
                }}
                class="w-full flex-row items-center gap-2"
              >
                <Icon name="plus" size={16} tone="muted-foreground" />
                <Text class="text-sm text-muted-foreground group-hover:text-foreground">Add model</Text>
              </Pressable>
            </View>
          </If>
        </View>
      </If>
      <If when={adding()}>
        <View class="gap-4 rounded-xl border border-border p-4">
          <View class="gap-1.5">
            <Text class="text-sm font-medium text-foreground">Provider</Text>
            <SelectField
              label="Provider"
              items={allProviders()
                .filter((item) => !item.baseUrl)
                .map((item) => ({ value: item.id, title: item.name }))}
              value={provider()}
              onChange={(value) => provider.set(value)}
              searchable
            />
          </View>
          <If when={provider() === OPENAI_COMPATIBLE}>
            <OrganizationFormField label="Base URL" value={baseUrl()} onChange={(value) => baseUrl.set(value)} />
          </If>
          <OrganizationFormField label="Model ID" value={modelId()} onChange={(value) => modelId.set(value)} />
          <OrganizationFormField label="Name" value={label()} onChange={(value) => label.set(value)} />
          <OrganizationFormField label="API key" masked value={key()} onChange={(value) => key.set(value)} />
          <View class="flex-row justify-end gap-2">
            <TextButton variant="ghost" label="Cancel" disabled={pending()} onPress={() => adding.set(false)} />
            <TextButton variant="primary" label="Add model" disabled={pending() || !provider()} onPress={submit} />
          </View>
        </View>
      </If>
    </View>
  );
}
