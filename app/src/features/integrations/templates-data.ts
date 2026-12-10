import { signal } from "nsh";
import type { Bootstrap, BotTemplate } from "pairidaeza/native";

const items = signal<BotTemplate[]>([]);

export function loadTemplates(bootstrap: Bootstrap): void {
  items.set(bootstrap.documents.templates.state.templates);
}

export const templates = () => items();
