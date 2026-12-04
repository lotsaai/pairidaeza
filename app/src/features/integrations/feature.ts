import { onConfirmed } from "../../lib/ops";
import { layers } from "../shell";
import { IntegrationsModal } from "./pages/Integrations";
import { integrationsOverlay } from "./route";

// A bot made from a template opens in its chat, so the overlay it was made in closes.
onConfirmed("integrations", "bot.create", () => integrationsOverlay.close());

layers.add("integrations", [IntegrationsModal]);
