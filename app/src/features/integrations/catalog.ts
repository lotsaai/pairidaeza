import { signal } from "nsh";
import type { Bootstrap } from "pairidaeza/native";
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
import { mockDocument } from "../../lib/fixtures";
import { newId } from "../../lib/id";
import { loadTemplates } from "./templates-data";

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

const document = mockDocument<IntegrationsState>("integrations", (text) => IntegrationsDecoder.decode(text));
const state = signal<IntegrationsState>({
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

export function loadIntegrations(bootstrap: Bootstrap): void {
  if (document.load(bootstrap.user.id, bootstrap.documents.integrations)) state.set(bootstrap.documents.integrations.state);
  loadTemplates(bootstrap);
}

export const apps = () => state().apps;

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

const previewFixture = () => state().previewFixture;

export const plugins = () => state().plugins;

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

export const presets = () => state().presets;

const mcpDirectory = () => state().mcpDirectory;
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

const previews = () => state().previews;
export const pluginBySource = (source: string) => plugins().find((p) => p.source === source) ?? previews().find((p) => p.source === source);

/** Previews the plugin at a repo and resolves with its source once saved: the marketplace's own plugins and its fixture repo resolve (a known plugin changes nothing and confirms at once); any other repo cannot be reached and is refused. */
export async function previewPlugin(url: string): Promise<string> {
  const source = url.trim().replace(/\/$/u, "");
  const fixture = previewFixture();
  const fixtureMatches = !!fixture && source === fixture.source;
  if (!pluginBySource(source) && !fixtureMatches) throw new Error("rejected");
  if (fixture && fixtureMatches && !pluginBySource(source)) {
    let next: IntegrationsState["previews"] = [];
    await document.patch(() => ({ previews: (next = [...previews(), fixture]) }));
    state.update((s) => ({ ...s, previews: next }));
  }
  return source;
}

// Connected apps and their accounts.
const connectedIds = () => state().connectedIds;
const accounts = () => state().accounts;
export const isConnected = (id: string) => connectedIds().includes(id);
export const accountsOf = (id: string) => accounts()[id] ?? [];

export async function connectApp(id: string): Promise<void> {
  const app = appById(id);
  if (!app || isConnected(id)) return;
  let changes: Pick<IntegrationsState, "connectedIds" | "accounts">;
  await document.patch(() => (changes = { connectedIds: [...connectedIds(), id], accounts: { ...accounts(), [id]: [app.name] } }));
  state.update((s) => ({ ...s, ...changes }));
}

export async function uninstallApp(id: string): Promise<void> {
  let changes: Pick<IntegrationsState, "connectedIds" | "accounts">;
  await document.patch(() => (changes = { connectedIds: connectedIds().filter((x) => x !== id), accounts: { ...accounts(), [id]: [] } }));
  state.update((s) => ({ ...s, ...changes }));
}

export async function addAccount(id: string): Promise<void> {
  const app = appById(id);
  if (!app) return;
  let next: IntegrationsState["accounts"];
  await document.patch(() => ({ accounts: (next = { ...accounts(), [id]: [...accountsOf(id), app.name] }) }));
  state.update((s) => ({ ...s, accounts: next }));
}

let renameRevision = 0;
export async function renameAccount(id: string, index: number, label: string): Promise<void> {
  const previous = accounts();
  const next = { ...previous, [id]: accountsOf(id).map((l, i) => (i === index ? label : l)) };
  const revision = ++renameRevision;
  state.update((s) => ({ ...s, accounts: next }));
  try {
    await document.patch(() => ({ accounts: accounts() }));
  } catch (error) {
    if (revision === renameRevision) state.update((s) => ({ ...s, accounts: previous }));
    throw error;
  }
}

/** Removing the last account uninstalls the app, in the same operation. */
export async function removeAccount(id: string, index: number): Promise<void> {
  let changes: Partial<IntegrationsState>;
  await document.patch(() => {
    const left = accountsOf(id).filter((_, i) => i !== index);
    changes =
      left.length === 0
        ? { connectedIds: connectedIds().filter((x) => x !== id), accounts: { ...accounts(), [id]: [] } }
        : { accounts: { ...accounts(), [id]: left } };
    return changes;
  });
  state.update((s) => ({ ...s, ...changes }));
}

const installs = () => state().installs;
export const installOf = (source: string) => installs()[source];

export async function setPart(source: string, part: PluginPart, on: boolean): Promise<void> {
  let next: IntegrationsState["installs"];
  await document.patch(() => {
    const now = installOf(source) ?? { parts: [], signedIn: [] };
    const parts = on ? [...now.parts.filter((p) => p !== part), part] : now.parts.filter((p) => p !== part);
    const { [source]: _gone, ...rest } = installs();
    next = parts.length === 0 ? rest : { ...installs(), [source]: { parts, signedIn: parts.includes("connector") ? now.signedIn : [] } };
    return { installs: next };
  });
  state.update((s) => ({ ...s, installs: next }));
}

/** Signs in to servers of a plugin in one operation: the sign-in page is the server's, so it completes with the save. */
export async function signInPlugin(source: string, servers: string[]): Promise<void> {
  let next: IntegrationsState["installs"];
  await document.patch(() => {
    const now = installOf(source);
    if (!now) return { installs: (next = installs()) };
    const signedIn = [...now.signedIn.filter((x) => !servers.includes(x)), ...servers];
    next = { ...installs(), [source]: { ...now, signedIn } };
    return { installs: next };
  });
  state.update((s) => ({ ...s, installs: next }));
}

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
const assigned = () => state().assigned;
export const isAssigned = (botId: string, source: string, server: string) => assigned().includes(`${botId}|${source}|${server}`);
export async function assign(botId: string, source: string, server: string): Promise<void> {
  if (isAssigned(botId, source, server)) return;
  let next: IntegrationsState["assigned"];
  await document.patch(() => ({ assigned: (next = [...assigned(), `${botId}|${source}|${server}`]) }));
  state.update((s) => ({ ...s, assigned: next }));
}

export const servers = () => state().servers;
export const sources = () => state().sources;

export async function addServer(name: string, endpoint: string): Promise<void> {
  if (servers().some((s) => s.endpoint === endpoint)) return;
  const server: McpServer = { id: newId(), name, endpoint };
  let next: IntegrationsState["servers"];
  await document.patch(() => ({ servers: (next = [...servers(), server]) }));
  state.update((s) => ({ ...s, servers: next }));
}

export async function addSource(name: string, kind: SourceKind, url: string): Promise<void> {
  const source: ToolSource = { id: newId(), name, kind, url };
  let next: IntegrationsState["sources"];
  await document.patch(() => ({ sources: (next = [...sources(), source]) }));
  state.update((s) => ({ ...s, sources: next }));
}

export async function removeSource(id: string): Promise<void> {
  let next: IntegrationsState["sources"];
  await document.patch(() => ({ sources: (next = sources().filter((x) => x.id !== id)) }));
  state.update((s) => ({ ...s, sources: next }));
}

/** Everything listed under "Your apps". */
export const appCount = () => connectedIds().length + servers().length + sources().length + connectorInstalls().length;
/** What the footer and the count button report: apps and sources in use, plugins once signed in. */
export const connectedCount = () => connectedIds().length + servers().length + sources().length + readyInstalls().length;
/** The first few connected apps, for the count button's marks. */
export const connectedMarks = () =>
  [...connectedIds().map((id) => appById(id)?.name ?? id), ...readyInstalls().map((c) => c.plugin.displayName)].slice(0, 4);
