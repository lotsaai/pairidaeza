import { defineNamespace } from "../../api";
import { newId } from "../../id";
import { reject } from "../../ops";

export const PLUGIN_CATEGORIES = [
  "productivity",
  "communication",
  "sales",
  "marketing",
  "finance",
  "people",
  "design",
  "code",
  "data",
  "ops",
] as const;
export type PluginCategory = (typeof PLUGIN_CATEGORIES)[number];

const categoryLabels: Record<PluginCategory, string> = {
  productivity: "Productivity",
  communication: "Communication",
  sales: "Sales & CRM",
  marketing: "Marketing",
  finance: "Finance",
  people: "Recruiting & HR",
  design: "Design",
  code: "Developer",
  data: "Data",
  ops: "Security & Ops",
};
export const categoryLabel = (name: string) => categoryLabels[name as PluginCategory] ?? name;

/** An app a bot connects to: its accounts and tools. */
export type App = { id: string; name: string; slug: string; tools: string[] };

export type Skill = { name: string; description: string; content?: string };
/** A plugin from the marketplace (or a repo previewed from GitHub): an MCP connector and/or skills. */
export type Plugin = {
  name: string;
  displayName: string;
  description: string;
  category: PluginCategory | null;
  /** Where it installs from; also its identity. */
  source: string;
  skills: Skill[];
  servers: { name: string; endpoint?: string }[];
};

/** Remote MCP services offered as one-step sources. A preset with a URL always connects there. */
export type Preset = { id: string; name: string; url?: string; urlPlaceholder?: string };

// Installed plugins: which parts they added, and which of their servers signed in.
export type PluginPart = "connector" | "skills";
type Install = { parts: PluginPart[]; signedIn: string[] };

// MCP servers added by URL, and custom tool sources.
export type McpServer = { id: string; name: string; endpoint: string };
export type SourceKind = "mcp" | "api" | "graphql";
export type Source = { id: string; name: string; kind: SourceKind; url: string };

type IntegrationsState = {
  apps: App[];
  plugins: Plugin[];
  presets: Preset[];
  servers: McpServer[];
  sources: Source[];
  /** The repo a preview of an unknown plugin can reach. */
  previewFixture: Plugin | null;
  /** What a search of the public MCP catalog finds. */
  mcpDirectory: { name: string; endpoint: string }[];
  /** Plugins the user previewed from a GitHub URL. */
  previews: Plugin[];
  connectedIds: string[];
  accounts: Record<string, string[]>;
  installs: Record<string, Install>;
  /** Servers a bot can use in a chat, as `botId|source|server`. */
  assigned: string[];
};

const integrations = defineNamespace<IntegrationsState>("integrations", {
  apps: [],
  plugins: [],
  presets: [],
  servers: [],
  sources: [],
  previewFixture: null,
  mcpDirectory: [],
  previews: [],
  connectedIds: [],
  accounts: {},
  installs: {},
  assigned: [],
});

export const apps = integrations.field("apps");

/** The apps shown first, as a grid with no heading. */
export const featuredIds = ["gmail", "google-calendar", "google-drive", "slack", "notion"];

export const appById = (id: string) => apps().find((a) => a.id === id);

/** "GMAIL_SEND_EMAIL" under Gmail reads as "Send email": the app is already the page title. */
export function toolLabel(name: string, app: App) {
  const prefix = `${app.slug}_`;
  const bare = name.toLowerCase().startsWith(prefix.toLowerCase()) ? name.slice(prefix.length) : name;
  const spaced = bare.replace(/_/g, " ").trim().toLowerCase();
  return spaced.charAt(0).toUpperCase() + spaced.slice(1);
}

const previewFixture = integrations.field("previewFixture");

export const plugins = integrations.field("plugins");

/** Brands people look for first, in order. */
const RECOMMENDED = [
  "github",
  "stripe",
  "vercel",
  "figma",
  "hubspot",
  "salesforce",
  "sentry",
  "supabase",
  "calcom",
  "zoom",
  "datadog",
  "attio",
  "intercom",
  "cloudflare",
  "neon",
  "docusign",
];
export const recommendedPlugins = () =>
  plugins()
    .filter((p) => RECOMMENDED.includes(p.name))
    .sort((a, b) => RECOMMENDED.indexOf(a.name) - RECOMMENDED.indexOf(b.name))
    .slice(0, 6);

export const presets = integrations.field("presets");

const mcpDirectory = integrations.field("mcpDirectory");
export const searchMcp = (query: string) => {
  const needle = query.trim().toLowerCase();
  return mcpDirectory().filter((r) => r.name.toLowerCase().includes(needle));
};

const words = (text: string) =>
  text
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);

/** Every query word starts a word of the text, or the text with its separators removed. */
export function matchesWordPrefixes(text: string, query: string) {
  const have = words(text);
  const compact = have.join("");
  return words(query).every((term) => compact.startsWith(term) || have.some((w) => w.startsWith(term)));
}

export const matchesPlugin = (p: Plugin, query: string) =>
  matchesWordPrefixes(
    [p.name, p.displayName, p.description, p.category ?? "", p.category ? categoryLabel(p.category) : ""].join(" "),
    query,
  );

const previews = integrations.field("previews");
export const pluginBySource = (source: string) => plugins().find((p) => p.source === source) ?? previews().find((p) => p.source === source);

/** Previews the plugin at a repo and resolves with its source once saved: the marketplace's own plugins and its fixture repo resolve (a known plugin changes nothing and confirms at once); any other repo cannot be reached and is refused. */
export function previewPlugin(url: string): Promise<string> {
  const source = url.trim().replace(/\/$/, "");
  const fixture = previewFixture();
  const fixtureMatches = fixture !== null && source === fixture.source;
  if (!pluginBySource(source) && !fixtureMatches) return reject({ kind: "plugin.preview", target: source }, "rejected");
  return integrations.run({
    kind: "plugin.preview",
    target: source,
    mode: "pessimistic",
    fields: ["previews"],
    result: source,
    apply: (s) =>
      fixture && fixtureMatches && ![...s.plugins, ...s.previews].some((p) => p.source === source)
        ? { ...s, previews: [...s.previews, fixture] }
        : s,
  });
}

// Connected apps and their accounts.
const connectedIds = integrations.field("connectedIds");
const accounts = integrations.field("accounts");
export const isConnected = (id: string) => connectedIds().includes(id);
export const accountsOf = (id: string) => accounts()[id] ?? [];

export function connectApp(id: string): Promise<void> {
  const app = appById(id);
  if (!app || isConnected(id)) return Promise.resolve();
  return integrations.run({
    kind: "app.connect",
    target: id,
    mode: "pessimistic",
    fields: ["connectedIds", "accounts"],
    apply: (s) =>
      s.connectedIds.includes(id) ? s : { ...s, connectedIds: [...s.connectedIds, id], accounts: { ...s.accounts, [id]: [app.name] } },
  });
}

export const uninstallApp = (id: string): Promise<void> =>
  integrations.run({
    kind: "app.uninstall",
    target: id,
    mode: "pessimistic",
    fields: ["connectedIds", "accounts"],
    apply: (s) => ({ ...s, connectedIds: s.connectedIds.filter((x) => x !== id), accounts: { ...s.accounts, [id]: [] } }),
  });

export function addAccount(id: string): Promise<void> {
  const app = appById(id);
  if (!app) return Promise.resolve();
  return integrations.run({
    kind: "account.add",
    target: id,
    mode: "pessimistic",
    fields: ["accounts"],
    apply: (s) => ({ ...s, accounts: { ...s.accounts, [id]: [...(s.accounts[id] ?? []), app.name] } }),
  });
}

export const renameAccount = (id: string, index: number, label: string): Promise<void> =>
  integrations.run({
    kind: "account.rename",
    target: `${id}:${index}`,
    mode: "optimistic",
    fields: ["accounts"],
    coalesce: `account.rename:${id}:${index}`,
    apply: (s) => ({ ...s, accounts: { ...s.accounts, [id]: (s.accounts[id] ?? []).map((l, i) => (i === index ? label : l)) } }),
  });

/** Removing the last account uninstalls the app, in the same operation. */
export const removeAccount = (id: string, index: number): Promise<void> =>
  integrations.run({
    kind: "account.remove",
    target: `${id}:${index}`,
    mode: "pessimistic",
    fields: ["connectedIds", "accounts"],
    apply: (s) => {
      const left = (s.accounts[id] ?? []).filter((_, i) => i !== index);
      return left.length === 0
        ? { ...s, connectedIds: s.connectedIds.filter((x) => x !== id), accounts: { ...s.accounts, [id]: [] } }
        : { ...s, accounts: { ...s.accounts, [id]: left } };
    },
  });

const installs = integrations.field("installs");
export const installOf = (source: string) => installs()[source];

export const setPart = (source: string, part: PluginPart, on: boolean): Promise<void> =>
  integrations.run({
    kind: "plugin.setPart",
    target: source,
    payload: { part },
    mode: "pessimistic",
    fields: ["installs"],
    apply: (s) => {
      const now = s.installs[source] ?? { parts: [], signedIn: [] };
      const parts = on ? [...now.parts.filter((p) => p !== part), part] : now.parts.filter((p) => p !== part);
      const { [source]: _gone, ...rest } = s.installs;
      return {
        ...s,
        installs:
          parts.length === 0 ? rest : { ...s.installs, [source]: { parts, signedIn: parts.includes("connector") ? now.signedIn : [] } },
      };
    },
  });

/** Signs in to servers of a plugin in one operation: the sign-in page is the server's, so it completes with the save. */
export const signInPlugin = (source: string, servers: string[]): Promise<void> =>
  integrations.run({
    kind: "plugin.signIn",
    target: source,
    payload: { servers },
    mode: "pessimistic",
    fields: ["installs"],
    apply: (s) => {
      const now = s.installs[source];
      if (!now) return s;
      const signedIn = [...now.signedIn.filter((x) => !servers.includes(x)), ...servers];
      return { ...s, installs: { ...s.installs, [source]: { ...now, signedIn } } };
    },
  });

const connectorInstalls = () =>
  Object.entries(installs()).flatMap(([source, install]) => {
    const plugin = pluginBySource(source);
    return plugin && install.parts.includes("connector") ? [{ plugin, install }] : [];
  });
export const connectorPlugins = () => connectorInstalls().map((c) => c.plugin);
export const needsSignIn = (plugin: Plugin) => {
  const install = installOf(plugin.source);
  return plugin.servers.some((s) => !install?.signedIn.includes(s.name));
};
const readyInstalls = () => connectorInstalls().filter(({ plugin }) => plugin.servers.length > 0 && !needsSignIn(plugin));

// Servers a bot can use in a chat.
const assigned = integrations.field("assigned");
export const isAssigned = (botId: string, source: string, server: string) => assigned().includes(`${botId}|${source}|${server}`);
export const assign = (botId: string, source: string, server: string): Promise<void> => {
  const key = `${botId}|${source}|${server}`;
  return integrations.run({
    kind: "bot.assignServer",
    target: botId,
    payload: { source, server },
    mode: "pessimistic",
    fields: ["assigned"],
    apply: (s) => (s.assigned.includes(key) ? s : { ...s, assigned: [...s.assigned, key] }),
  });
};

export const servers = integrations.field("servers");
export const sources = integrations.field("sources");

export function addServer(name: string, endpoint: string): Promise<void> {
  if (servers().some((s) => s.endpoint === endpoint)) return Promise.resolve();
  const server: McpServer = { id: newId(), name, endpoint };
  return integrations.run({
    kind: "server.add",
    target: endpoint,
    mode: "pessimistic",
    fields: ["servers"],
    apply: (s) => (s.servers.some((x) => x.endpoint === endpoint) ? s : { ...s, servers: [...s.servers, server] }),
  });
}

export function addSource(name: string, kind: SourceKind, url: string): Promise<void> {
  const source: Source = { id: newId(), name, kind, url };
  return integrations.run({
    kind: "source.add",
    mode: "pessimistic",
    fields: ["sources"],
    apply: (s) => (s.sources.some((x) => x.id === source.id) ? s : { ...s, sources: [...s.sources, source] }),
  });
}

export const removeSource = (id: string): Promise<void> =>
  integrations.run({
    kind: "source.remove",
    target: id,
    mode: "pessimistic",
    fields: ["sources"],
    apply: (s) => ({ ...s, sources: s.sources.filter((x) => x.id !== id) }),
  });

/** Everything listed under "Your apps". */
export const appCount = () => connectedIds().length + servers().length + sources().length + connectorInstalls().length;
/** What the footer and the count button report: apps and sources in use, plugins once signed in. */
export const connectedCount = () => connectedIds().length + servers().length + sources().length + readyInstalls().length;
/** The first few connected apps, for the count button's marks. */
export const connectedMarks = () =>
  [...connectedIds().map((id) => appById(id)?.name ?? id), ...readyInstalls().map((c) => c.plugin.displayName)].slice(0, 4);
