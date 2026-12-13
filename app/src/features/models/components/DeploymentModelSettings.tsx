import { signal, Text, View } from "nsh";
import { errorText } from "../../../lib/requests";
import { Input } from "../../../components/Input";
import { SectionHeading } from "../../../components/SectionHeading";
import { SelectField } from "../../../components/SelectField";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { deployment, saveDeployment } from "../state";

type Draft = { provider: string; modelId: string; apiKey: string };

/**
 * An admin's choice of the model members without their own run on, and the key that pays for it. "Default" goes back to none.
 * The key never comes back from the server (rakazo deployment-model-settings.tsx).
 */
export function DeploymentModelSettings() {
  // Null until edited, so what the server holds shows until then.
  const edited = signal<Draft | null>(null);
  const pending = signal(false);
  const draft = (): Draft => {
    const settings = deployment();
    return edited() ?? { provider: settings?.provider ?? "", modelId: settings?.modelId ?? "", apiKey: "" };
  };
  const set = (patch: Partial<Draft>) => edited.set({ ...draft(), ...patch });
  const provider = () => deployment()?.providers.find((entry) => entry.id === draft().provider);
  const keySaved = () => Boolean(deployment()?.keySaved) && draft().provider === deployment()?.provider;
  // A key whose model no longer runs shows as Default, and saving that removes the key.
  const setAside = () => Boolean(deployment()?.keySaved) && !deployment()?.provider;
  const submit = () => {
    if (pending()) return;
    pending.set(true);
    // The form is enabled again before "Saved" shows, so what the toast confirms can be changed at once.
    void saveDeployment(draft()).then(
      () => {
        pending.set(false);
        edited.set(null);
        toast("Saved");
      },
      (cause) => {
        pending.set(false);
        toast(errorText(cause, "Could not save model settings"));
      },
    );
  };
  return (
    // A key saved before the block stopped applying stays removable.
    <If when={deployment() && (deployment()?.providers.length !== 0 || deployment()?.keySaved)}>
      <View class="gap-2.5" testID="deployment-model-settings">
        <SectionHeading>Default model</SectionHeading>
        <View class="gap-3">
          <View class="gap-4">
            <View class="gap-1.5">
              <Text class="text-sm font-medium text-foreground">Provider</Text>
              <SelectField
                label="Provider"
                items={[
                  { value: "", title: "Default" },
                  ...(deployment()?.providers ?? []).map((entry) => ({ value: entry.id, title: entry.name })),
                ]}
                value={draft().provider}
                disabled={pending()}
                onChange={(next) =>
                  set({
                    provider: next,
                    modelId:
                      next === deployment()?.provider
                        ? (deployment()?.modelId ?? "")
                        : (deployment()?.providers.find((entry) => entry.id === next)?.models[0]?.id ?? ""),
                    apiKey: "",
                  })
                }
              />
            </View>
            <If when={provider()}>
              {(entry) => (
                <>
                  <View class="gap-1.5">
                    <Text class="text-sm font-medium text-foreground">API key</Text>
                    <Input
                      accessibilityLabel="API key"
                      masked
                      autoComplete="off"
                      autoCorrect={false}
                      readonly={pending()}
                      value={draft().apiKey}
                      placeholder={keySaved() ? "Saved" : undefined}
                      onChange={({ value }) => set({ apiKey: value })}
                    />
                    <If when={!keySaved() || draft().apiKey.trim()}>
                      <Text class="text-sm text-muted-foreground">
                        Use a dedicated API key and set a spending limit with your provider if available.
                      </Text>
                    </If>
                  </View>
                  <View class="gap-1.5">
                    <Text class="text-sm font-medium text-foreground">Model</Text>
                    <SelectField
                      label="Model"
                      items={entry().models.map((model) => ({ value: model.id, title: model.label }))}
                      value={draft().modelId || null}
                      disabled={pending()}
                      onChange={(next) => set({ modelId: next })}
                    />
                  </View>
                </>
              )}
            </If>
          </View>
          <View class="flex-row items-center gap-3">
            <TextButton
              variant="primary"
              label="Save"
              loading={pending()}
              busyLabel="Saving…"
              // The key is required while none is saved for this provider (deployment-model-settings.tsx:128).
              disabled={pending() || (!edited() && !setAside()) || Boolean(provider() && !keySaved() && !draft().apiKey.trim())}
              onPress={submit}
            />
          </View>
        </View>
      </View>
    </If>
  );
}
