import type {
  CatalogApp,
  CatalogPlugin,
  IntegrationsState,
  McpServer,
  PluginCategory,
  PluginPart,
  SourceKind,
  ToolSource,
} from "pairidaeza/native";
import { IntegrationsDecoder } from "pairidaeza/native";
import { defineNamespace } from "../../lib/api";
import { newId } from "../../lib/id";
import { reject } from "../../lib/ops";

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
] as const satisfies readonly PluginCategory[];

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

const integrations = defineNamespace<IntegrationsState>(
  "integrations",
  {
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
  },
  { select: (b) => b.documents.integrations, decode: (text) => IntegrationsDecoder.decode(text) },
);

export const apps = integrations.field("apps");

/** The apps shown first, as a grid with no heading. */
export const featuredIds = ["gmail", "google-calendar", "google-drive", "slack", "notion"];

export const appById = (id: string) => apps().find((a) => a.id === id);

/** "GMAIL_SEND_EMAIL" under Gmail reads as "Send email": the app is already the page title. */
export function toolLabel(name: string, app: CatalogApp) {
  const prefix = `${app.slug}_`;
  const bare = name.toLowerCase().startsWith(prefix.toLowerCase()) ? name.slice(prefix.length) : name;
  const spaced = bare.replace(/_/gu, " ").trim().toLowerCase();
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

export const matchesPlugin = (p: CatalogPlugin, query: string) =>
  matchesWordPrefixes(
    [p.name, p.displayName, p.description, p.category ?? "", p.category ? categoryLabel(p.category) : ""].join(" "),
    query,
  );

const previews = integrations.field("previews");
export const pluginBySource = (source: string) => plugins().find((p) => p.source === source) ?? previews().find((p) => p.source === source);

/** Previews the plugin at a repo and resolves with its source once saved: the marketplace's own plugins and its fixture repo resolve (a known plugin changes nothing and confirms at once); any other repo cannot be reached and is refused. */
export function previewPlugin(url: string): Promise<string> {
  const source = url.trim().replace(/\/$/u, "");
  const fixture = previewFixture();
  const fixtureMatches = !!fixture && source === fixture.source;
  if (!pluginBySource(source) && !fixtureMatches) return reject({ kind: "plugin.preview", target: source }, "rejected");
  if (!fixture || !fixtureMatches || [...plugins(), ...previews()].some((p) => p.source === source)) return Promise.resolve(source);
  return integrations.commit({ kind: "plugin.preview", target: source, values: { previews: [...previews(), fixture] }, result: source });
}

// Connected apps and their accounts.
const connectedIds = integrations.field("connectedIds");
const accounts = integrations.field("accounts");
export const isConnected = (id: string) => connectedIds().includes(id);
export const accountsOf = (id: string) => accounts()[id] ?? [];

export function connectApp(id: string): Promise<void> {
  const app = appById(id);
  if (!app || isConnected(id)) return Promise.resolve();
  return integrations.commit({
    kind: "app.connect",
    target: id,
    values: { connectedIds: [...connectedIds(), id], accounts: { ...accounts(), [id]: [app.name] } },
  });
}

export const uninstallApp = (id: string): Promise<void> =>
  integrations.commit({
    kind: "app.uninstall",
    target: id,
    values: { connectedIds: connectedIds().filter((x) => x !== id), accounts: { ...accounts(), [id]: [] } },
  });

export function addAccount(id: string): Promise<void> {
  const app = appById(id);
  if (!app) return Promise.resolve();
  return integrations.commit({
    kind: "account.add",
    target: id,
    values: { accounts: { ...accounts(), [id]: [...accountsOf(id), app.name] } },
  });
}

export const renameAccount = (id: string, index: number, label: string): Promise<void> => {
  accounts.set({ ...accounts(), [id]: accountsOf(id).map((l, i) => (i === index ? label : l)) });
  return integrations.save({ kind: "account.rename", target: `${id}:${index}`, fields: ["accounts"] });
};

/** Removing the last account uninstalls the app, in the same operation. */
export const removeAccount = (id: string, index: number): Promise<void> => {
  const left = accountsOf(id).filter((_, i) => i !== index);
  return integrations.commit({
    kind: "account.remove",
    target: `${id}:${index}`,
    values:
      left.length === 0
        ? { connectedIds: connectedIds().filter((x) => x !== id), accounts: { ...accounts(), [id]: [] } }
        : { accounts: { ...accounts(), [id]: left } },
  });
};

const installs = integrations.field("installs");
export const installOf = (source: string) => installs()[source];

export const setPart = (source: string, part: PluginPart, on: boolean): Promise<void> => {
  const now = installOf(source) ?? { parts: [], signedIn: [] };
  const parts = on ? [...now.parts.filter((p) => p !== part), part] : now.parts.filter((p) => p !== part);
  const { [source]: _gone, ...rest } = installs();
  return integrations.commit({
    kind: "plugin.setPart",
    target: source,
    payload: { op: "plugin.setPart", part },
    values: {
      installs:
        parts.length === 0 ? rest : { ...installs(), [source]: { parts, signedIn: parts.includes("connector") ? now.signedIn : [] } },
    },
  });
};

/** Signs in to servers of a plugin in one operation: the sign-in page is the server's, so it completes with the save. */
export const signInPlugin = (source: string, servers: string[]): Promise<void> => {
  const now = installOf(source);
  if (!now) return Promise.resolve();
  const signedIn = [...now.signedIn.filter((x) => !servers.includes(x)), ...servers];
  return integrations.commit({
    kind: "plugin.signIn",
    target: source,
    payload: { op: "plugin.signIn", servers },
    values: { installs: { ...installs(), [source]: { ...now, signedIn } } },
  });
};

const connectorInstalls = () =>
  Object.entries(installs()).flatMap(([source, install]) => {
    const plugin = pluginBySource(source);
    return plugin && install.parts.includes("connector") ? [{ plugin, install }] : [];
  });
export const connectorPlugins = () => connectorInstalls().map((c) => c.plugin);
export const needsSignIn = (plugin: CatalogPlugin) => {
  const install = installOf(plugin.source);
  return plugin.servers.some((s) => !install?.signedIn.includes(s.name));
};
const readyInstalls = () => connectorInstalls().filter(({ plugin }) => plugin.servers.length > 0 && !needsSignIn(plugin));

// Servers a bot can use in a chat.
const assigned = integrations.field("assigned");
export const isAssigned = (botId: string, source: string, server: string) => assigned().includes(`${botId}|${source}|${server}`);
export const assign = (botId: string, source: string, server: string): Promise<void> => {
  if (isAssigned(botId, source, server)) return Promise.resolve();
  const key = `${botId}|${source}|${server}`;
  return integrations.commit({
    kind: "bot.assignServer",
    target: botId,
    payload: { op: "bot.assignServer", source, server },
    values: { assigned: [...assigned(), key] },
  });
};

export const servers = integrations.field("servers");
export const sources = integrations.field("sources");

export function addServer(name: string, endpoint: string): Promise<void> {
  if (servers().some((s) => s.endpoint === endpoint)) return Promise.resolve();
  const server: McpServer = { id: newId(), name, endpoint };
  return integrations.commit({ kind: "server.add", target: endpoint, values: { servers: [...servers(), server] } });
}

export function addSource(name: string, kind: SourceKind, url: string): Promise<void> {
  const source: ToolSource = { id: newId(), name, kind, url };
  return integrations.commit({ kind: "source.add", values: { sources: [...sources(), source] } });
}

export const removeSource = (id: string): Promise<void> =>
  integrations.commit({ kind: "source.remove", target: id, values: { sources: sources().filter((x) => x.id !== id) } });

/** Everything listed under "Your apps". */
export const appCount = () => connectedIds().length + servers().length + sources().length + connectorInstalls().length;
/** What the footer and the count button report: apps and sources in use, plugins once signed in. */
export const connectedCount = () => connectedIds().length + servers().length + sources().length + readyInstalls().length;
/** The first few connected apps, for the count button's marks. */
export const connectedMarks = () =>
  [...connectedIds().map((id) => appById(id)?.name ?? id), ...readyInstalls().map((c) => c.plugin.displayName)].slice(0, 4);
