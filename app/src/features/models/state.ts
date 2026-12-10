// The account Models page's data and form state: rakazo's use-model-settings.ts / use-model-connection-form.ts, over the `models` document.
import { computed, signal } from "nsh";
import { AlertDialog } from "nsh/base";
import { failureText } from "../../components/FailureNote";
import { send } from "../../lib/auth";
import { mockDocument } from "../../lib/fixtures";
import type { HeaderRow } from "./components/ModelHeadersEditor";
import type {
  Bootstrap,
  ModelApiProtocol as ApiProtocol,
  ModelChoice as Choice,
  ModelConnection as Connection,
  ModelMediaOption as MediaOption,
  ModelOAuthBegin,
  ModelOrganization as Organization,
  ModelProvider as Provider,
  ModelRoles,
  ModelRoleView as RoleView,
  ModelRoutingField as RoutingField,
  ModelSettings,
  ModelSignInSetup as SignInSetup,
  ModelsState,
  ModelThinkingLevel as ThinkingLevel,
} from "pairidaeza/native";
import { ModelsDecoder } from "pairidaeza/native";
import { newId } from "../../lib/id";

export type ModelRole = keyof ModelRoles;

const emptyRole: RoleView = { primary: null, backups: [] };
const document = mockDocument<ModelsState>("models", (text) => ModelsDecoder.decode(text));
const data = signal<ModelsState>({
  providers: [],
  models: [],
  presets: [],
  connections: [],
  roles: { main: emptyRole, approval: emptyRole, computer: emptyRole },
  me: { needsModel: false, isAdmin: false, hostCredentialProvider: "", hostCredentialSource: "" },
  media: { image: { options: [], selected: null }, video: { options: [], selected: null } },
  organization: { connections: [], selectedId: null, canManage: false },
  deployment: { provider: null, modelId: null, keySaved: false, providers: [] },
  botsWithOwnModel: [],
  probeModels: [],
  probeAnswer: [],
  signInAnswers: {},
});
export function loadModels(bootstrap: Bootstrap): void {
  if (document.load(bootstrap.user.id, bootstrap.documents.models)) data.set(bootstrap.documents.models.state);
}
export const providers = () => data().providers;
const extraModels = () => data().models;
export const connections = () => data().connections;
export const presets = () => data().presets;
export const roles = () => data().roles;
export const me = () => data().me;
export const media = () => data().media;
export const organization = () => data().organization;
export const deployment = () => data().deployment;
export const botsWithOwnModel = () => data().botsWithOwnModel;
export const probeModels = () => data().probeModels;
const signInAnswers = () => data().signInAnswers;
const probeAnswer = () => data().probeAnswer;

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
              ...(typeof m.images === "boolean" ? { images: m.images } : {}),
              ...(m.live ? { live: true as const } : {}),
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
export const isFirstConnection = () => me().needsModel && connections().length === 0;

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

let probeRevision = 0;
export async function discoverModels() {
  const revision = ++probeRevision;
  probePending.set(true);
  probeFailure.set(null);
  try {
    let answer = probeAnswer();
    await document.patch(() => {
      answer = probeAnswer();
      return { probeModels: answer };
    });
    if (revision === probeRevision) data.update((current) => ({ ...current, probeModels: answer }));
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

/** Stores the typed key server-side under the user's keyring; the error names the status only, never the key. */
const storeKey = async (id: string, next: Connection, key: string) => {
  const body = {
    provider: next.provider,
    ...(next.authKind === "openai_compatible" && next.baseUrl ? { baseUrl: next.baseUrl } : {}),
    apiKey: key,
  };
  const response = await send(credentialPath(id), "PUT", body);
  if (!response.ok) throw new Error(`Saving the model key failed (HTTP ${response.status})`);
};

/** Drops the stored key; the connection stays when the server refuses. */
const dropKey = async (id: string) => {
  const response = await send(credentialPath(id), "DELETE");
  if (!response.ok) throw new Error(`Deleting the model key failed (HTTP ${response.status})`);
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
    if (key !== "") await storeKey(id, next, key);
    await document.patch(() => {
      const list = connections().some((item) => item.id === id)
        ? connections().map((item) => (item.id === id ? next : item))
        : [...connections(), next];
      const all = roles();
      return { connections: list, roles: wanted?.makeDefault && !settingsOnly ? { ...all, main: { ...all.main, primary: choice } } : all };
    });
    data.update((current) => ({
      ...current,
      connections: current.connections.some((item) => item.id === id)
        ? current.connections.map((item) => (item.id === id ? next : item))
        : [...current.connections, next],
      roles: wanted?.makeDefault && !settingsOnly ? { ...current.roles, main: { ...current.roles.main, primary: choice } } : current.roles,
    }));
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
    await document.patch(() => {
      const all = roles();
      return {
        connections: connections().filter((item) => item.id !== target.id),
        roles: { main: drop(all.main), approval: drop(all.approval), computer: drop(all.computer) },
      };
    });
    data.update((current) => ({
      ...current,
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
  await document.patch(() => ({ connections: connections().map((item) => (item.id === id ? { ...item, label } : item)) }));
  data.update((current) => ({ ...current, connections: current.connections.map((item) => (item.id === id ? { ...item, label } : item)) }));
}

/** One role's list changes. */
export async function saveRole(role: ModelRole, update: (current: RoleView) => Partial<RoleView>) {
  const before = roles();
  const next = { ...before, [role]: { ...before[role], ...update(before[role]) } };
  data.update((current) => ({ ...current, roles: next }));
  try {
    await document.patch(() => ({ roles: roles() }));
  } catch (cause) {
    data.update((current) => (current.roles === next ? { ...current, roles: before } : current));
    throw cause;
  }
}

export async function saveMedia(role: "image" | "video", option: MediaOption) {
  await document.patch(() => {
    const all = media();
    return { media: { ...all, [role]: { ...all[role], selected: { credentialId: option.credentialId, modelId: option.modelId } } } };
  });
  data.update((current) => ({
    ...current,
    media: {
      ...current.media,
      [role]: { ...current.media[role], selected: { credentialId: option.credentialId, modelId: option.modelId } },
    },
  }));
}

export async function saveModelSettings(credentialId: string, model: string, settings: ModelSettings) {
  await document.patch(() => ({
    connections: connections().map((item) =>
      item.id === credentialId ? { ...item, modelSettings: { ...item.modelSettings, [model]: settings } } : item,
    ),
  }));
  data.update((current) => ({
    ...current,
    connections: current.connections.map((item) =>
      item.id === credentialId ? { ...item, modelSettings: { ...item.modelSettings, [model]: settings } } : item,
    ),
  }));
}

function nextOrganization(
  org: Organization,
  change:
    | { kind: "select"; id: string | null }
    | { kind: "remove"; id: string }
    | { kind: "create"; label: string; provider: string; modelId: string; baseUrl?: string },
): Organization {
  if (change.kind === "select") return { ...org, selectedId: change.id };
  if (change.kind === "remove")
    return {
      ...org,
      selectedId: org.selectedId === change.id ? null : org.selectedId,
      connections: org.connections.filter((item) => item.id !== change.id),
    };
  return { ...org, connections: [...org.connections, { id: newId(), label: change.label }] };
}

export async function saveOrganization(
  change:
    | { kind: "select"; id: string | null }
    | { kind: "remove"; id: string }
    | { kind: "create"; label: string; provider: string; modelId: string; baseUrl?: string },
) {
  let next = organization();
  await document.patch(() => {
    next = nextOrganization(organization(), change);
    return { organization: next };
  });
  data.update((current) => ({ ...current, organization: next }));
}

export async function saveDeployment(next: { provider: string; modelId: string; apiKey: string }) {
  await document.patch(() => {
    const current = deployment();
    return {
      deployment: next.provider
        ? { ...current, provider: next.provider, modelId: next.modelId, keySaved: current.keySaved || next.apiKey.trim() !== "" }
        : { ...current, provider: null, modelId: null, keySaved: false },
    };
  });
  data.update((state) => ({
    ...state,
    deployment: next.provider
      ? {
          ...state.deployment,
          provider: next.provider,
          modelId: next.modelId,
          keySaved: state.deployment.keySaved || next.apiKey.trim() !== "",
        }
      : { ...state.deployment, provider: null, modelId: null, keySaved: false },
  }));
}

/** Bots that ignore the main model follow it again. */
export async function useMainModelForBots() {
  await document.patch(() => ({ botsWithOwnModel: [] }));
  data.update((current) => ({ ...current, botsWithOwnModel: [] }));
}

// ---- Subscription sign-in: the server starts it and answers with a code or a page. ----

export async function beginSelectedSubscriptionSignIn() {
  const chosen = selected();
  if (!chosen) return;
  notice.set(null);
  signingIn.set(true);
  try {
    await document.patch(() => ({ connections: connections() }));
  } catch (cause) {
    error.set(failureText(cause));
    return;
  } finally {
    signingIn.set(false);
  }
  oauth.set(signInAnswers()[chosen.provider] ?? null);
}
export function cancelOAuthAttempt() {
  oauth.set(null);
  pasteCode.set("");
}
export async function submitOAuthCode() {
  try {
    await document.patch(() => ({ connections: connections() }));
  } catch (cause) {
    error.set(failureText(cause));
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
export const mainChoice = () => roles().main.primary ?? roles().main.deploymentPrimary ?? null;
/** The server answers as runs do. A model it could not check may not see, so the list shows. */
export const mainSeesImages = () => !mainChoice() || roles().main.seesImages === true;
/** Screen work runs on the main model unless it cannot read images, so the computer-use list shows only then, once one is chosen, or when asked for from the main model's menu. */
export const showComputer = () =>
  computerOpened() || !mainSeesImages() || Boolean(roles().computer.primary || roles().computer.backups.length);
