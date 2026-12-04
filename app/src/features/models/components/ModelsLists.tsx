import { MenuRow } from "../../../components/MenuRow";
import { approvalMode } from "../../approvals";
import { DeploymentModelSettings } from "./DeploymentModelSettings";
import { MediaModelSettings } from "./MediaModelSettings";
import { ModelError } from "./ModelError";
import { ModelNotice } from "./ModelNotice";
import { ModelRoleSettings } from "./ModelRoleSettings";
import { OrganizationModelSettings } from "./OrganizationModelSettings";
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
  me,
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

/** The lists: roles, providers and what an admin sets for everyone (ModelSettingsOverlay.tsx:377). */
export function ModelsLists() {
  // The approval model only judges actions in Auto, so it shows only then (ModelSettingsOverlay.tsx:197).
  return (
    <>
      <ModelError message={error() && !connectionAt() ? error() : null} />
      <ModelNotice message={!connectionAt() ? notice() : null} />
      <OrganizationModelSettings />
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
        headerAction={!me().needsModel ? <SpaceBotsModelButton mainModelKey={mainKey()} /> : undefined}
        primaryMenuItems={showComputer() ? undefined : <MenuRow label="Computer-use model…" onSelect={() => computerOpened.set(true)} />}
      />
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
      <If when={!isFirstConnection()}>
        <MediaModelSettings />
      </If>
      <If when={!isFirstConnection()}>
        <ProvidersSection panel={panelAt("providers:add")} />
      </If>
      <If when={me().isAdmin}>
        <DeploymentModelSettings />
      </If>
    </>
  );
}
