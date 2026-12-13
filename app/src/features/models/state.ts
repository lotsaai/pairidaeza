// The account Models page's data and form state: rakazo's use-model-settings.ts / use-model-connection-form.ts, over the server's
// model routes (catalog, connections and roles, each connection's listed models, probe, sign-in).
import { batch, cleanup, computed, signal } from "nsh";
import { AlertDialog } from "nsh/base";
import { failureText } from "../../components/FailureNote";
import { RequestError, send } from "../../lib/auth";
import type { HeaderRow } from "./components/ModelHeadersEditor";
import type {
  AccountModels,
  DeploymentModelSettings as DeploymentModel,
  ModelApiProtocol as ApiProtocol,
  ModelCatalog,
  ModelCatalogModel,
  ModelChoice as Choice,
  ModelConnection as Connection,
  ModelMedia as Media,
  ModelMediaOption as MediaOption,
  ModelOAuthBegin,
  ModelOrganization as Organization,
  ModelProvider as Provider,
  ModelRoles,
  ModelRoleView as RoleView,
  ModelRoutingField as RoutingField,
  ModelSettings,
  ModelSignInSetup as SignInSetup,
  ModelThinkingLevel as ThinkingLevel,
} from "pairidaeza/native";
import { ModelsDecoder, SpaceDecoder } from "pairidaeza/native";
import { allBots, updateBot } from "../bots";
import { currentSpaceId, spaceById } from "../spaces";
import { newId } from "../../lib/id";

export type ModelRole = keyof ModelRoles;

const emptyRole: RoleView = { primary: null, backups: [] };
const catalogData = signal<ModelCatalog>({ providers: [], presets: [] });
const account = signal<AccountModels>({ connections: [], roles: { main: emptyRole, approval: emptyRole, computer: emptyRole } });
/** The models each provider listed for one of the caller's connections to it, by provider. */
const listed = signal<ReadonlyMap<string, ModelCatalogModel[]>>(new Map());
const probed = signal<string[]>([]);

/** Reads a route's answer text, rejecting a refused request with its status. */
async function answer(path: string, method = "GET", body?: object): Promise<string> {
  const response = await send(path, method, body);
  if (!response.ok) throw new RequestError("http", response.status);
  return response.text();
}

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

/** The space whose own role choices the page edits (rakazo scope "space"); null for the account's. */
const roleSpace = signal<string | null>(null);
const spaceModelsPath = (space: string) => `/api/v1/spaces/${encodeURIComponent(space)}/models`;

/** Reads the caller's connections and role choices again, with what their providers list; a space's own roles replace the account's
 * while the page edits that space. */
async function refreshAccount() {
  const next = ModelsDecoder.account(await answer("/api/v1/me/models"));
  const space = roleSpace();
  account.set(space ? { ...next, roles: SpaceDecoder.models(await answer(spaceModelsPath(space))).roles } : next);
  await listConnections(next.connections);
}

/** Edits space `space`'s own models for as long as the calling component lives; the account's show again after (rakazo
 * `ModelSettingsOverlay` with scope "space"). */
export function useSpaceModels(space: string): void {
  roleSpace.set(space);
  void refreshAccount();
  cleanup(() => {
    roleSpace.set(null);
    void refreshAccount();
  });
}

let loads = 0;
/** Whether the catalog read is under way, failed or answered (react-query `isError` / `data`), for names that wait on it. */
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
/** contracts model-connections.ts MAX_MODEL_BACKUPS */
export const MAX_MODEL_BACKUPS = 10;
/** contracts model-connections.ts MAX_MODEL_CONNECTION_LABEL */
export const MAX_MODEL_CONNECTION_LABEL = 80;
/** core primitives/list-search.ts:4 MODEL_SEARCH_THRESHOLD */
export const SEARCH_THRESHOLD = 10;
/** contracts model-connections.ts MAX_MODEL_CONTEXT_WINDOW / MAX_MODEL_MAX_TOKENS: the largest accepted values. */
export const MAX_MODEL_CONTEXT_WINDOW = 2_147_483_647;

// ---- Catalog and names (contracts model-backups.ts, core model-providers.ts) ----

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
/** What a provider is called on screen: the plan people pay for when they sign in with one, else the catalog's name (model-backups.ts:48). */
export function providerDisplayName(entry: NameSource, auth?: string | null): string {
  const signedIn = entry.auth === "oauth" || auth === "oauth" || auth === "sign-in";
  return (signedIn && entry.subscriptionName) || (entry.providerName ?? entry.provider);
}
/** model-backups.ts:68 */
function connectionDisplayName(
  credential: Pick<Connection, "provider" | "label" | "endpointName">,
  providerName: string,
  defaultNames: readonly string[] = [],
): string {
  const provider = credential.provider === OPENAI_COMPATIBLE ? (credential.endpointName ?? providerName) : providerName;
  const label = credential.label.trim();
  if (!label || label === credential.provider || label === providerName || defaultNames.includes(label)) return provider;
  if (label.toLowerCase().startsWith(provider.toLowerCase())) return label;
  return `${provider} (${label})`;
}
/** model-backups.ts:82 */
export function modelConnectionNames(entry: NameSource, credential?: Connection): { providerName: string; connectionName: string } {
  const providerName = providerDisplayName(entry, credential?.authKind);
  return {
    providerName,
    connectionName: credential ? connectionDisplayName(credential, providerName, [entry.providerName ?? entry.provider]) : providerName,
  };
}

const MODEL_VERSION = /\d+(?:[.-]\d{1,2}(?![\da-z]))*/iu;
const modelVersion = (id: string): number[] => {
  const match = MODEL_VERSION.exec(id);
  return match ? match[0].split(/[.-]/u).map(Number) : [];
};
/** Models with a higher version in their id first (core model-providers.ts:589). */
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
/** Every provider that can be connected, connected ones included; hosted presets share the compatible provider id (ModelSettingsOverlay.tsx:104). */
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

/** contracts openai-compatible-ui.ts normalizeOpenAiCompatibleBaseUrl; null for text that is not an absolute http(s) URL. */
export function normalizeBaseUrl(raw: string): string | null {
  const match = /^(https?:\/\/[^/?#\s@]+)([^?#]*)/iu.exec(raw.trim());
  if (!match) return null;
  const [, origin = "", rest = ""] = match;
  let path = rest.replace(/\/+$/u, "").replace(/\/(?:chat\/completions|completions|responses|models|embeddings)$/iu, "");
  if (!path.split("/").some((segment) => /^v\d+[a-z]*$/u.test(segment))) path = path ? `${path}/v1` : "/v1";
  return `${origin.toLowerCase()}${path}`;
}
/** openai-compatible-ui.ts savedCompatibleEndpointMatches */
export const savedEndpointMatches = (url: string, saved: string | null | undefined) => Boolean(saved) && normalizeBaseUrl(url) === saved;
const presetFor = (url: string | null | undefined) => {
  const normalized = normalizeBaseUrl(url ?? "");
  return normalized === null ? undefined : presets().find((preset) => preset.baseUrl === normalized);
};

/** The connection that owns a role row (core model-providers.ts:311, by provider and pinned connection). */
export const connectionFor = (choice: Choice): Connection | undefined =>
  choice.credentialId
    ? connections().find((entry) => entry.id === choice.credentialId)
    : connections().find((entry) => entry.provider === choice.provider);

/** Models a role can pick, grouped by the connection that runs them (contracts model-backups.ts:130 connectedBackupOptions). */
export function roleOptions(role: ModelRole): RoleModelOption[] {
  const computerUse = role === "computer";
  const options: RoleModelOption[] = [];
  const entries = new Map<string, CatalogEntry[]>();
  for (const entry of catalog()) {
    if (entry.provider === OPENAI_COMPATIBLE || entry.placeholder) continue;
    entries.set(entry.provider, [...(entries.get(entry.provider) ?? []), entry]);
  }
  for (const [provider, models] of entries) {
    for (const owner of connections().filter((entry) => entry.provider === provider)) {
      for (const entry of models) {
        if (computerUse && entry.images === false) continue;
        const names = modelConnectionNames(entry, owner);
        options.push({ provider, id: entry.id, label: entry.label, providerName: names.providerName, credentialId: owner.id });
      }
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
      options.push({
        provider: OPENAI_COMPATIBLE,
        id,
        label: id,
        providerName: connectionDisplayName(credential, "openai-compatible"),
        credentialId: credential.id,
      });
    }
  }
  return options;
}
export const entryFor = (provider: string, id: string) => catalog().find((entry) => entry.provider === provider && entry.id === id);
export const sameChoice = (left: Choice, right: Choice) =>
  left.provider === right.provider && left.modelId === right.modelId && (left.credentialId ?? null) === (right.credentialId ?? null);
export const choiceKey = (choice: Choice) => JSON.stringify([choice.provider, choice.modelId, choice.credentialId ?? null]);
/** The save for a reordered list, whose first row runs (core model-role-settings.ts:138). */
export function listPatch(current: RoleView, list: Choice[]): Partial<RoleView> {
  if (!current.primary) return { backups: list };
  const primary = list[0] ?? null;
  return primary && sameChoice(primary, current.primary) ? { backups: list.slice(1) } : { primary, backups: list.slice(1) };
}
/** core model-role-settings.ts:16 */
export const isFirstConnection = () => connections().length === 0;

// ---- Settings forms of one model (core model-settings-form.ts) ----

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
/** The efforts a role's first model offers, "off" left out (core model-settings-form.ts:226). */
export function roleThinkingLevels(choice: Choice): ThinkingLevel[] {
  const credential = connectionFor(choice);
  const entry = entryFor(choice.provider, choice.modelId);
  if (credential?.provider !== OPENAI_COMPATIBLE) return (entry?.thinkingLevels ?? []).filter((level) => level !== "off");
  return credentialSettings(credential, choice.modelId).reasoning ? compatibleLevels(credential.apiProtocol) : [];
}
const LEVEL_ORDER: ThinkingLevel[] = ["off", "minimal", "low", "medium", "high", "xhigh", "max"];
/** The level a role's model thinks at when nothing picks one, moved to the nearest of `levels`, higher first (core model-settings-form.ts:278). */
export function roleDefaultThinking(choice: Choice, levels: ThinkingLevel[]): ThinkingLevel {
  const credential = connectionFor(choice);
  const own = credential ? credentialSettings(credential, choice.modelId).thinkingLevel : undefined;
  const level = own ?? (credential?.modelId === choice.modelId ? credential.thinkingLevel : null) ?? "medium";
  if (level === "off" || levels.includes(level)) return level;
  const at = LEVEL_ORDER.indexOf(level);
  return (
    LEVEL_ORDER.slice(at).find((entry) => levels.includes(entry)) ??
    LEVEL_ORDER.slice(0, at)
      .reverse()
      .find((entry) => levels.includes(entry)) ??
    level
  );
}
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
/** The models on a connection whose settings someone may need; own settings first (core model-settings-form.ts:153). */
export function connectionModels(credential: Connection): { id: string; label: string }[] {
  const models = served(credential)
    .filter((model) => settingsEditable(credential, model.entry, model.id))
    .map(({ id, label }) => ({ id, label, own: hasOwnSettings(credential, id) }));
  const ordered = credential.provider === OPENAI_COMPATIBLE ? models : newestModelsFirst(models);
  return [...ordered.filter((model) => model.own), ...ordered.filter((model) => !model.own)].map(({ id, label }) => ({ id, label }));
}

// ---- Connection form (use-model-connection-form.ts) ----

export type SettingsPage =
  | { kind: "provider"; credentialId: string }
  | { kind: "model"; credentialId: string; modelId: string; back: SettingsPage | null };
export const page = signal<SettingsPage | null>(null);
/** Where a new connection's form opens: under a role's list, or at the end of Providers (ModelSettingsOverlay.tsx:84). */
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
export const notice = signal<string | null>(null);
export const pasteCode = signal("");
export const oauth = signal<ModelOAuthBegin | null>(null);
/** After a connection the slot's picker reopens on that provider's models (ModelRoleSettings.tsx:216). */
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
  // An existing key-only connection may keep its original route until a project is supplied (contracts model-connections.ts:modelRoutingFieldsForSave).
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
/** Providers that can still be added: not yet connected (ModelSettingsOverlay.tsx:106). */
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
/** contracts openai-compatible-ui.ts openAiCompatibleConnectReady + core compatibleConnectionReady */
export const openAiCompatibleReady = () => {
  const rows = headerRows();
  const headersOk = rows === null || rows.every((row) => row.name.trim() !== "" && row.value.trim() !== "");
  const key = apiKey() || (credential()?.hasKey && savedEndpointMatches(baseUrl().trim(), credential()?.baseUrl) ? "stored" : "");
  return Boolean(baseUrl().trim() && (headersOk ? modelId().trim() : "") && (!compatibleKeyRequired() || key.trim()));
};
/** Saved-connection settings edited without a new key (gateway ids, data retention): core dataRetentionDirty, contracts modelRoutingDirty. */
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

/** Opens a connection (by id) or a new one for the provider; clears the key and any results (use-model-settings.ts:chooseProvider). */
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
  notice.set(null);
  pasteCode.set("");
  if (compatible && baseUrl().trim()) void discoverModels();
}

/** Opens a new connection's form for a role slot or the Providers list (ModelSettingsOverlay.tsx:openConnection). */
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
  notice.set(null);
  if (normalizeBaseUrl(next) !== null) void discoverModels();
}
export const updateApiKey = (next: string) => apiKey.set(next);
export function updateApiProtocol(next: ApiProtocol) {
  apiProtocol.set(next);
  if (baseUrl().trim()) void discoverModels();
}

let probeRevision = 0;
/** Lists the models the endpoint typed answers with (rakazo `models.probeOpenAiCompatible`): with the typed key, else the saved one. */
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

/** Stores a connection server-side with its settings and, when one was typed, its key, sealed under the user's keyring; the error
 * names the status only, never the key. The server reads the settings it knows from the connection and ignores the rest. */
const storeConnection = async (next: Connection, key?: string) => {
  const body = {
    provider: next.provider,
    label: next.label,
    ...(next.authKind === "openai_compatible" && next.baseUrl ? { baseUrl: next.baseUrl } : {}),
    ...(key ? { apiKey: key } : {}),
    settings: next,
  };
  const response = await send(credentialPath(next.id), "PUT", body);
  if (!response.ok) throw new Error(`Saving the model connection failed (HTTP ${response.status})`);
};

/** Drops the stored connection and the role choices it ran; the connection stays when the server refuses. */
const dropKey = async (id: string) => {
  const response = await send(credentialPath(id), "DELETE");
  if (!response.ok) throw new Error(`Deleting the model key failed (HTTP ${response.status})`);
};

/** Stores one role's models as the server keeps them: the first, then its backups. */
const storeRole = async (role: ModelRole, view: RoleView) => {
  const space = roleSpace();
  const path = space ? `${spaceModelsPath(space)}/${role}` : `/api/v1/me/models/${role}`;
  const response = await send(path, "PUT", { primary: view.primary, backups: view.backups });
  if (!response.ok) throw new Error(`Saving the ${role} model failed (HTTP ${response.status})`);
};

/** Saves the form: a key, a compatible endpoint or, with `settingsOnly`, a saved connection's other settings (use-model-settings.ts:connectKey). */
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
  notice.set(null);
  pending.set(settingsOnly ? "settings" : "connect");
  try {
    const key = apiKey().trim();
    await storeConnection(next, key === "" ? undefined : key);
    const main = wanted?.makeDefault && !settingsOnly ? { ...roles().main, primary: choice } : null;
    if (main) await storeRole("main", main);
    account.update((current) => ({
      connections: current.connections.some((item) => item.id === id)
        ? current.connections.map((item) => (item.id === id ? next : item))
        : [...current.connections, next],
      roles: main ? { ...current.roles, main } : current.roles,
    }));
    if (!existing) void listConnections(connections());
  } catch (cause) {
    error.set(failureText(cause));
    return;
  } finally {
    pending.set(null);
  }
  credentialId.set(id);
  if (!settingsOnly) apiKey.set("");
  if (!settingsOnly) wanted?.onConnected(choice);
  if (compatible || settingsOnly) notice.set("Saved.");
}

/** What disconnecting one connection takes with it (contracts model-connections.ts ModelDisconnectPreview), from the roles; the bots pinned to it are not in this document. */
function disconnectPreview(id: string) {
  const all = roles();
  const uses = (view: RoleView) => view.primary?.credentialId === id || view.backups.some((choice) => choice.credentialId === id);
  const mainModel = all.main.primary?.credentialId === id;
  const otherChoice = all.main.backups.some((choice) => choice.credentialId === id) || uses(all.approval) || uses(all.computer);
  return { mainModel, otherChoice };
}
/** i18n model-disconnect.ts modelDisconnectWarning */
export function disconnectWarning(id: string): string {
  const { mainModel, otherChoice } = disconnectPreview(id);
  if (mainModel && otherChoice) return "Reconnecting will not restore the main model choice or other choices that use this connection.";
  if (mainModel) return "Reconnecting will not restore the main model choice that uses this connection.";
  if (otherChoice) return "Reconnecting will not restore saved model choices that use this connection.";
  return "";
}

/** The Disconnect confirmation (ModelSettingsOverlay.tsx ConfirmDialog) and what follows it. */
export async function confirmDisconnect() {
  const target = credential();
  if (!target) return;
  const name = selectedConnectionName();
  const warning = disconnectWarning(target.id);
  const result = await AlertDialog.show({
    title: `Disconnect ${name}?`,
    description: warning ? `This removes the connection from every space. ${warning}` : "This removes the connection from every space.",
    actions: [
      { label: "Cancel", role: "cancel", id: "cancel" },
      { label: "Disconnect", role: "destructive", id: "yes" },
    ],
  });
  if (result.action !== "yes") return;
  pending.set("disconnect");
  error.set(null);
  notice.set(null);
  try {
    await dropKey(target.id);
    const drop = (view: RoleView): RoleView => ({
      ...view,
      primary: view.primary?.credentialId === target.id ? null : view.primary,
      backups: view.backups.filter((choice) => choice.credentialId !== target.id),
    });
    account.update((current) => ({
      connections: current.connections.filter((item) => item.id !== target.id),
      roles: { main: drop(current.roles.main), approval: drop(current.roles.approval), computer: drop(current.roles.computer) },
    }));
  } catch (cause) {
    error.set(failureText(cause));
    return;
  } finally {
    pending.set(null);
  }
  connectionAt.set(null);
  page.set(null);
  intent = null;
  credentialId.set(null);
  apiKey.set("");
  thinkingLevel.set(null);
  notice.set(`Disconnected ${name}.`);
}

/** Renames a connection (rakazo `models.rename`). */
export async function renameConnection(id: string, label: string) {
  const existing = connections().find((item) => item.id === id);
  if (!existing) return;
  await storeConnection({ ...existing, label });
  account.update((current) => ({
    ...current,
    connections: current.connections.map((item) => (item.id === id ? { ...item, label } : item)),
  }));
}

/** One role's list changes. */
export async function saveRole(role: ModelRole, update: (current: RoleView) => Partial<RoleView>) {
  const before = roles();
  const next = { ...before, [role]: { ...before[role], ...update(before[role]) } };
  account.update((current) => ({ ...current, roles: next }));
  try {
    await storeRole(role, next[role]);
  } catch (cause) {
    account.update((current) => (current.roles === next ? { ...current, roles: before } : current));
    throw cause;
  }
}

/** The image and video models the caller's connections make, and the one chosen of each (rakazo `models.media`). */
const mediaData = signal<Media>({ image: { options: [], selected: null }, video: { options: [], selected: null } });
export const media = () => mediaData();
/** Reads the media models again. */
export async function loadMedia() {
  mediaData.set(ModelsDecoder.media(await answer("/api/v1/me/models/media")));
}
/** Chooses the model one kind of media is made with (rakazo `models.setMedia`). */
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

/** Adds, removes or chooses one of an organization's models (rakazo `models.organizationConnections.*`). */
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

// ---- The deployment's default model (rakazo deployment-model-settings.tsx): admins only ----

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

/** Bots of the current space that ignore the main model (rakazo core `botsWithOwnModel`). */
export const botsWithOwnModel = () => allBots().filter((bot) => bot.spaceId === currentSpaceId() && bot.model !== null);
/** Bots that ignore the main model follow it again: each one's own model is cleared through its own save. */
export async function useMainModelForBots() {
  await Promise.all(botsWithOwnModel().map((bot) => updateBot(bot.id, { model: null })));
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

/** Starts the selected provider's subscription sign-in (rakazo `models.beginOAuth`): a code to enter at the provider, or its page. */
export async function beginSelectedSubscriptionSignIn() {
  const chosen = selected();
  if (!chosen?.signIn) return;
  const wanted = intent;
  const saved = credential()?.id ?? newId();
  notice.set(null);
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
/** Sends what the person pasted back from the provider's page (rakazo `models.completeOAuth`). */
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

// ---- What the page shows from its roles (ModelSettingsOverlay.tsx:163-170) ----

export const savingConnection = () => pendingKind() === "connect" || pendingKind() === "settings";
export const mainChoice = () => roles().main.primary ?? deploymentPrimary();
/** Whether the main model reads images: the catalog's facts of it, or the endpoint's own vision list. A model nobody can check may not see, so the list shows. */
export const mainSeesImages = () => {
  const choice = mainChoice();
  if (!choice) return true;
  const owner = connectionFor(choice);
  if (owner?.provider === OPENAI_COMPATIBLE) return owner.visionModelIds?.includes(choice.modelId) === true;
  return entryFor(choice.provider, choice.modelId)?.images === true;
};
/** Screen work runs on the main model unless it cannot read images, so the computer-use list shows only then, once one is chosen, or when asked for from the main model's menu. */
export const showComputer = () =>
  computerOpened() || !mainSeesImages() || Boolean(roles().computer.primary || roles().computer.backups.length);
