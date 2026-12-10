import { signal, Text, View } from "nsh";
import { AlertDialog } from "nsh/base";
import { AppMenu } from "../../../components/AppMenu";
import { MenuRow } from "../../../components/MenuRow";
import { SelectField } from "../../../components/SelectField";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import { ModelError } from "./ModelError";
import { OrganizationFormField } from "./OrganizationFormField";
import { allProviders, OPENAI_COMPATIBLE, organization, saveOrganization } from "../state";

/** contracts model-connections.ts ORGANIZATION_MODEL_API_KEY_MIN_LENGTH */
const API_KEY_MIN_LENGTH = 8;

/** The organization's models a Space may use, and for an admin the way to add and remove them (rakazo organization-model-settings.tsx). */
export function OrganizationModelSettings() {
  const view = organization;
  const adding = signal(false);
  const provider = signal<string | null>(null);
  const baseUrl = signal("");
  const modelId = signal("");
  const label = signal("");
  const key = signal("");
  const pending = signal(false);
  const error = signal<string | null>(null);
  const save = async (change: Parameters<typeof saveOrganization>[0]) => {
    if (pending()) return false;
    pending.set(true);
    error.set(null);
    try {
      await saveOrganization(change);
      return true;
    } catch (cause) {
      error.set(failureText(cause));
      return false;
    } finally {
      pending.set(false);
    }
  };
  const options = () => {
    const list = [
      { value: "", title: "Use saved main model" },
      ...view().connections.map((entry) => ({ value: entry.id, title: entry.label })),
    ];
    const selectedId = view().selectedId;
    return selectedId && !list.some((option) => option.value === selectedId)
      ? [...list, { value: selectedId, title: "Unavailable organization model" }]
      : list;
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
      ...(chosen === OPENAI_COMPATIBLE ? { baseUrl: baseUrl().trim() } : {}),
    }).then((saved) => {
      if (saved) adding.set(false);
    });
  };
  return (
    <If when={view().connections.length > 0 || view().selectedId || view().canManage}>
      <View class="gap-4">
        <If when={view().connections.length > 0 || view().selectedId}>
          <View class="gap-1.5">
            <Text class="text-sm font-medium text-foreground">Organization override for this Space</Text>
            <SelectField
              label="Organization override for this Space"
              items={options()}
              value={view().selectedId ?? ""}
              disabled={pending()}
              onChange={(id) => void save({ kind: "select", id: id || null })}
            />
          </View>
        </If>
        <If when={view().canManage && !adding()}>
          <View class="flex-row">
            <AppMenu trigger={<TextButton label="Manage organization models" variant="ghost" disabled={pending()} />}>
              <>
                <MenuRow label="Add organization model" onSelect={() => adding.set(true)} />
                <Each of={view().connections} key={(entry) => entry.id}>
                  {(entry) => <MenuRow label={`Remove ${entry().label}`} onSelect={() => void remove(entry())} />}
                </Each>
              </>
            </AppMenu>
          </View>
        </If>
        <If when={view().canManage && adding()}>
          <View class="gap-4">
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
            <OrganizationFormField label="Connection name" value={label()} onChange={(value) => label.set(value)} />
            <OrganizationFormField label="API key" masked value={key()} onChange={(value) => key.set(value)} />
            <View class="flex-row gap-2">
              <TextButton variant="primary" label="Add organization model" disabled={pending() || !provider()} onPress={submit} />
              <TextButton
                variant="ghost"
                label="Cancel"
                disabled={pending()}
                onPress={() => {
                  adding.set(false);
                }}
              />
            </View>
          </View>
        </If>
        <ModelError message={error()} />
      </View>
    </If>
  );
}
