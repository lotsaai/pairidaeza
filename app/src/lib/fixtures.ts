// Placeholder: the fixture document the mock API serves until each feature has its own endpoints. A feature that reads or writes
// it imports this module; giving the feature its backend removes that import.
import { WorkspaceDecoder, type WorkspaceState } from "pairidaeza/native";
import { defineNamespace } from "./api";

export const fixtures = defineNamespace<WorkspaceState>(
  "workspace",
  {
    bots: [],
    chats: [],
    routines: [],
    pages: [],
    sections: [],
    spaces: [],
    organizations: [],
    activeOrganizationId: "",
    runs: [],
    skills: [],
    artifacts: [],
    preferences: {
      botStyle: "original",
      language: "",
      timezone: "",
      sendWithEnter: false,
      streamReplies: false,
      composerModelPicker: false,
      notificationSounds: false,
      showToolActivity: false,
      loadWebImages: false,
      letBotsUseComputer: false,
      autoUpdate: false,
    },
    appearance: "system",
    messages: {},
    unreadMarkers: {},
  },
  { select: (bootstrap) => bootstrap.documents.workspace, decode: (text) => WorkspaceDecoder.decode(text) },
);
