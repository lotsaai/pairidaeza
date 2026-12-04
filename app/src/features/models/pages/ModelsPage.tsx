import { View } from "nsh";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { ConnectionFooter } from "../components/ConnectionFooter";
import { ConnectionPanel } from "../components/ConnectionPanel";
import { ModelSettingsPanel } from "../components/ModelSettingsPanel";
import { ProviderPage } from "./ProviderPage";
import type { ModelConnection as Connection } from "pairidaeza/native";
import {
  connected,
  connectionModels,
  connectionName,
  connectionServes,
  entryFor,
  openModel,
  openProvider,
  page,
  selectedConnectionName,
} from "../state";

/** What the page shows in place of its lists: a connection's page, or a model's (ModelSettingsOverlay.tsx:508). */
export function ModelsPage(props: { entry: Connection }) {
  // A model its connection no longer serves falls back to the connection's page.
  const modelPage = () => {
    const shown = page();
    return shown?.kind === "model" && connectionServes(props.entry, shown.modelId) ? shown : null;
  };
  return (
    <If
      when={modelPage()}
      else={
        <ProviderPage
          title={connected() ? selectedConnectionName() : connectionName(props.entry)}
          connection={<ConnectionPanel />}
          footer={<ConnectionFooter />}
          models={connectionModels(props.entry)}
          onBack={() => page.set(null)}
          onOpenModel={(modelId) => openModel(props.entry.id, modelId, page())}
        />
      }
    >
      {(shown) => (
        <View testID="model-settings-page">
          <View class="mb-6">
            <SettingsPageHeader
              title={entryFor(props.entry.provider, shown().modelId)?.label ?? shown().modelId}
              subtitle={connectionName(props.entry)}
              onBack={() => {
                const back = shown().back;
                if (back?.kind === "provider") openProvider(back.credentialId);
                else page.set(back);
              }}
            />
          </View>
          <Each of={[`${props.entry.id}:${shown().modelId}`]} key={(id) => id}>
            {() => <ModelSettingsPanel credentialId={props.entry.id} modelId={shown().modelId} />}
          </Each>
        </View>
      )}
    </If>
  );
}
