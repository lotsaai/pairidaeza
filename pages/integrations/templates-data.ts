import { defineNamespace } from "../../api";

export type BotTemplate = {
  slug: string;
  name: string;
  category: string;
  integrations: string[];
  prompt: string;
  contributor: string | null;
  url: string;
};

const templatesNs = defineNamespace<{ templates: BotTemplate[] }>("templates", { templates: [] });

export const templates = templatesNs.field("templates");
