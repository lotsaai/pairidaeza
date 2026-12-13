import { MenuRow } from "../../../components/MenuRow";
import { approvalMode } from "../../approvals";
import { MediaModelSettings } from "./MediaModelSettings";
import { ModelError } from "./ModelError";
import { ModelNotice } from "./ModelNotice";
import { ModelRoleSettings } from "./ModelRoleSettings";
import { PanelFrame } from "./PanelFrame";
import { ProvidersSection } from "./ProvidersSection";
import { SpaceBotsModelButton } from "./SpaceBotsModelButton";
import {
  addableProviders,
  choiceKey,
  computerOpened,
  connectionAt,
  error,
  isFirstConnection,
  mainChoice,
  mainSeesImages,
  notice,
  openModel,
  openProvider,
  showComputer,
} from "../state";

const panelAt = (at: string) => (connectionAt() === at ? <PanelFrame /> : null);
const mainKey = () => {
  const choice = mainChoice();
  return choice ? choiceKey(choice) : "";
};

/** The lists (ModelSettingsOverlay.tsx:365-465), with the reference's conditions; `space` edits that space's own roles. */
export function ModelsLists(props: { space?: boolean } = {}) {
  return (
    <>
      <ModelError message={error() && !connectionAt() ? error() : null} />
      <ModelNotice message={!connectionAt() ? notice() : null} />
      <ModelRoleSettings
        modelRole="main"
        title="Main model"
        hideHeading={isFirstConnection()}
        defaultLabel={isFirstConnection() ? "Connect a model" : "Choose a model"}
        providers={addableProviders()}
        onManage={(id) => openProvider(id)}
        onManageModel={(choice) => openModel(choice.credentialId, choice.modelId, null)}
        panel={panelAt("main")}
        thinking
        // Waits for the main role so its first key is what was already saved.
        headerAction={!isFirstConnection() ? <SpaceBotsModelButton mainModelKey={mainKey()} /> : undefined}
        primaryMenuItems={showComputer() ? undefined : <MenuRow label="Computer-use model…" onSelect={() => computerOpened.set(true)} />}
      />
      {/* The approval model only judges actions in Auto (ModelSettingsOverlay.tsx:410). */}
      <If when={!isFirstConnection() && approvalMode() === "auto"}>
        <ModelRoleSettings
          modelRole="approval"
          title="Approval model"
          defaultLabel="Choose a model"
          providers={addableProviders()}
          onManage={(id) => openProvider(id)}
          onManageModel={(choice) => openModel(choice.credentialId, choice.modelId, null)}
          panel={panelAt("approval")}
        />
      </If>
      <If when={!isFirstConnection() && showComputer()}>
        <ModelRoleSettings
          modelRole="computer"
          title="Computer-use model"
          defaultLabel={mainSeesImages() ? "Same as main model" : "Choose a model that can see the screen"}
          providers={addableProviders()}
          onManage={(id) => openProvider(id)}
          onManageModel={(choice) => openModel(choice.credentialId, choice.modelId, null)}
          panel={panelAt("computer")}
        />
      </If>
      {/* No space has media models of its own here; Providers are the account's (ModelSettingsOverlay.tsx:454). */}
      <If when={!isFirstConnection() && !props.space}>
        <MediaModelSettings />
      </If>
      <If when={!isFirstConnection() && !props.space}>
        <ProvidersSection panel={panelAt("providers:add")} />
      </If>
    </>
  );
}
