import type { SearchSource } from "../search";
import { newBotOpen } from "./panel";

/** The palette's New bot action. */
export const botsSearch: SearchSource = {
  order: 30,
  entries: () => [{ item: { id: "action:new-bot", label: "New bot", group: "Actions" }, choose: () => newBotOpen.set(true) }],
};
export { NewBotDialog } from "./pages/NewBot";
