// The composition root: loads every feature, then mounts the window.
import "./assets/fonts/IBMPlexSans[wdth,wght].ttf";
import "./assets/fonts/IBMPlexSerif-Regular.ttf";
import "./assets/fonts/IBMPlexMono-Regular.ttf";
import { mount } from "nsh";
import { Root } from "./src/features/shell";
// Importing a feature registers what it adds to the others.
import "./src/features/settings";
import "./src/features/search";
import "./src/features/conversations";
import "./src/features/bots";
import "./src/features/spaces";
import "./src/features/artifacts";
import "./src/features/skills";
import "./src/features/integrations";
import "./src/features/account";
import "./src/features/preferences";
import "./src/features/models";
import "./src/features/approvals";
import "./src/features/vault";
import "./src/features/memory";
import "./src/features/voice";
import "./src/features/computer";
import "./src/features/usage";
import "./src/features/updates";

mount(Root);
