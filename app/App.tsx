import "./assets/fonts/IBMPlexSans[wdth,wght].ttf";
import "./assets/fonts/IBMPlexSerif-Regular.ttf";
import "./assets/fonts/IBMPlexMono-Regular.ttf";
import { mount } from "nsh";
import type { Bootstrap } from "pairidaeza/native";
import { clearTranscripts } from "./src/lib/transcripts";
import {
  AccountMenu,
  accountLayers,
  accountSettings,
  joinRoutes,
  loadChosenOrganization,
  openJoinFromAddress,
  SignedOut,
} from "./src/features/account";
import { adminRoutes, openAdminFromAddress } from "./src/features/admin";
import { approvalsSettings } from "./src/features/approvals";
import { artifactsRoutes, loadArtifactsViewMode } from "./src/features/artifacts";
import { botsSearch, NewBotDialog } from "./src/features/bots";
import { computerSettings } from "./src/features/computer";
import {
  conversationsLayers,
  conversationsRoutes,
  conversationsSearch,
  loadActivityMode,
  loadChatNavigation,
  loadSidebarFolds,
  openChat,
} from "./src/features/conversations";
import { integrationsLayers } from "./src/features/integrations";
import { memorySettings } from "./src/features/memory";
import { modelsSettings, Onboarding, openOnboardingFromAddress } from "./src/features/models";
import { labsSettings, preferencesSettings } from "./src/features/preferences";
import { SearchPalette } from "./src/features/search";
import { SettingsModal, settingsSearch } from "./src/features/settings";
import { defineRoutes, Root } from "./src/features/shell";
import { skillsLayers } from "./src/features/skills";
import { inviteRoutes, openInviteFromAddress, openSettingsFromAddress, spacesLayers, spacesSettings } from "./src/features/spaces";
import { updatesSettings } from "./src/features/updates";
import { usageSettings } from "./src/features/usage";
import { vaultSettings } from "./src/features/vault";
import { voiceSettings } from "./src/features/voice";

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
  spacesSettings,
  labsSettings,
  updatesSettings,
];
const searchSources = [conversationsSearch, botsSearch, settingsSearch(settingsSections)];

const layers = [
  ...conversationsLayers,
  () => <NewBotDialog onCreated={openChat} />,
  ...spacesLayers,
  ...skillsLayers,
  ...integrationsLayers,
  ...accountLayers,
  () => <Onboarding account={<AccountMenu mini />} onDone={openChat} />,
  () => <SettingsModal sections={settingsSections} />,
  () => <SearchPalette sources={searchSources} />,
];

async function load(bootstrap: Bootstrap) {
  const userId = bootstrap.user.id;
  await Promise.all([
    loadChosenOrganization(userId),
    loadChatNavigation(userId),
    loadSidebarFolds(),
    loadActivityMode(),
    loadArtifactsViewMode(),
  ]);
  clearTranscripts();
  openAdminFromAddress();
  openJoinFromAddress();
  openInviteFromAddress();
  openSettingsFromAddress();
  openOnboardingFromAddress();
}

defineRoutes({ ...conversationsRoutes, ...artifactsRoutes, ...adminRoutes, ...joinRoutes, ...inviteRoutes });

mount(() => {
  return <Root layers={layers} signedOut={SignedOut} onLoad={load} />;
});
