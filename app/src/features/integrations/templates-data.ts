import type { BotTemplate } from "pairidaeza/native";
import { TemplatesDecoder } from "pairidaeza/native";
import { defineNamespace } from "../../lib/api";

const templatesNs = defineNamespace(
  "templates",
  { templates: [] as BotTemplate[] },
  { select: (b) => b.documents.templates, decode: (text) => TemplatesDecoder.decode(text) },
);

export const templates = templatesNs.field("templates");
