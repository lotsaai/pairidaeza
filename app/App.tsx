// The composition root: puts together what each feature adds to the others, then mounts the window.
import "./assets/fonts/IBMPlexSans[wdth,wght].ttf";
import "./assets/fonts/IBMPlexSerif-Regular.ttf";
import "./assets/fonts/IBMPlexMono-Regular.ttf";
import { batch, mount } from "nsh";
import type { Bootstrap } from "pairidaeza/native";
import { clearTranscripts } from "./src/lib/transcripts";
import { accountLayers, accountSettings, accountSettingsHeaders, loadChosenOrganization, SignedOut } from "./src/features/account";
import { approvalsSettings, loadApprovals } from "./src/features/approvals";
import { artifactsRoutes, loadArtifacts, loadArtifactsViewMode } from "./src/features/artifacts";
import { botsSearch, loadBotDocuments, NewBotDialog } from "./src/features/bots";
import { computerSettings, loadComputer } from "./src/features/computer";
import {
  conversationsLayers,
  conversationsRoutes,
  conversationsSearch,
  loadActivityMode,
  loadChatNavigation,
  loadSidebarFolds,
  openChat,
} from "./src/features/conversations";
import { integrationsLayers, loadIntegrations } from "./src/features/integrations";
import { loadMemory, memorySettings } from "./src/features/memory";
import { loadModels, modelsSettings } from "./src/features/models";
import { loadPreferences, loadSidebarDensity, preferencesSettings, useAppearance } from "./src/features/preferences";
import { SearchPalette } from "./src/features/search";
import { SettingsModal, settingsSearch } from "./src/features/settings";
import { Root } from "./src/features/shell";
import { loadSkills, skillsLayers } from "./src/features/skills";
import { spacesLayers } from "./src/features/spaces";
import { updatesSettings } from "./src/features/updates";
import { loadUsage, usageSettings } from "./src/features/usage";
import { loadVault, vaultSettings } from "./src/features/vault";
import { loadVoice, voiceSettings } from "./src/features/voice";

const settingsSections = [
  preferencesSettings,
  modelsSettings,
  approvalsSettings,
  vaultSettings,
  memorySettings,
  voiceSettings,
  computerSettings,
  usageSettings,
  accountSettings,
  updatesSettings,
];
const searchSources = [conversationsSearch, botsSearch, settingsSearch];

const layers = [
  ...conversationsLayers,
  () => <NewBotDialog onCreated={openChat} />,
  ...spacesLayers,
  ...skillsLayers,
  ...integrationsLayers,
  ...accountLayers,
  () => <SettingsModal sections={settingsSections} headers={accountSettingsHeaders} />,
  () => <SearchPalette sources={searchSources} />,
];

/** Every store takes its part of a workspace load, after what each keeps on this device for the user is read. */
async function load(bootstrap: Bootstrap) {
  const userId = bootstrap.user.id;
  await Promise.all([
    loadChosenOrganization(userId),
    loadChatNavigation(userId),
    loadSidebarDensity(),
    loadSidebarFolds(),
    loadActivityMode(),
    loadArtifactsViewMode(),
  ]);
  batch(() => {
    clearTranscripts();
    loadBotDocuments(bootstrap);
    loadSkills(bootstrap);
    loadArtifacts(bootstrap);
    loadPreferences(bootstrap);
    loadModels(bootstrap);
    loadIntegrations(bootstrap);
    loadApprovals(bootstrap);
    loadVault(bootstrap);
    loadMemory(bootstrap);
    loadVoice(bootstrap);
    loadComputer(bootstrap);
    loadUsage(bootstrap);
  });
}

mount(() => {
  useAppearance();
  return <Root routes={{ ...conversationsRoutes, ...artifactsRoutes }} layers={layers} signedOut={SignedOut} onLoad={load} />;
});
