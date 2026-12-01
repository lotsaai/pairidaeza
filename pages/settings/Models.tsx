// Account Models settings: rakazo apps/web/src/pages/model-settings/ModelSettingsOverlay.tsx rendered `embedded` with scope="account".
import { Text } from "nsh";
import { ModelsLists } from "./models/ModelsLists";
import { ModelsPage } from "./models/ModelsPage";
import { catalog, connections, page } from "./models/state";

const pageCredential = () => {
  const shown = page();
  return shown ? connections().find((entry) => entry.id === shown.credentialId) : undefined;
};

export function ModelsSettings() {
  return (
    <If
      when={page() && pageCredential()}
      else={
        <If when={catalog().length > 0} else={<Text class="text-[13px] text-muted-foreground">No model catalog is available.</Text>}>
          <ModelsLists />
        </If>
      }
    >
      {(entry) => <ModelsPage entry={entry()} />}
    </If>
  );
}
