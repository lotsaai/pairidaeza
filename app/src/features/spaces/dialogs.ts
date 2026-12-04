// Which space dialog is open, and what follows their confirmed operations.
import { batch, signal } from "nsh";
import { onConfirmed } from "../../lib/ops";
import { setCurrentSpace, type Space } from "./state";

export const newSpaceOpen = signal(false);
/** The space whose settings are open, or null. */
export const spaceSettingsId = signal<string | null>(null);

onConfirmed<Space>("spaces", "space.create", (space) =>
  batch(() => {
    setCurrentSpace(space.id);
    newSpaceOpen.set(false);
  }),
);
for (const kind of ["space.leave", "space.delete"]) onConfirmed("spaces", kind, () => spaceSettingsId.set(null));
