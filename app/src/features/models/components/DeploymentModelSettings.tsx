import { signal, Text, View } from "nsh";
import { failureText } from "../../../components/FailureNote";
import { Input } from "../../../components/Input";
import { SectionHeading } from "../../../components/SectionHeading";
import { SelectField } from "../../../components/SelectField";
import { SuccessPop } from "../../../components/SuccessPop";
import { TextButton } from "../../../components/TextButton";
import { ModelError } from "./ModelError";
import { deployment, saveDeployment } from "../state";

type Draft = { provider: string; modelId: string; apiKey: string };

/**
 * An admin's choice of the model members without their own run on, and the key that pays for it. "Default" goes back to the
 * server's own. The key never comes back from the server (rakazo deployment-model-settings.tsx).
 */
export function DeploymentModelSettings() {
  const settings = deployment;
  // Null until edited, so what the server holds shows until then.
  const edited = signal<Draft | null>(null);
  const saved = signal(false);
  const pending = signal(false);
  const error = signal<string | null>(null);
  const draft = (): Draft => edited() ?? { provider: settings().provider ?? "", modelId: settings().modelId ?? "", apiKey: "" };
  const set = (patch: Partial<Draft>) => {
    saved.set(false);
    edited.set({ ...draft(), ...patch });
  };
  const provider = () => settings().providers.find((entry) => entry.id === draft().provider);
  const keySaved = () => settings().keySaved && draft().provider === settings().provider;
  // A key whose model no longer runs shows as Default, and saving that removes the key.
  const setAside = () => settings().keySaved && !settings().provider;
  const submit = () => {
    if (pending()) return;
    pending.set(true);
    error.set(null);
    void saveDeployment(draft())
      .then(
        () => {
          edited.set(null);
          saved.set(true);
        },
        (cause) => error.set(failureText(cause)),
      )
      .finally(() => pending.set(false));
  };
  return (
    // A key saved before the block stopped applying stays removable.
    <If when={settings().providers.length > 0 || settings().keySaved}>
      <View class="gap-2.5" testID="deployment-model-settings">
        <SectionHeading>Default for everyone</SectionHeading>
        <View class="gap-3">
          <View class="gap-4">
            <View class="gap-1.5">
              <Text class="text-sm font-medium text-foreground">Provider</Text>
              <SelectField
                label="Provider"
                items={[{ value: "", title: "Default" }, ...settings().providers.map((entry) => ({ value: entry.id, title: entry.name }))]}
                value={draft().provider}
                disabled={pending()}
                onChange={(next) =>
                  set({
                    provider: next,
                    modelId:
                      next === settings().provider
                        ? (settings().modelId ?? "")
                        : (settings().providers.find((entry) => entry.id === next)?.models[0]?.id ?? ""),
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
          <ModelError small message={error()} />
          <View class="flex-row items-center gap-3">
            <TextButton
              variant="primary"
              label="Save"
              loading={pending()}
              busyLabel="Saving…"
              disabled={pending() || (!edited() && !setAside())}
              onPress={submit}
            />
            <If when={saved()}>
              <SuccessPop label="Saved" />
            </If>
          </View>
        </View>
      </View>
    </If>
  );
}
