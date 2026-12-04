import { layers } from "../shell";
import { NewSpaceDialog } from "./NewSpace";
import { SpaceSettingsDialog } from "./SpaceSettings";

layers.add("spaces", [NewSpaceDialog, SpaceSettingsDialog]);
