import { searchSources } from "../search";
import { layers } from "../shell";
import { NewBotDialog } from "./pages/NewBot";
import { newBotOpen } from "./panel";

searchSources.add("bots", [
  {
    order: 30,
    entries: () => [{ item: { id: "action:new-bot", label: "New bot", group: "Actions" }, choose: () => newBotOpen.set(true) }],
  },
]);
layers.add("bots", [NewBotDialog]);
