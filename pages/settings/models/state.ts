// The account Models page's data and form state: rakazo's use-model-settings.ts / use-model-connection-form.ts, over the `models` document.
import { computed, signal } from "nsh";
import { AlertDialog } from "nsh/base";
import { defineNamespace } from "../../../api";
import type { HeaderRow } from "../../../components/settings/ModelHeadersEditor";
import type { ModelOAuthBegin, SignInSetup } from "../../../components/settings/SubscriptionSignInSteps";
import { newId } from "../../../id";
import { failedOp, isPending } from "../../../ops";

export type ThinkingLevel = "off" | "minimal" | "low" | "medium" | "high" | "xhigh" | "max";
export type ApiProtocol = "chat-completions" | "responses" | "anthropic-messages";
type RoutingField = "accountId" | "gatewayId" | "projectId" | "region";
export type ModelRole = "main" | "approval" | "computer";

/** A provider group of the catalog and its first model (contracts model-connections.ts:459 ModelCatalogEntry fields). */
export type Provider = {
  id: string;
  name: string;
  model: string;
  label: string;
  subscriptionName?: string;
  auth?: "api-key" | "oauth" | "both";
  oauthLabel?: string;
  signIn?: "device-code" | "auth-url";
  signInSetup?: SignInSetup;
  routingFields?: RoutingField[];
  dataRetentionControl?: true;
};
/** A further model of a provider. */
export type CatalogModel = { provider: string; id: string; label: string; images?: boolean; live?: true; thinkingLevels?: ThinkingLevel[] };
export type Preset = { id: string; name: string; baseUrl: string; publicModels?: boolean; apiProtocol?: ApiProtocol };
export type ModelSettings = {
  contextWindow?: number;
  maxTokens?: number;
  images?: boolean;
  maxImagesPerPrompt?: number;
  reasoning?: boolean;
  thinkingLevel?: ThinkingLevel;
};
export type Connection = {
  id: string;
  provider: string;
  label: string;
  hasKey: boolean;
  authKind?: "api_key" | "oauth" | "openai_compatible";
  reconnectRequired?: boolean;
  baseUrl?: string;
  endpointName?: string;
  apiProtocol?: ApiProtocol;
  headerNames?: string[];
  accountId?: string;
  gatewayId?: string;
  projectId?: string;
  region?: string;
  zeroDataRetention?: boolean;
  modelId?: string;
  thinkingLevel?: ThinkingLevel | null;
  maxTokens?: number;
  contextWindow?: number;
  enabledModelIds?: string[];
  visionModelIds?: string[];
  modelSettings?: Record<string, ModelSettings>;
  modelDefaults?: Record<string, ModelSettings>;
};
export type Choice = { provider: string; modelId: string; credentialId?: string; thinkingLevel?: ThinkingLevel | null };
export type RoleView = {
  primary: Choice | null;
  backups: Choice[];
  deploymentPrimary?: Choice | null;
  deploymentIncluded?: boolean;
  seesImages?: boolean;
};
export type MediaOption = { provider: string; modelId: string; label: string; credentialId: string; connectionLabel: string };
export type MediaView = { options: MediaOption[]; selected: { credentialId: string; modelId: string } | null };
type Organization = { connections: { id: string; label: string }[]; selectedId: string | null; canManage: boolean };
type Deployment = {
  provider: string | null;
  modelId: string | null;
  keySaved: boolean;
  providers: { id: string; name: string; models: { id: string; label: string }[] }[];
};

type ModelsState = {
  providers: Provider[];
  models: CatalogModel[];
  presets: Preset[];
  connections: Connection[];
  roles: Record<ModelRole, RoleView>;
  me: { needsModel: boolean; isAdmin: boolean; hostCredentialProvider: string; hostCredentialSource: string };
  /** What the server answers a sign-in with, by provider (rakazo `models.beginOAuth`). */
  signInAnswers: Record<string, ModelOAuthBegin>;
  media: { image: MediaView; video: MediaView };
  organization: Organization;
  deployment: Deployment;
  botsWithOwnModel: { id: string; name: string }[];
  probeModels: string[];
  /** What the server answers a model probe with (rakazo `models.probeOpenAiCompatible`). */
  probeAnswer: string[];
};

const emptyRole: RoleView = { primary: null, backups: [] };
const emptyMedia: MediaView = { options: [], selected: null };
const state = defineNamespace<ModelsState>("models", {
  providers: [],
  models: [],
  presets: [],
  connections: [],
  roles: { main: emptyRole, approval: emptyRole, computer: emptyRole },
  me: { needsModel: false, isAdmin: false, hostCredentialProvider: "", hostCredentialSource: "" },
  media: { image: emptyMedia, video: emptyMedia },
  organization: { connections: [], selectedId: null, canManage: false },
  deployment: { provider: null, modelId: null, keySaved: false, providers: [] },
  botsWithOwnModel: [],
  probeModels: [],
  probeAnswer: [],
  signInAnswers: {},
});
export const providers = state.field("providers");
const extraModels = state.field("models");
export const connections = state.field("connections");
export const presets = state.field("presets");
export const roles = state.field("roles");
export const me = state.field("me");
export const media = state.field("media");
export const organization = state.field("organization");
export const deployment = state.field("deployment");
export const botsWithOwnModel = state.field("botsWithOwnModel");
export const probeModels = state.field("probeModels");
const signInAnswers = state.field("signInAnswers");

export const OPENAI_COMPATIBLE = "openai-compatible";
/** contracts model-connections.ts MAX_MODEL_BACKUPS */
export const MAX_MODEL_BACKUPS = 10;
/** contracts model-connections.ts MAX_MODEL_CONNECTION_LABEL */
export const MAX_MODEL_CONNECTION_LABEL = 80;
/** core primitives/list-search.ts:4 MODEL_SEARCH_THRESHOLD */
export const SEARCH_THRESHOLD = 10;
/** contracts model-connections.ts MAX_MODEL_CONTEXT_WINDOW / MAX_MODEL_MAX_TOKENS: the largest accepted values. */
export const MAX_MODEL_CONTEXT_WINDOW = 2_147_483_647;
/** adapters model-provider-registry.ts `recommendedModel` */
const RECOMMENDED: Record<string, string> = {
  "openai-codex": "gpt-6.1-sol",
  openai: "gpt-6-luna",
  openrouter: "anthropic/claude-haiku-5.5",
  anthropic: "claude-haiku-5-5",
  google: "gemini-4-hydrogen",
  "google-vertex": "gemini-4-hydrogen",
  groq: "openai/gpt-oss-120b",
  minimax: "MiniMax-M3",
  "cloudflare-workers-ai": "@cf/openai/gpt-oss-20b",
};

// ---- Catalog and names (contracts model-backups.ts, core model-providers.ts) ----

export type CatalogEntry = {
  provider: string;
  providerName: string;
  id: string;
  label: string;
  placeholder?: true;
  subscriptionName?: string;
  auth?: Provider["auth"];
  oauthLabel?: string;
  signIn?: Provider["signIn"];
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
    ...(p.dataRetentionControl ? { dataRetentionControl: p.dataRetentionControl } : {}),
  });
  const byId = new Map(providers().map((p) => [p.id, p]));
  return [
    ...providers().map(head),
    ...extraModels().flatMap((m) => {
      const p = byId.get(m.provider);
      return p
        ? [
            {
              ...head(p),
              id: m.id,
              label: m.label,
              ...(m.images === undefined ? {} : { images: m.images }),
              ...(m.live ? { live: m.live } : {}),
              ...(m.thinkingLevels ? { thinkingLevels: m.thinkingLevels } : {}),
            },
          ]
        : [];
    }),
  ];
});

const POPULAR = ["openai-codex", "anthropic", "openai", "openrouter", "google"];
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
export function providerDisplayName(entry: NameSource, auth?: string): string {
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

const MODEL_VERSION = /\d+(?:[.-]\d{1,2}(?![\da-z]))*/i;
const modelVersion = (id: string): number[] => {
  const match = MODEL_VERSION.exec(id);
  return match ? match[0].split(/[.-]/).map(Number) : [];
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
  const grouped = new Map<string, CatalogEntry[]>();
  for (const entry of catalog()) grouped.set(entry.provider, [...(grouped.get(entry.provider) ?? []), entry]);
  return popularFirst(
    [...grouped].map(([id, entries]) => ({ id, name: providerDisplayName(entries[0]!), entries })),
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
  const match = /^(https?:\/\/[^/?#\s@]+)([^?#]*)/i.exec(raw.trim());
  if (!match) return null;
  let path = match[2]!.replace(/\/+$/, "").replace(/\/(?:chat\/completions|completions|responses|models|embeddings)$/i, "");
  if (!path.split("/").some((segment) => /^v\d+[a-z]*$/.test(segment))) path = path ? `${path}/v1` : "/v1";
  return `${match[1]!.toLowerCase()}${path}`;
}
/** openai-compatible-ui.ts savedCompatibleEndpointMatches */
export const savedEndpointMatches = (url: string, saved: string | undefined) => Boolean(saved) && normalizeBaseUrl(url) === saved;
const presetFor = (url: string | undefined) => {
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
export const isFirstConnection = () => me().needsModel && connections().length === 0;

// ---- Settings forms of one model (core model-settings-form.ts) ----

export const hasOwnSettings = (credential: Connection, id: string) => Object.keys(credential.modelSettings?.[id] ?? {}).length > 0;
export const capabilitiesConfigurable = (provider: string, entry: CatalogEntry | undefined) =>
  provider === OPENAI_COMPATIBLE || !entry || entry.live === true;
export const settingsEditable = (credential: Connection, entry: CatalogEntry | undefined, id: string) =>
  credential.provider === OPENAI_COMPATIBLE ||
  entry?.live === true ||
  hasOwnSettings(credential, id) ||
  credential.maxTokens !== undefined ||
  credential.contextWindow !== undefined;
const COMPATIBLE_LEVELS: ThinkingLevel[] = ["minimal", "low", "medium", "high", "xhigh", "max"];
export const compatibleLevels = (protocol: ApiProtocol | undefined) =>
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
export const settingsThinkingLevels = (credential: Connection, entry: CatalogEntry | undefined): ThinkingLevel[] => [
  "off",
  ...(entry?.thinkingLevels ?? compatibleLevels(credential.apiProtocol)).filter((level) => level !== "off"),
];
export function credentialSettings(credential: Connection, id: string): ModelSettings & { reasoning?: boolean } {
  const own = credential.modelSettings?.[id];
  const runs = credential.modelDefaults?.[id];
  return {
    ...(runs?.images === undefined ? {} : { images: runs.images }),
    ...(own ?? {
      ...(credential.maxTokens === undefined ? {} : { maxTokens: credential.maxTokens }),
      ...(credential.contextWindow === undefined ? {} : { contextWindow: credential.contextWindow }),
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
    routingReady: (saved ?? []).every((field) => /^[A-Za-z0-9_-]{1,64}$/.test(values[field].trim())),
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
export const catalogThinkingLevels = () =>
  !isOpenAiCompatible() && selected() ? (selected()!.thinkingLevels ?? []).filter((level) => level !== "off") : [];
export const oauthPending = () => isPending({ kind: "model.signIn" });
export const pendingKind = (): "connect" | "settings" | "disconnect" | null =>
  isPending({ kind: "model.connect", target: "settings" })
    ? "settings"
    : isPending({ kind: "model.connect" })
      ? "connect"
      : isPending({ kind: "model.disconnect" })
        ? "disconnect"
        : null;
export const busy = () => pendingKind() !== null || oauthPending();
export const probing = () => isPending({ kind: "model.probe" });
export const probeError = () => (failedOp({ kind: "model.probe" }) ? "Could not reach this model server" : null);
export const savedHeaderEndpointMatches = () => savedEndpointMatches(baseUrl(), credential()?.baseUrl);
export const compatibleRows = () => [
  ...new Set([
    ...(credential()?.enabledModelIds && normalizeBaseUrl(credential()?.baseUrl ?? "") === normalizeBaseUrl(baseUrl())
      ? credential()!.enabledModelIds!
      : []),
    ...enabledModelIds(),
    ...probeModels(),
  ]),
];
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
  const preferred = RECOMMENDED[next];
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

// A refused request is recorded in the ledger; the panel shows its failed record, so nothing here handles the rejection.
const quiet = (promise: Promise<unknown>) => void promise.then(undefined, () => undefined);

/** The server lists the endpoint's models (rakazo `probeOpenAiCompatible`); the document's `probeModels` holds the answer. */
export function discoverModels() {
  quiet(
    state.run({
      kind: "model.probe",
      target: baseUrl(),
      mode: "pessimistic",
      fields: ["probeModels"],
      coalesce: "model.probe",
      apply: (s) => ({ ...s, probeModels: s.probeAnswer }),
    }),
  );
}

/** The credential a save writes: the saved one with this form's fields over it. */
function savedConnection(id: string, existing: Connection | undefined, settingsOnly: boolean): Connection {
  const compatible = isOpenAiCompatible();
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
          ...(endpointPreset() ? { endpointName: endpointPreset()!.name } : {}),
          apiProtocol: apiProtocol(),
          enabledModelIds: [...new Set([modelId().trim(), ...enabledModelIds()])].filter(Boolean),
          ...(headerRows() === null ? {} : { headerNames: headerRows()!.map((row) => row.name.trim()) }),
        }
      : thinkingLevel() === null
        ? {}
        : { thinkingLevel: thinkingLevel() }),
  };
  return next;
}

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
  try {
    await state.run({
      kind: "model.connect",
      target: settingsOnly ? "settings" : id,
      mode: "pessimistic",
      fields: ["connections", "roles"],
      apply: (s) => {
        const list = s.connections.some((item) => item.id === id)
          ? s.connections.map((item) => (item.id === id ? next : item))
          : [...s.connections, next];
        const makeDefault = wanted?.makeDefault === true && !settingsOnly;
        return { ...s, connections: list, roles: makeDefault ? { ...s.roles, main: { ...s.roles.main, primary: choice } } : s.roles };
      },
    });
  } catch {
    // The failed record is in the ledger; the panel shows it.
    return;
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
  connectionAt.set(null);
  page.set(null);
  intent = null;
  error.set(null);
  notice.set(null);
  try {
    await state.run({
      kind: "model.disconnect",
      target: target.id,
      mode: "pessimistic",
      fields: ["connections", "roles"],
      apply: (s) => {
        const drop = (view: RoleView): RoleView => ({
          ...view,
          primary: view.primary?.credentialId === target.id ? null : view.primary,
          backups: view.backups.filter((choice) => choice.credentialId !== target.id),
        });
        return {
          ...s,
          connections: s.connections.filter((item) => item.id !== target.id),
          roles: { main: drop(s.roles.main), approval: drop(s.roles.approval), computer: drop(s.roles.computer) },
        };
      },
    });
  } catch {
    return;
  }
  credentialId.set(null);
  apiKey.set("");
  thinkingLevel.set(null);
  notice.set(`Disconnected ${name}.`);
}

/** Renames a connection (rakazo `models.rename`). */
export const renameConnection = (id: string, label: string) =>
  state.run({
    kind: "model.saveConnection",
    target: id,
    mode: "pessimistic",
    fields: ["connections"],
    apply: (s) => ({ ...s, connections: s.connections.map((item) => (item.id === id ? { ...item, label } : item)) }),
  });

/** One role's list changes; `update` reads the role as it is when the change applies (ModelRoleSettings.tsx:save). */
export const saveRole = (role: ModelRole, update: (current: RoleView) => Partial<RoleView>) =>
  state.run({
    kind: "model.setRole",
    target: role,
    mode: "optimistic",
    fields: ["roles"],
    apply: (s) => ({ ...s, roles: { ...s.roles, [role]: { ...s.roles[role], ...update(s.roles[role]) } } }),
  });

export const saveMedia = (role: "image" | "video", option: MediaOption) =>
  state.run({
    kind: "model.setMedia",
    target: role,
    mode: "pessimistic",
    fields: ["media"],
    apply: (s) => ({
      ...s,
      media: { ...s.media, [role]: { ...s.media[role], selected: { credentialId: option.credentialId, modelId: option.modelId } } },
    }),
  });

export const saveModelSettings = (credentialId: string, model: string, settings: ModelSettings) =>
  state.run({
    kind: "model.saveModelSettings",
    target: `${credentialId}:${model}`,
    mode: "pessimistic",
    fields: ["connections"],
    apply: (s) => ({
      ...s,
      connections: s.connections.map((item) =>
        item.id === credentialId ? { ...item, modelSettings: { ...item.modelSettings, [model]: settings } } : item,
      ),
    }),
  });

export const saveOrganization = (
  change:
    | { kind: "select"; id: string | null }
    | { kind: "remove"; id: string }
    | { kind: "create"; label: string; provider: string; modelId: string; baseUrl?: string },
) =>
  state.run({
    kind: "model.organization",
    target: change.kind,
    mode: "pessimistic",
    fields: ["organization"],
    apply: (s) => {
      const org = s.organization;
      if (change.kind === "select") return { ...s, organization: { ...org, selectedId: change.id } };
      if (change.kind === "remove")
        return {
          ...s,
          organization: {
            ...org,
            selectedId: org.selectedId === change.id ? null : org.selectedId,
            connections: org.connections.filter((item) => item.id !== change.id),
          },
        };
      return { ...s, organization: { ...org, connections: [...org.connections, { id: newId(), label: change.label }] } };
    },
  });

export const saveDeployment = (next: { provider: string; modelId: string; apiKey: string }) =>
  state.run({
    kind: "model.deployment",
    mode: "pessimistic",
    fields: ["deployment"],
    apply: (s) => ({
      ...s,
      deployment: next.provider
        ? { ...s.deployment, provider: next.provider, modelId: next.modelId, keySaved: s.deployment.keySaved || next.apiKey.trim() !== "" }
        : { ...s.deployment, provider: null, modelId: null, keySaved: false },
    }),
  });

/** Bots that ignore the main model follow it again (space-bots-model.tsx switchAll). */
export const useMainModelForBots = () =>
  state.run({
    kind: "model.useMainModel",
    mode: "pessimistic",
    fields: ["botsWithOwnModel"],
    apply: (s) => ({ ...s, botsWithOwnModel: [] }),
  });

// ---- Subscription sign-in: the server starts it and answers with a code or a page. ----

export async function beginSelectedSubscriptionSignIn() {
  const chosen = selected();
  if (!chosen) return;
  notice.set(null);
  try {
    await state.run({ kind: "model.signIn", target: chosen.provider, mode: "pessimistic", fields: ["connections"], apply: (s) => s });
  } catch {
    // The failed record is in the ledger; the panel shows it.
    return;
  }
  oauth.set(signInAnswers()[chosen.provider] ?? null);
}
export function cancelOAuthAttempt() {
  oauth.set(null);
  pasteCode.set("");
}
export const submitOAuthCode = () =>
  quiet(state.run({ kind: "model.signInCode", target: provider(), mode: "pessimistic", fields: ["connections"], apply: (s) => s }));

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
export const mainChoice = () => roles().main.primary ?? roles().main.deploymentPrimary ?? null;
/** The server answers as runs do. A model it could not check may not see, so the list shows. */
export const mainSeesImages = () => !mainChoice() || roles().main.seesImages === true;
/** Screen work runs on the main model unless it cannot read images, so the computer-use list shows only then, once one is chosen, or when asked for from the main model's menu. */
export const showComputer = () =>
  computerOpened() || !mainSeesImages() || Boolean(roles().computer.primary || roles().computer.backups.length);
