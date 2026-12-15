// The account Models page's data and form state, over the server's model
// routes (catalog, connections and roles, each connection's listed models, probe, sign-in).
import { batch, cleanup, computed, effect, signal, untracked } from "nsh";
import { AlertDialog } from "nsh/base";
import { failureText } from "../../components/FailureNote";
import { toast } from "../../components/Toast";
import { RequestError, send } from "../../lib/auth";
import { answer, errorText } from "../../lib/requests";
import type { HeaderRow } from "./components/ModelHeadersEditor";
import type {
  AccountModels,
  DeploymentModelSettings as DeploymentModel,
  ModelApiProtocol as ApiProtocol,
  ModelCatalog,
  ModelCatalogModel,
  ModelChoice as Choice,
  ModelConnection as Connection,
  ModelDisconnectPreview as DisconnectPreview,
  ModelMedia as Media,
  ModelMediaOption as MediaOption,
  ModelOAuthBegin,
  ModelOrganization as Organization,
  ModelProvider as Provider,
  ModelRoleModel as RoleModel,
  ModelRoles,
  ModelRoleView as RoleView,
  ModelRoutingField as RoutingField,
  ModelSettings,
  ModelSetup,
  ModelSignInSetup as SignInSetup,
  ModelThinkingLevel as ThinkingLevel,
} from "pairidaeza/native";
import { ModelsDecoder, SpaceDecoder } from "pairidaeza/native";
import { allBots, updateBot } from "../bots";
import { currentSpaceId, spaceById } from "../spaces";
import { newId } from "../../lib/id";

export type ModelRole = keyof ModelRoles;
export type { RoleModel };

const emptyRole: RoleView = { primary: null, backups: [] };
const catalogData = signal<ModelCatalog>({ providers: [], presets: [] });
const account = signal<AccountModels>({ connections: [], roles: { main: emptyRole, approval: emptyRole, computer: emptyRole } });
/** The models each provider listed for one of the caller's connections to it, by provider. */
const listed = signal<ReadonlyMap<string, ModelCatalogModel[]>>(new Map());
const probed = signal<string[]>([]);

/** What runs for the caller in the current space while no bot runs its own model; null until read. */
const setupData = signal<ModelSetup | null>(null);
export const modelSetup = () => setupData();
/** Nothing the caller could run starts a run: no main model of theirs and no deployment default. */
export const needsModel = () => setupData()?.needsModel === true;
/** Reads what runs for the caller in the current space. */
export async function loadSetup() {
  const space = currentSpaceId();
  if (!space) return;
  setupData.set(ModelsDecoder.setup(await answer(`/api/v1/spaces/${encodeURIComponent(space)}/model-setup`)));
}
/** The current space, changing only when another space is current, not each time the spaces are read again. */
const setupSpace = computed(() => currentSpaceId());
/** Reads what runs for the caller again each time the current space changes, for as long as the calling component lives: the workspace load starts before the spaces are read, so a read there would find no space. */
export function useModelSetup(): void {
  effect(() => {
    if (setupSpace()) void untracked(() => loadSetup()).catch(() => {});
  });
}

/** The models each role may choose, from the server's catalog and the caller's connections: approval has its
 * own list, every other role the main one. */
const roleModelsData = signal<{ main: RoleModel[]; approval: RoleModel[] }>({ main: [], approval: [] });
export const roleCatalog = (role: ModelRole): RoleModel[] =>
  role === "approval"
    ? roleModelsData().approval
    : role === "computer"
      ? roleModelsData().main.filter((entry) => entry.images !== false)
      : roleModelsData().main;
/** Reads the models each role may choose again. */
export async function loadRoleModels() {
  const read = async (role: "main" | "approval") => ModelsDecoder.roleModels(await answer(`/api/v1/me/model-roles/${role}/models`));
  const [main, approval] = await Promise.all([read("main"), read("approval")]);
  batch(() => {
    roleModelsData.set({ main, approval });
    roleModelsRead.set(true);
  });
}
const roleModelsRead = signal(false);
/** The connections, the models they run and what runs for the caller are all read, so a bot's model can be shown and saved without
 * clearing what is unknown. */
export const modelsReady = () => catalogRead() === "loaded" && setupData() !== null && roleModelsRead();

/** Lists the models of each provider the caller holds a key for, from one connection of it (decision 2: listed live). */
async function listConnections(connections: readonly Connection[]) {
  const keyed = connections.filter((entry) => entry.hasKey && entry.provider !== OPENAI_COMPATIBLE);
  const answers = await Promise.all(
    [...new Map(keyed.map((entry) => [entry.provider, entry])).values()].map(async (entry) => {
      try {
        const text = await answer(`/api/v1/me/models/${encodeURIComponent(entry.id)}/models`);
        return [entry.provider, ModelsDecoder.listed(text, entry.provider)] as const;
      } catch {
        // A provider that does not answer offers its recommended model only.
        return null;
      }
    }),
  );
  listed.set(new Map(answers.filter((entry) => entry !== null)));
}

/** The space whose own role choices the page edits; null for the account's. */
const roleSpace = signal<string | null>(null);
const spaceModelsPath = (space: string) => `/api/v1/spaces/${encodeURIComponent(space)}/models`;

/** Reads the caller's connections and role choices again, with what their providers list, the models each role may choose and what
 * runs for them; a space's own roles, and whether its main model reads images, replace the account's while the page edits that space. */
export async function refreshAccount() {
  const next = ModelsDecoder.account(await answer("/api/v1/me/models"));
  const space = roleSpace();
  if (space) {
    const own = SpaceDecoder.models(await answer(spaceModelsPath(space)));
    const { seesImages: _, ...rest } = next;
    account.set({ ...rest, roles: own.roles, ...(own.seesImages === undefined ? {} : { seesImages: own.seesImages }) });
  } else account.set(next);
  await Promise.all([listConnections(next.connections), loadRoleModels(), loadSetup(), loadMedia().catch(() => {})]);
}

/** Edits space `space`'s own models for as long as the calling component lives; the account's show again after. */
export function useSpaceModels(space: string): void {
  roleSpace.set(space);
  void refreshAccount();
  cleanup(() => {
    roleSpace.set(null);
    void refreshAccount();
  });
}

/** Whether space `space` has its own models for the caller: its models route
 * answers the space's own roles with that flag. */
export async function spaceHasOwnModels(space: string, abort?: AbortSignal): Promise<boolean> {
  return SpaceDecoder.models(await answer(spaceModelsPath(space), "GET", undefined, abort)).overridden;
}

let loads = 0;
/** Whether the catalog read is under way, failed or answered, for names that wait on it. */
const catalogRead = signal<"loading" | "failed" | "loaded">("loading");
export const catalogStatus = () => catalogRead();
/** Reads the catalog, the caller's connections and roles, and what each connection's provider lists. */
export function loadModels(): void {
  const load = ++loads;
  void Promise.all([answer("/api/v1/models/catalog"), answer("/api/v1/me/models")]).then(
    async ([catalogText, accountText]) => {
      if (load !== loads) return;
      const next = ModelsDecoder.account(accountText);
      batch(() => {
        catalogData.set(ModelsDecoder.catalog(catalogText));
        account.set(next);
        catalogRead.set("loaded");
      });
      await listConnections(next.connections);
    },
    () => {
      if (load === loads) catalogRead.set("failed");
    },
  );
  // Either one failing leaves its section as it was; the rest of the page does not wait for them.
  void loadRoleModels().catch(() => {});
  // What runs for the caller is read per space (`useModelSetup`).
  void loadMedia().catch(() => {});
  const organizationId = currentOrganizationId();
  if (organizationId) void loadOrganizationModels(organizationId).catch(() => {});
}
export const providers = () => catalogData().providers;
export const connections = () => account().connections;
export const presets = () => catalogData().presets;
export const roles = () => account().roles;
export const probeModels = () => probed();

export const OPENAI_COMPATIBLE = "openai-compatible";
/** The most backup models a role keeps. */
export const MAX_MODEL_BACKUPS = 10;
/** The longest name a connection takes. */
export const MAX_MODEL_CONNECTION_LABEL = 80;
/** How many models a list holds before it offers search. */
export const SEARCH_THRESHOLD = 10;
/** The largest context window and output tokens accepted. */
export const MAX_MODEL_CONTEXT_WINDOW = 2_147_483_647;

// ---- Catalog and names ----

export type CatalogEntry = {
  provider: string;
  providerName: string;
  id: string;
  label: string;
  placeholder?: true;
  subscriptionName?: string;
  auth?: NonNullable<Provider["auth"]>;
  oauthLabel?: string;
  signIn?: NonNullable<Provider["signIn"]>;
  signInSetup?: SignInSetup;
  routingFields?: RoutingField[];
  dataRetentionControl?: true;
  images?: boolean;
  live?: true;
  thinkingLevels?: ThinkingLevel[];
};
export const catalog = computed<CatalogEntry[]>(() => {
  const head = (p: Provider): CatalogEntry => ({
    provider: p.id,
    providerName: p.name,
    id: p.model,
    label: p.label,
    ...(p.model ? {} : { placeholder: true as const }),
    ...(p.subscriptionName ? { subscriptionName: p.subscriptionName } : {}),
    ...(p.auth ? { auth: p.auth } : {}),
    ...(p.oauthLabel ? { oauthLabel: p.oauthLabel } : {}),
    ...(p.signIn ? { signIn: p.signIn } : {}),
    ...(p.signInSetup ? { signInSetup: p.signInSetup } : {}),
    ...(p.routingFields ? { routingFields: p.routingFields } : {}),
    ...(p.dataRetentionControl ? { dataRetentionControl: true as const } : {}),
  });
  const facts = (m: ModelCatalogModel) => ({
    ...(typeof m.images === "boolean" ? { images: m.images } : {}),
    ...(m.live ? { live: true as const } : {}),
    ...(m.thinkingLevels ? { thinkingLevels: m.thinkingLevels } : {}),
  });
  return providers().flatMap((p) => {
    const models = listed().get(p.id) ?? [];
    const own = models.find((m) => m.id === p.model);
    return [
      { ...head(p), ...(own ? facts(own) : {}) },
      ...models.filter((m) => m.id !== p.model).map((m) => ({ ...head(p), id: m.id, label: m.label, ...facts(m) })),
    ];
  });
});

const POPULAR = ["chatgpt", "anthropic", "openai", "openrouter", "google"];
/** Popular providers in curated order, then the rest by name. */
export function popularFirst<T>(items: readonly T[], id: (item: T) => string, name: (item: T) => string): T[] {
  const rank = (item: T) => {
    const index = POPULAR.indexOf(id(item));
    return index === -1 ? POPULAR.length : index;
  };
  return [...items].sort((a, b) => rank(a) - rank(b) || name(a).localeCompare(name(b), undefined, { sensitivity: "base" }));
}

type NameSource = { provider: string; providerName?: string; subscriptionName?: string; auth?: string };
/** What a provider is called on screen: the plan people pay for when they sign in with one, else the catalog's name. */
export function providerDisplayName(entry: NameSource, auth?: string | null): string {
  const signedIn = entry.auth === "oauth" || auth === "oauth" || auth === "sign-in";
  return (signedIn && entry.subscriptionName) || (entry.providerName ?? entry.provider);
}
/** A connection's name on screen. */
function connectionDisplayName(
  credential: Pick<Connection, "provider" | "label" | "endpointName">,
  providerName: string,
  defaultNames: readonly string[] = [],
): string {
  const provider = credential.provider === OPENAI_COMPATIBLE ? (credential.endpointName ?? providerName) : providerName;
  const label = credential.label.trim();
  const folded = label.toLowerCase();
  if (
    !label ||
    folded === credential.provider.toLowerCase() ||
    folded === providerName.toLowerCase() ||
    (credential.provider === OPENAI_COMPATIBLE && folded === OPENAI_COMPATIBLE) ||
    defaultNames.some((name) => name.toLowerCase() === folded)
  )
    return provider;
  if (folded.startsWith(provider.toLowerCase())) return label;
  return `${provider} (${label})`;
}
/** A sign-in's email label says nothing while it is the provider's only connection. */
const redundantEmail = (credential: Connection, siblings?: readonly Connection[]) =>
  Boolean(siblings) &&
  credential.authKind === "oauth" &&
  credential.label.includes("@") &&
  (siblings ?? []).filter((other) => other.provider === credential.provider).length <= 1;
/** The provider's and the connection's names on screen; a sign-in's email only when the provider has other connections. */
export function modelConnectionNames(
  entry: NameSource,
  credential?: Connection,
  siblings?: readonly Connection[],
): { providerName: string; connectionName: string } {
  const providerName = providerDisplayName(entry, credential?.authKind);
  return {
    providerName,
    connectionName:
      credential && !redundantEmail(credential, siblings)
        ? connectionDisplayName(credential, providerName, [entry.providerName ?? entry.provider])
        : providerName,
  };
}
/** "Model (OpenRouter)", folding a named connection in so it reads "Model (OpenRouter, Work)". */
export function withConnectionName(label: string, connection: string): string {
  const open = connection.endsWith(")") ? connection.lastIndexOf(" (", connection.length - 4) : -1;
  const named = open > 0 ? `${connection.slice(0, open)}, ${connection.slice(open + 2, -1)}` : connection;
  return `${label} (${named})`;
}
/** What names a provider's connections: the catalog's provider (its name, plan name and auth). */
export const providerSource = (provider: string): NameSource => {
  const head = providers().find((entry) => entry.id === provider);
  return {
    provider,
    ...(head ? { providerName: head.name } : {}),
    ...(head?.subscriptionName ? { subscriptionName: head.subscriptionName } : {}),
    ...(head?.auth ? { auth: head.auth } : {}),
  };
};

const MODEL_VERSION = /\d+(?:[.-]\d{1,2}(?![\da-z]))*/iu;
const modelVersion = (id: string): number[] => {
  const match = MODEL_VERSION.exec(id);
  return match ? match[0].split(/[.-]/u).map(Number) : [];
};
/** Models with a higher version in their id first. */
export function newestModelsFirst<T extends { id: string }>(models: readonly T[]): T[] {
  const versions = new Map(models.map((model) => [model.id, modelVersion(model.id)]));
  return [...models].sort((left, right) => {
    const a = versions.get(left.id) ?? [];
    const b = versions.get(right.id) ?? [];
    for (let index = 0; index < Math.max(a.length, b.length); index++) {
      const difference = (b[index] ?? -1) - (a[index] ?? -1);
      if (difference) return difference;
    }
    return 0;
  });
}

export type ConnectableProvider = { id: string; name: string; baseUrl?: string };
export type RoleModelOption = { provider: string; id: string; label: string; providerName: string; credentialId?: string };

export const groups = computed(() => {
  const grouped = new Map<string, [CatalogEntry, ...CatalogEntry[]]>();
  for (const entry of catalog()) {
    const existing = grouped.get(entry.provider);
    grouped.set(entry.provider, existing ? [...existing, entry] : [entry]);
  }
  return popularFirst(
    [...grouped].map(([id, entries]) => ({ id, name: providerDisplayName(entries[0]), entries })),
    (group) => group.id,
    (group) => group.name,
  );
});
/** Every provider that can be connected, connected ones included; hosted presets share the compatible provider id. */
export const allProviders = computed<ConnectableProvider[]>(() =>
  popularFirst<ConnectableProvider>(
    [
      ...groups().map((group) => ({ id: group.id, name: group.name })),
      ...(groups().some((group) => group.id === OPENAI_COMPATIBLE)
        ? presets().map((preset) => ({ id: OPENAI_COMPATIBLE, name: preset.name, baseUrl: preset.baseUrl }))
        : []),
    ],
    (entry) => entry.id,
    (entry) => entry.name,
  ),
);
export const credentialByProvider = computed(() => new Map(connections().map((entry) => [entry.provider, entry])));

/** A compatible server's base URL as saved; null for text that is not an absolute http(s) URL. */
export function normalizeBaseUrl(raw: string): string | null {
  const match = /^(https?:\/\/[^/?#\s@]+)([^?#]*)/iu.exec(raw.trim());
  if (!match) return null;
  const [, origin = "", rest = ""] = match;
  let path = rest.replace(/\/+$/u, "").replace(/\/(?:chat\/completions|completions|responses|models|embeddings)$/iu, "");
  if (!path.split("/").some((segment) => /^v\d+[a-z]*$/u.test(segment))) path = path ? `${path}/v1` : "/v1";
  return `${origin.toLowerCase()}${path}`;
}
/** Whether the typed endpoint is the saved one. */
export const savedEndpointMatches = (url: string, saved: string | null | undefined) => Boolean(saved) && normalizeBaseUrl(url) === saved;
const presetFor = (url: string | null | undefined) => {
  const normalized = normalizeBaseUrl(url ?? "");
  return normalized === null ? undefined : presets().find((preset) => preset.baseUrl === normalized);
};

/** The connection a role row runs on, in the order runs choose it: its pinned connection, else one whose saved model is this one, else
 * the provider's first, falling back to an OpenAI-compatible connection that turns the model on. */
export const connectionFor = (choice: { provider: string; modelId: string; credentialId?: string | null }): Connection | undefined => {
  if (choice.credentialId) return connections().find((entry) => entry.id === choice.credentialId);
  const owners = connections().filter((entry) => entry.provider === choice.provider);
  const selected = owners.find((entry) => entry.modelId === choice.modelId) ?? owners[0];
  if (!selected || choice.provider !== OPENAI_COMPATIBLE) return selected;
  const serves = (entry: Connection) => entry.modelId === choice.modelId || (entry.enabledModelIds ?? []).includes(choice.modelId);
  return serves(selected) ? selected : (owners.find(serves) ?? selected);
};

/** Models a role can pick, grouped by the connection that runs them: every connection of a provider offers that provider's models it
 * runs, and an OpenAI-compatible connection the models it turns on (without the
 * credit offerings and CLI connections this server does not have). */
export function roleOptions(role: ModelRole): RoleModelOption[] {
  const computerUse = role === "computer";
  const catalogOfRole = roleCatalog(role);
  const options: RoleModelOption[] = [];
  const entries = new Map<string, RoleModel[]>();
  for (const entry of catalogOfRole) {
    if (entry.provider === OPENAI_COMPATIBLE) continue;
    entries.set(entry.provider, [...(entries.get(entry.provider) ?? []), entry]);
  }
  for (const [provider, models] of entries) {
    for (const owner of connections().filter((entry) => entry.provider === provider))
      for (const entry of models) {
        if (entry.credentialIds && !entry.credentialIds.includes(owner.id)) continue;
        const names = modelConnectionNames(providerSource(provider), owner, connections());
        options.push({ provider, id: entry.id, label: entry.label, providerName: names.connectionName, credentialId: owner.id });
      }
  }
  for (const credential of connections()) {
    if (credential.provider !== OPENAI_COMPATIBLE) continue;
    const seen = new Set<string>();
    for (const raw of credential.enabledModelIds ?? [credential.modelId ?? ""]) {
      const id = raw.trim();
      if (!id || seen.has(id)) continue;
      if (computerUse && !credential.visionModelIds?.includes(id)) continue;
      seen.add(id);
      const entry = catalogOfRole.find((candidate) => candidate.provider === credential.provider && candidate.id === id);
      options.push({
        provider: OPENAI_COMPATIBLE,
        id,
        label: entry?.label ?? id,
        providerName: connectionDisplayName(credential, providerSource(OPENAI_COMPATIBLE).providerName ?? OPENAI_COMPATIBLE),
        credentialId: credential.id,
      });
    }
  }
  return options;
}
/** A role's model as the role's catalog knows it. */
export const roleEntry = (role: ModelRole, choice: { provider: string; modelId: string }) =>
  roleCatalog(role).find((entry) => entry.provider === choice.provider && entry.id === choice.modelId);
export const entryFor = (provider: string, id: string) => catalog().find((entry) => entry.provider === provider && entry.id === id);
export const sameChoice = (left: Choice, right: Choice) =>
  left.provider === right.provider && left.modelId === right.modelId && (left.credentialId ?? null) === (right.credentialId ?? null);
export const choiceKey = (choice: Choice) => JSON.stringify([choice.provider, choice.modelId, choice.credentialId ?? null]);
/** The save for a reordered list, whose first row runs. */
export function listPatch(current: RoleView, list: Choice[]): Partial<RoleView> {
  if (!current.primary) return { backups: list };
  const primary = list[0] ?? null;
  return primary && sameChoice(primary, current.primary) ? { backups: list.slice(1) } : { primary, backups: list.slice(1) };
}
/** Account settings lead with connecting a model until the account has a way to run one; a space's own settings never do. */
export const isFirstConnection = (space = false) => !space && needsModel() && connections().length === 0;

// ---- Settings forms of one model ----

export const hasOwnSettings = (credential: Connection, id: string) => Object.keys(credential.modelSettings?.[id] ?? {}).length > 0;
export const capabilitiesConfigurable = (provider: string, entry: CatalogEntry | undefined) =>
  provider === OPENAI_COMPATIBLE || !entry || entry.live === true;
export const settingsEditable = (credential: Connection, entry: CatalogEntry | undefined, id: string) =>
  credential.provider === OPENAI_COMPATIBLE ||
  entry?.live === true ||
  hasOwnSettings(credential, id) ||
  typeof credential.maxTokens === "number" ||
  typeof credential.contextWindow === "number";
const COMPATIBLE_LEVELS: ThinkingLevel[] = ["minimal", "low", "medium", "high", "xhigh", "max"];
export const compatibleLevels = (protocol: ApiProtocol | null | undefined) =>
  protocol === "anthropic-messages" ? COMPATIBLE_LEVELS.filter((level) => level !== "xhigh" && level !== "max") : COMPATIBLE_LEVELS;
export const thinkingLabel = (level: ThinkingLevel) =>
  ({ off: "Off", xhigh: "Extra high", low: "Low", medium: "Medium", high: "High", minimal: "Minimal", max: "Max" })[level];
/** The efforts a model offers on `credential`, "off" left out: an OpenAI-compatible model its endpoint's once its own settings say it
 * thinks, any other model `catalogLevels`, the levels its catalog entry lists. */
export function modelThinkingLevels(
  credential: Connection | undefined,
  catalogLevels: readonly ThinkingLevel[] | null | undefined,
  modelId: string,
): ThinkingLevel[] {
  if (credential?.provider !== OPENAI_COMPATIBLE) return (catalogLevels ?? []).filter((level) => level !== "off");
  return credentialSettings(credential, modelId).reasoning ? compatibleLevels(credential.apiProtocol) : [];
}
/** The efforts a role row's model offers on the connection that runs it. */
export const roleThinkingLevels = (
  choice: { provider: string; modelId: string; credentialId?: string | null },
  catalogLevels: readonly ThinkingLevel[] | null | undefined,
) => modelThinkingLevels(connectionFor(choice), catalogLevels, choice.modelId);
const LEVEL_ORDER: ThinkingLevel[] = ["off", "minimal", "low", "medium", "high", "xhigh", "max"];
/** The level a model thinks at on `credential` when nothing picks one: its own, else the one the connection keeps for its own model,
 * else medium; moved to the nearest of `levels`, higher first. */
export function modelDefaultThinking(credential: Connection | undefined, modelId: string, levels: readonly ThinkingLevel[]): ThinkingLevel {
  const own = credential ? credentialSettings(credential, modelId).thinkingLevel : undefined;
  const level = own ?? (credential?.modelId === modelId ? credential.thinkingLevel : null) ?? "medium";
  if (level === "off" || levels.length === 0 || levels.includes(level)) return level;
  const at = LEVEL_ORDER.indexOf(level);
  return (
    LEVEL_ORDER.slice(at).find((entry) => levels.includes(entry)) ??
    LEVEL_ORDER.slice(0, at)
      .reverse()
      .find((entry) => levels.includes(entry)) ??
    level
  );
}
/** The level a role row's model thinks at when nothing picks one. */
export const roleDefaultThinking = (choice: { provider: string; modelId: string; credentialId?: string | null }, levels: ThinkingLevel[]) =>
  modelDefaultThinking(connectionFor(choice), choice.modelId, levels);
export const settingsThinkingLevels = (credential: Connection, entry: CatalogEntry | undefined): ThinkingLevel[] => [
  "off",
  ...(entry?.thinkingLevels ?? compatibleLevels(credential.apiProtocol)).filter((level) => level !== "off"),
];
export function credentialSettings(credential: Connection, id: string): ModelSettings {
  const own = credential.modelSettings?.[id];
  const runs = credential.modelDefaults?.[id];
  return {
    ...(typeof runs?.images === "boolean" ? { images: runs.images } : {}),
    ...(own ?? {
      ...(typeof credential.maxTokens === "number" ? { maxTokens: credential.maxTokens } : {}),
      ...(typeof credential.contextWindow === "number" ? { contextWindow: credential.contextWindow } : {}),
    }),
  };
}
const served = (credential: Connection): { id: string; label: string; entry: CatalogEntry | undefined }[] =>
  credential.provider === OPENAI_COMPATIBLE
    ? (credential.enabledModelIds ?? (credential.modelId ? [credential.modelId] : [])).map((id) => ({ id, label: id, entry: undefined }))
    : catalog()
        .filter((entry) => entry.provider === credential.provider && !entry.placeholder)
        .map((entry) => ({ id: entry.id, label: entry.label, entry }));
export const connectionServes = (credential: Connection, id: string) => served(credential).some((model) => model.id === id);
/** The models on a connection whose settings someone may need; own settings first. */
export function connectionModels(credential: Connection): { id: string; label: string }[] {
  const models = served(credential)
    .filter((model) => settingsEditable(credential, model.entry, model.id))
    .map(({ id, label }) => ({ id, label, own: hasOwnSettings(credential, id) }));
  const ordered = credential.provider === OPENAI_COMPATIBLE ? models : newestModelsFirst(models);
  return [...ordered.filter((model) => model.own), ...ordered.filter((model) => !model.own)].map(({ id, label }) => ({ id, label }));
}

// ---- Connection form ----

export type SettingsPage =
  | { kind: "provider"; credentialId: string }
  | { kind: "model"; credentialId: string; modelId: string; back: SettingsPage | null };
export const page = signal<SettingsPage | null>(null);
/** Where a new connection's form opens: under a role's list, or at the end of Providers. */
export const connectionAt = signal<string | null>(null);
export const computerOpened = signal(false);
export const credentialId = signal<string | null>(null);
export const provider = signal("");
export const modelId = signal("");
export const apiKey = signal("");
export const accountId = signal("");
export const gatewayId = signal("");
export const projectId = signal("");
export const region = signal("global");
export const zeroDataRetention = signal(false);
export const baseUrl = signal("");
export const presetBaseUrl = signal<string | undefined>(undefined);
export const apiProtocol = signal<ApiProtocol>("chat-completions");
export const headerRows = signal<HeaderRow[] | null>(null);
export const enabledModelIds = signal<string[]>([]);
export const thinkingLevel = signal<ThinkingLevel | null>(null);
export const error = signal<string | null>(null);
export const pasteCode = signal("");
export const oauth = signal<ModelOAuthBegin | null>(null);
/** After a connection the slot's picker reopens on that provider's models. */
export const reopen = signal<{ role: string; slot: "primary" | number | "add"; query: string; key: number } | null>(null);

type Intent = { makeDefault: boolean; onConnected: (choice: Choice) => void };
let intent: Intent | null = null;

export const credential = () => connections().find((entry) => entry.id === credentialId());
export const modelsForProvider = () => catalog().filter((entry) => entry.provider === provider());
export const selected = () => modelsForProvider().find((entry) => entry.id === modelId()) ?? modelsForProvider()[0];
export const isOpenAiCompatible = () => provider() === OPENAI_COMPATIBLE;
export const routing = () => {
  const fields = selected()?.routingFields;
  const values: Record<RoutingField, string> = { accountId: accountId(), gatewayId: gatewayId(), projectId: projectId(), region: region() };
  const existing = credential();
  // An existing key-only connection may keep its original route until a project is supplied.
  const saved =
    fields?.includes("projectId") &&
    existing &&
    !existing.projectId &&
    !existing.region &&
    !values.projectId.trim() &&
    (!values.region.trim() || values.region.trim() === "global")
      ? fields.filter((field) => field !== "projectId" && field !== "region")
      : fields;
  return {
    needsRouting: Boolean(fields?.length),
    needsGateway: Boolean(fields?.includes("gatewayId")),
    needsProject: Boolean(fields?.includes("projectId")),
    routingReady: (saved ?? []).every((field) => /^[A-Za-z0-9_-]{1,64}$/u.test(values[field].trim())),
  };
};
export const endpointPreset = () => (isOpenAiCompatible() ? presetFor(presetBaseUrl() ?? credential()?.baseUrl) : undefined);
const matchedEndpoint = () => (isOpenAiCompatible() ? presetFor(baseUrl()) : undefined);
export const compatibleKeyRequired = () => Boolean(matchedEndpoint());
const selectedEntry = () => modelsForProvider()[0] ?? { provider: provider() };
export const selectedProviderName = () => endpointPreset()?.name ?? providerDisplayName(selectedEntry(), credential()?.authKind);
export const selectedConnectionName = () =>
  credential() ? modelConnectionNames(selectedEntry(), credential()).connectionName : selectedProviderName();
export const connectionName = (entry: Connection) =>
  modelConnectionNames(groups().find((item) => item.id === entry.provider)?.entries[0] ?? { provider: entry.provider }, entry)
    .connectionName;
export const providerLabel = (id: string) =>
  credentialByProvider().get(id)?.endpointName ?? groups().find((group) => group.id === id)?.name ?? id;
/** Providers that can still be added: not yet connected. */
export const addableProviders = () =>
  allProviders().filter((entry) =>
    entry.baseUrl
      ? !savedEndpointMatches(credentialByProvider().get(OPENAI_COMPATIBLE)?.baseUrl ?? "", entry.baseUrl)
      : !credentialByProvider().has(entry.id),
  );
export const acceptsKey = () => selected()?.auth !== "oauth";
export const subscriptionSignIn = () => selected()?.signIn !== undefined;
export const connected = () => Boolean(credential() && (!isOpenAiCompatible() || savedEndpointMatches(baseUrl(), credential()?.baseUrl)));
export const catalogThinkingLevels = () => {
  const chosen = selected();
  return !isOpenAiCompatible() && chosen ? (chosen.thinkingLevels ?? []).filter((level) => level !== "off") : [];
};
const signingIn = signal(false);
const pending = signal<"connect" | "settings" | "disconnect" | null>(null);
const probePending = signal(false);
const probeFailure = signal<string | null>(null);
export const oauthPending = () => signingIn();
export const pendingKind = () => pending();
export const busy = () => pending() !== null || signingIn();
export const probing = () => probePending();
export const probeError = () => probeFailure();
export const savedHeaderEndpointMatches = () => savedEndpointMatches(baseUrl(), credential()?.baseUrl);
export const compatibleRows = () => {
  const saved = credential();
  return [
    ...new Set([
      ...(saved?.enabledModelIds && normalizeBaseUrl(saved.baseUrl ?? "") === normalizeBaseUrl(baseUrl()) ? saved.enabledModelIds : []),
      ...enabledModelIds(),
      ...probeModels(),
    ]),
  ];
};
/** Whether a compatible server's form can connect. */
export const openAiCompatibleReady = () => {
  const rows = headerRows();
  const headersOk = rows === null || rows.every((row) => row.name.trim() !== "" && row.value.trim() !== "");
  const key = apiKey() || (credential()?.hasKey && savedEndpointMatches(baseUrl().trim(), credential()?.baseUrl) ? "stored" : "");
  return Boolean(baseUrl().trim() && (headersOk ? modelId().trim() : "") && (!compatibleKeyRequired() || key.trim()));
};
/** Saved-connection settings edited without a new key (gateway ids, data retention). */
export const settingsDirty = () => {
  const existing = credential();
  if (isOpenAiCompatible() || !existing) return false;
  const routingDirty =
    routing().needsRouting &&
    (accountId().trim() !== (existing.accountId ?? "") ||
      gatewayId().trim() !== (existing.gatewayId ?? "") ||
      projectId().trim() !== (existing.projectId ?? "") ||
      Boolean(projectId().trim() && region().trim() !== (existing.region ?? "global")));
  return routingDirty || (selected()?.dataRetentionControl === true && zeroDataRetention() !== (existing.zeroDataRetention === true));
};

/** Opens a connection (by id) or a new one for the provider; clears the key and any results. */
export function chooseProvider(next: string, preset?: string, target: string | null = null) {
  oauth.set(null);
  const existing = target ? connections().find((entry) => entry.id === target) : undefined;
  credentialId.set(existing?.id ?? null);
  const entries = catalog().filter((entry) => entry.provider === next);
  const preferred = providers().find((entry) => entry.id === next)?.model;
  const model =
    next === OPENAI_COMPATIBLE
      ? (existing?.modelId ?? "")
      : (entries.find((entry) => entry.id === existing?.modelId)?.id ??
        entries.find((entry) => entry.id === preferred)?.id ??
        entries[0]?.id ??
        "");
  provider.set(next);
  presetBaseUrl.set(preset);
  modelId.set(model);
  const compatible = next === OPENAI_COMPATIBLE;
  enabledModelIds.set(existing?.enabledModelIds ?? []);
  baseUrl.set(compatible ? (existing?.baseUrl ?? preset ?? "") : "");
  apiProtocol.set(existing?.apiProtocol ?? (compatible ? presetFor(preset)?.apiProtocol : undefined) ?? "chat-completions");
  const levels = entries.find((entry) => entry.id === model)?.thinkingLevels;
  const stored = !compatible && existing?.modelId === model ? existing.thinkingLevel : null;
  thinkingLevel.set(stored && (levels === undefined || levels.includes(stored)) && stored !== "off" ? stored : null);
  accountId.set(existing?.accountId ?? "");
  gatewayId.set(existing?.gatewayId ?? "");
  projectId.set(existing?.projectId ?? "");
  region.set(existing?.region ?? "global");
  zeroDataRetention.set(existing?.zeroDataRetention === true);
  apiKey.set("");
  headerRows.set(null);
  error.set(null);
  pasteCode.set("");
  if (compatible && baseUrl().trim()) void discoverModels();
}

/** Opens a new connection's form for a role slot or the Providers list. */
export function openConnection(next: ConnectableProvider, wanted: Intent | null, target: string | null, at: string) {
  page.set(null);
  chooseProvider(next.id, next.baseUrl, target);
  intent = {
    makeDefault: wanted?.makeDefault ?? false,
    onConnected: (choice) => {
      connectionAt.set(null);
      intent = null;
      wanted?.onConnected(choice);
    },
  };
  connectionAt.set(at);
}
export function closeConnection() {
  intent = null;
  connectionAt.set(null);
}
export function openProvider(id: string) {
  const target = connections().find((entry) => entry.id === id);
  if (!target) return;
  closeConnection();
  chooseProvider(target.provider, undefined, target.id);
  page.set({ kind: "provider", credentialId: id });
}
export function openModel(id: string, model: string, back: SettingsPage | null) {
  closeConnection();
  page.set({ kind: "model", credentialId: id, modelId: model, back });
}

export function updateBaseUrl(next: string) {
  const before = baseUrl();
  baseUrl.set(next);
  if (normalizeBaseUrl(before) === normalizeBaseUrl(next)) return;
  // A typed key belongs to the endpoint it was entered for.
  if (before.trim()) apiKey.set("");
  headerRows.set(null);
  const saved = credential();
  enabledModelIds.set(
    saved?.enabledModelIds && normalizeBaseUrl(saved.baseUrl ?? "") === normalizeBaseUrl(next) ? [...saved.enabledModelIds] : [],
  );
  error.set(null);
  if (normalizeBaseUrl(next) !== null) void discoverModels();
}
export function updateApiKey(next: string) {
  apiKey.set(next);
  listWithTypedKey();
}

let keyListRevision = 0;
let keyListTimer: number | undefined;
/** Lists the provider's models with the key being typed, once typing pauses, so the Model choice offers them before the connection is
 * saved; a key the provider refuses leaves the catalog's models offered. */
function listWithTypedKey() {
  clearTimeout(keyListTimer);
  const revision = ++keyListRevision;
  const chosen = selected();
  const key = apiKey().trim();
  if (!chosen || isOpenAiCompatible() || !acceptsKey() || key.length < 8) return;
  keyListTimer = setTimeout(() => {
    void answer("/api/v1/models/probe", "POST", { provider: chosen.provider, apiKey: key }).then(
      (text) => {
        if (revision === keyListRevision)
          listed.set(new Map([...listed(), [chosen.provider, ModelsDecoder.listed(text, chosen.provider)]]));
      },
      () => {},
    );
  }, 500);
}
export function updateApiProtocol(next: ApiProtocol) {
  apiProtocol.set(next);
  if (baseUrl().trim()) void discoverModels();
}

let probeRevision = 0;
/** Lists the models the endpoint typed answers with: with the typed key, else the saved one. */
export async function discoverModels() {
  const revision = ++probeRevision;
  const url = normalizeBaseUrl(baseUrl());
  if (url === null) return;
  probePending.set(true);
  probeFailure.set(null);
  const key = apiKey().trim();
  const saved = credential();
  try {
    const text = await answer("/api/v1/models/probe", "POST", {
      baseUrl: url,
      ...(key ? { apiKey: key } : saved?.hasKey ? { credentialId: saved.id } : {}),
    });
    if (revision === probeRevision) probed.set(ModelsDecoder.probe(text));
  } catch {
    if (revision === probeRevision) probeFailure.set("Could not reach this model server");
  } finally {
    if (revision === probeRevision) probePending.set(false);
  }
}

/** The credential a save writes: the saved one with this form's fields over it. */
function savedConnection(id: string, existing: Connection | undefined, settingsOnly: boolean): Connection {
  const compatible = isOpenAiCompatible();
  const preset = endpointPreset();
  const rows = headerRows();
  const needs = routing();
  const base: Connection = existing ?? { id, provider: provider(), label: selectedProviderName(), hasKey: false };
  const typed = apiKey().trim() !== "";
  const url = normalizeBaseUrl(baseUrl()) ?? undefined;
  const next: Connection = {
    ...base,
    hasKey: base.hasKey || typed,
    ...(typed || !existing ? { authKind: compatible ? ("openai_compatible" as const) : ("api_key" as const) } : {}),
    ...(settingsOnly ? {} : { modelId: modelId().trim() || base.modelId }),
    ...(needs.needsRouting
      ? {
          accountId: accountId().trim(),
          ...(needs.needsGateway ? { gatewayId: gatewayId().trim() } : {}),
          ...(needs.needsProject ? { projectId: projectId().trim(), region: region().trim() } : {}),
        }
      : {}),
    ...(selected()?.dataRetentionControl ? { zeroDataRetention: zeroDataRetention() } : {}),
    ...(compatible
      ? {
          baseUrl: url,
          ...(preset ? { endpointName: preset.name } : {}),
          apiProtocol: apiProtocol(),
          enabledModelIds: [...new Set([modelId().trim(), ...enabledModelIds()])].filter(Boolean),
          ...(rows === null ? {} : { headerNames: rows.map((row) => row.name.trim()) }),
        }
      : thinkingLevel() === null
        ? {}
        : { thinkingLevel: thinkingLevel() }),
  };
  return next;
}

const credentialPath = (id: string) => `/api/v1/me/credentials/${encodeURIComponent(id)}`;

/** Stores a connection server-side with its settings and, when one was typed, its key, sealed under the user's keyring; the server
 * never answers with the key. The server reads the settings it knows from the connection and ignores the rest. */
const storeConnection = async (next: Connection, key?: string) => {
  const body = {
    provider: next.provider,
    label: next.label,
    ...(next.authKind === "openai_compatible" && next.baseUrl ? { baseUrl: next.baseUrl } : {}),
    ...(key ? { apiKey: key } : {}),
    settings: next,
  };
  await answer(credentialPath(next.id), "PUT", body);
};

/** One role's change as the server takes it: what it leaves out stays as saved. */
type RolePatch = Partial<Pick<RoleView, "primary" | "backups">>;

/** Sends one role's change: the space's own while the page edits a space, else the account's, naming the space the caller is in so a
 * new main model there replaces its organization model while it follows the account. */
const storeRole = async (role: ModelRole, patch: RolePatch) => {
  const space = roleSpace();
  const path = space ? `${spaceModelsPath(space)}/${role}` : `/api/v1/me/models/${role}?spaceId=${encodeURIComponent(currentSpaceId())}`;
  await answer(path, "PUT", patch);
};

/** Saves the form: a key, a compatible endpoint or, with `settingsOnly`, a saved connection's other settings. */
export async function connectKey({ settingsOnly = false }: { settingsOnly?: boolean } = {}) {
  const chosen = selected();
  if (!chosen) return;
  const wanted = intent;
  const existing = credential();
  const id = existing?.id ?? newId();
  const next = savedConnection(id, existing, settingsOnly);
  const compatible = isOpenAiCompatible();
  const model = modelId().trim() || chosen.id;
  const choice: Choice = { provider: chosen.provider, modelId: compatible ? model : chosen.id, credentialId: id };
  error.set(null);
  pending.set(settingsOnly ? "settings" : "connect");
  try {
    const key = apiKey().trim();
    await storeConnection(next, key === "" ? undefined : key);
    if (wanted?.makeDefault && !settingsOnly) await storeRole("main", { primary: choice });
    await refreshAccount();
  } catch (cause) {
    error.set(errorText(cause, "Could not connect this provider"));
    return;
  } finally {
    pending.set(null);
  }
  credentialId.set(id);
  if (!settingsOnly) apiKey.set("");
  if (!settingsOnly) wanted?.onConnected(choice);
  // A fresh connection shows itself in the list it opened from; a save that changes no model says it saved.
  if (compatible || settingsOnly) toast("Saved");
}

/** What disconnecting takes with it, from the server's preview. */
function disconnectWarning(preview: DisconnectPreview): string {
  const parts: string[] = [];
  if (preview.mainModel && preview.otherChoice)
    parts.push("Reconnecting will not restore the main model choice or other choices that use this connection.");
  else if (preview.mainModel) parts.push("Reconnecting will not restore the main model choice that uses this connection.");
  else if (preview.otherChoice) parts.push("Reconnecting will not restore saved model choices that use this connection.");
  if (preview.usedBy.length > 0) {
    const names = preview.usedBy.join(", ");
    const more = preview.usedByTotal - preview.usedBy.length;
    parts.push(more > 0 ? `${names} and ${more} more may stop until you reconnect.` : `${names} may stop until you reconnect.`);
  } else if (preview.usedByTotal > 0) parts.push("Bots and routines that rely on this connection may stop.");
  return parts.join(" ");
}

/** The Disconnect confirmation and what follows it: its warning comes from the server's
 * preview; without one it asks the plain question. */
export async function confirmDisconnect() {
  const target = credential();
  if (!target) return;
  const name = selectedConnectionName();
  const preview = await answer(`/api/v1/me/models/disconnect-preview?credentialId=${encodeURIComponent(target.id)}`).then(
    (text) => ModelsDecoder.disconnectPreview(text),
    () => null,
  );
  const warning = preview ? disconnectWarning(preview) : "";
  const result = await AlertDialog.show({
    title: `Disconnect ${name}?`,
    description: warning ? `This removes the connection from every space. ${warning}` : "This removes the connection from every space.",
    actions: [
      { label: "Cancel", role: "cancel", id: "cancel" },
      { label: "Disconnect", role: "destructive", id: "yes" },
    ],
  });
  if (result.action !== "yes") return;
  connectionAt.set(null);
  page.set(null);
  intent = null;
  pending.set("disconnect");
  error.set(null);
  try {
    await answer(credentialPath(target.id), "DELETE");
    credentialId.set(null);
    apiKey.set("");
    thinkingLevel.set(null);
    await refreshAccount();
    toast(`Disconnected ${name}`);
  } catch (cause) {
    error.set(errorText(cause, "Could not disconnect this provider"));
  } finally {
    pending.set(null);
  }
}

/** Renames a connection. */
export async function renameConnection(id: string, label: string) {
  const existing = connections().find((item) => item.id === id);
  if (!existing) return;
  await storeConnection({ ...existing, label });
  account.update((current) => ({
    ...current,
    connections: current.connections.map((item) => (item.id === id ? { ...item, label } : item)),
  }));
}

/** One role's change: the list shows it at once and the server gets only what changed; a
 * refusal puts back what was saved and rejects with why. */
export async function saveRole(role: ModelRole, update: (current: RoleView) => RolePatch) {
  const before = roles();
  const patch = update(before[role]);
  const next = { ...before, [role]: { ...before[role], ...patch } };
  account.update((current) => ({ ...current, roles: next }));
  try {
    await storeRole(role, patch);
  } catch (cause) {
    account.update((current) => (current.roles === next ? { ...current, roles: before } : current));
    throw cause;
  }
}

/** The image and video models the caller's connections make, and the one chosen of each. */
const mediaData = signal<Media>({ image: { options: [], selected: null }, video: { options: [], selected: null } });
export const media = () => mediaData();
/** Reads the media models again. */
export async function loadMedia() {
  mediaData.set(ModelsDecoder.media(await answer("/api/v1/me/models/media")));
}
/** Chooses the model one kind of media is made with. */
export async function saveMedia(role: "image" | "video", option: MediaOption) {
  const text = await answer(`/api/v1/me/models/media/${role}`, "PUT", { credentialId: option.credentialId, modelId: option.modelId });
  mediaData.set(ModelsDecoder.media(text));
}

export async function saveModelSettings(credentialId: string, model: string, settings: ModelSettings) {
  const existing = connections().find((item) => item.id === credentialId);
  if (!existing) return;
  const next = { ...existing, modelSettings: { ...existing.modelSettings, [model]: settings } };
  await storeConnection(next);
  account.update((current) => ({
    ...current,
    connections: current.connections.map((item) => (item.id === credentialId ? next : item)),
  }));
}

/** Each organization's shared models as last read, by organization id. */
const organizationViews = signal<ReadonlyMap<string, Organization>>(new Map());
const noOrganization: Organization = { connections: [], selectedId: null, canManage: false };
/** An organization's shared models, and the one the caller runs as their main model there. */
export const organizationModels = (organizationId: string) => organizationViews().get(organizationId) ?? noOrganization;
/** The organization the current space belongs to, whose shared models its main model list offers. */
export const currentOrganizationId = () => spaceById(currentSpaceId())?.organizationId ?? "";
export const organization = () => organizationModels(currentOrganizationId());
const organizationPath = (id: string) => `/api/v1/organizations/${encodeURIComponent(id)}/models`;
/** Reads an organization's models again. */
export async function loadOrganizationModels(organizationId: string) {
  const view = ModelsDecoder.organization(await answer(organizationPath(organizationId)));
  organizationViews.update((all) => new Map([...all, [organizationId, view]]));
}

/** Adds, removes or chooses one of an organization's models. */
export async function saveOrganization(
  organizationId: string,
  change:
    | { kind: "select"; id: string | null }
    | { kind: "remove"; id: string }
    | { kind: "create"; label: string; provider: string; modelId: string; apiKey: string; baseUrl?: string },
) {
  const path = organizationPath(organizationId);
  if (change.kind === "select") await answer(`${path}/selected`, "PUT", { id: change.id });
  else if (change.kind === "remove") await answer(`${path}/${encodeURIComponent(change.id)}`, "DELETE");
  else {
    const { kind: _, ...body } = change;
    await answer(path, "POST", body);
  }
  await loadOrganizationModels(organizationId);
}

// ---- The deployment's default model: admins only ----

/** What the main role runs while the caller chose none: the deployment's default, when an admin set one. */
export const deploymentPrimary = () => account().deploymentPrimary ?? null;
const DEPLOYMENT_PATH = "/api/v1/admin/deployment-model";
const deploymentView = signal<DeploymentModel | null>(null);
/** The deployment's default as an admin last read it; null until read. */
export const deployment = () => deploymentView();
/** Reads the deployment's default; the server refuses (403) a caller who is not an admin. */
export async function loadDeployment() {
  deploymentView.set(ModelsDecoder.deployment(await answer(DEPLOYMENT_PATH)));
}
/** Sets the deployment's default, or "Default" (an empty provider) to remove it and its key; what members without their own model
 * run is part of every model read, so the caller's models are read again. */
export async function saveDeployment(draft: { provider: string; modelId: string; apiKey: string }) {
  const apiKey = draft.apiKey.trim();
  const body = draft.provider ? { provider: draft.provider, modelId: draft.modelId, ...(apiKey ? { apiKey } : {}) } : { provider: null };
  deploymentView.set(ModelsDecoder.deployment(await answer(DEPLOYMENT_PATH, "PUT", body)));
  await refreshAccount();
}

/** Bots of the current space that run a model of their own instead of the main model. */
export const botsWithOwnModel = () => allBots().filter((bot) => bot.spaceId === currentSpaceId() && bot.model !== null);
/** Bots that ignore the main model follow it again: each one's model and thinking level are cleared through its own save; answers the names of those whose save failed. */
export async function useMainModelForBots(): Promise<string[]> {
  const bots = botsWithOwnModel();
  const results = await Promise.allSettled(bots.map((bot) => updateBot(bot.id, { model: null, thinkingLevel: null })));
  return bots.filter((_, index) => results[index]?.status === "rejected").map((bot) => bot.name);
}

// ---- Subscription sign-in: the server starts it and answers with a code or a page. ----

/** The sign-in in flight: a poll or paste for any other one changes nothing. */
let signInId: string | null = null;
let pendingSignIn: { wanted: Intent | null; saved: string } | null = null;

/** The sign-in finished: the connection it saved is read back with the rest of the caller's models. */
async function signedIn(wanted: Intent | null, saved: string) {
  signInId = null;
  oauth.set(null);
  pasteCode.set("");
  await refreshAccount();
  credentialId.set(saved);
  const chosen = selected();
  if (!chosen) return;
  const choice: Choice = { provider: chosen.provider, modelId: chosen.id, credentialId: saved };
  if (wanted?.makeDefault) await saveRole("main", () => ({ primary: choice }));
  wanted?.onConnected(choice);
}

/** Reads a device-code sign-in until the person entered the code, it failed, or another one replaced it. */
function pollSignIn(id: string, wanted: Intent | null, saved: string) {
  setTimeout(() => {
    if (signInId !== id) return;
    void answer(`/api/v1/me/model-sign-ins/${encodeURIComponent(id)}`).then(
      async (text) => {
        if (signInId !== id) return;
        const state = ModelsDecoder.signInState(text);
        if (state.status === "ready") await signedIn(wanted, saved);
        else if (state.status === "error") {
          signInId = null;
          oauth.set(null);
          error.set(state.error ?? "Sign-in failed. Try again.");
        } else pollSignIn(id, wanted, saved);
      },
      (cause: Error) => {
        if (signInId !== id) return;
        signInId = null;
        oauth.set(null);
        error.set(failureText(cause));
      },
    );
  }, 2000);
}

/** Starts the selected provider's subscription sign-in: a code to enter at the provider, or its page. */
export async function beginSelectedSubscriptionSignIn() {
  const chosen = selected();
  if (!chosen?.signIn) return;
  const wanted = intent;
  const saved = credential()?.id ?? newId();
  error.set(null);
  signingIn.set(true);
  try {
    const text = await answer("/api/v1/me/model-sign-ins", "POST", {
      provider: chosen.signIn,
      credentialId: saved,
      label: credential()?.label ?? selectedProviderName(),
    });
    const begin = ModelsDecoder.signIn(text);
    signInId = begin.loginId;
    oauth.set(begin);
    if (begin.mode === "device-code") pollSignIn(begin.loginId, wanted, saved);
    pendingSignIn = { wanted, saved };
  } catch (cause) {
    error.set(failureText(cause));
  } finally {
    signingIn.set(false);
  }
}
export function cancelOAuthAttempt() {
  const id = signInId;
  signInId = null;
  pendingSignIn = null;
  oauth.set(null);
  pasteCode.set("");
  if (id) void send(`/api/v1/me/model-sign-ins/${encodeURIComponent(id)}`, "DELETE");
}
/** Sends what the person pasted back from the provider's page. */
export async function submitOAuthCode() {
  const id = signInId;
  const started = pendingSignIn;
  if (!id || !started) return;
  error.set(null);
  signingIn.set(true);
  try {
    await answer(`/api/v1/me/model-sign-ins/${encodeURIComponent(id)}/finish`, "POST", { pasted: pasteCode().trim() });
    pendingSignIn = null;
    await signedIn(started.wanted, started.saved);
  } catch (cause) {
    error.set(
      cause instanceof RequestError && cause.status === 409
        ? "That code is from another sign-in. Paste the newest one."
        : failureText(cause),
    );
  } finally {
    signingIn.set(false);
  }
}

/** Opens a connection form under a role's list; after it connects, that picker reopens on the provider's models. */
export function connectFor(role: ModelRole, slot: "primary" | number | "add", makeDefault: boolean, name: (choice: Choice) => string) {
  return (next: ConnectableProvider) =>
    openConnection(
      next,
      { makeDefault, onConnected: (choice) => reopen.set({ role, slot, query: name(choice), key: Date.now() }) },
      null,
      role,
    );
}

// ---- What the page shows from its roles ----

export const savingConnection = () => pendingKind() === "connect" || pendingKind() === "settings";
export const mainChoice = () => roles().main.primary ?? deploymentPrimary();
/** Whether the main model reads images, as the server says where runs use it; no main model counts as one that does. */
export const mainSeesImages = () => !mainChoice() || account().seesImages === true;
/** Screen work runs on the main model unless it cannot read images, so the computer-use list shows only then, once one is chosen, or when asked for from the main model's menu. */
export const showComputer = () =>
  computerOpened() || !mainSeesImages() || Boolean(roles().computer.primary || roles().computer.backups.length);
