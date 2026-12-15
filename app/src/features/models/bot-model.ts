// A bot's model as the chat pickers show and save it.
// Without credit offerings on this server no catalog entry is deployment-managed, so only connected models are listed.
import type {
  ModelConnection as Connection,
  ModelRoleModel as RoleModel,
  ModelSetup,
  ModelThinkingLevel as ThinkingLevel,
} from "pairidaeza/native";
import { modelMark } from "./model-marks";
import {
  modelConnectionNames,
  modelDefaultThinking,
  modelThinkingLevels,
  OPENAI_COMPATIBLE,
  providerSource,
  withConnectionName,
} from "./state";

/** One row of a model picker. */
export type ChatModelChoice = {
  /** The one connection this row runs on, when its provider has several. */
  credentialId?: string;
  preserveModelOrder?: boolean;
  key: string;
  label: string;
  provider?: string;
  modelId?: string;
  providerLabel?: string;
  modelLabel?: string;
  title?: string;
  /** Whether the model reads images; unknown for free-form ids. */
  images?: boolean | null;
};
type ConnectedModelChoice = ChatModelChoice & { provider: string; modelId: string };

/** A model's picker key; with `credentialId`, the model on that one connection. */
export function modelOptionKey(provider: string, modelId: string, credentialId?: string | null): string {
  return `${provider}${credentialId ? `@${credentialId}` : ""}::${modelId}`;
}

/** A picker key back as its model and connection. */
export function parseModelOptionKey(key: string): { provider: string; modelId: string; credentialId?: string } | null {
  const separator = key.indexOf("::");
  if (separator <= 0) return null;
  const [provider = "", credentialId] = key.slice(0, separator).split("@");
  return { provider, modelId: key.slice(separator + 2), ...(credentialId ? { credentialId } : {}) };
}

/** Display forms the DeepSeek API rejects, by their letters and digits. */
const DEEPSEEK_DISPLAY_MODEL_IDS: Record<string, string> = { deepseekv41flash: "deepseek-flash", deepseekv4pro: "deepseek-v4-pro" };
const modelToken = (value: string) =>
  value
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/gu, "");

/** The model id safe to submit: catalog ids pass through, a display label the catalog names resolves to its id, anything else stays. */
export function resolveSelectableModelId(catalog: readonly RoleModel[], provider: string, modelId: string): string {
  const trimmed = modelId.trim();
  if (!trimmed) return "";
  const canonical = provider === "deepseek" ? DEEPSEEK_DISPLAY_MODEL_IDS[modelToken(trimmed)] : undefined;
  if (canonical && canonical !== trimmed) return canonical;
  const entries = catalog.filter((entry) => entry.provider === provider);
  if (entries.some((entry) => entry.id === trimmed)) return trimmed;
  const token = modelToken(trimmed);
  const byId = entries.filter((entry) => modelToken(entry.id) === token);
  if (byId.length === 1 && byId[0]) return byId[0].id;
  const byLabel = entries.filter((entry) => modelToken(entry.label) === token && modelToken(entry.id) !== token);
  if (byLabel.length === 1 && byLabel[0]) return byLabel[0].id;
  return trimmed;
}

/** A typed model id as a choice. */
const freeFormChoice = (credential: Connection, modelId: string): ConnectedModelChoice => ({
  key: modelOptionKey(credential.provider, modelId),
  provider: credential.provider,
  modelId,
  label: withConnectionName(modelId, credential.label),
  providerLabel: credential.label,
  modelLabel: modelId,
});

/** The catalog's models as choices. */
function catalogChoices(providerModels: readonly RoleModel[]): ConnectedModelChoice[] {
  return providerModels.map((entry) => {
    const modelId = resolveSelectableModelId(providerModels, entry.provider, entry.id);
    const providerName = providerSource(entry.provider).providerName ?? entry.provider;
    return {
      key: modelOptionKey(entry.provider, modelId),
      provider: entry.provider,
      modelId,
      label: withConnectionName(entry.label, providerName),
      providerLabel: providerName,
      modelLabel: entry.label,
      ...(entry.images === undefined ? {} : { images: entry.images }),
    };
  });
}

/** Whether an OpenAI-compatible connection runs `modelId`: its default, a model it turns on, or any while it lists none. */
function compatibleCredential(preferred: Connection, candidates: readonly Connection[], modelId: string): Connection | undefined {
  if (preferred.modelId === modelId || preferred.enabledModelIds?.includes(modelId)) return preferred;
  return (
    candidates.find((candidate) => candidate.enabledModelIds?.includes(modelId)) ?? (preferred.enabledModelIds ? undefined : preferred)
  );
}

/** The connected credential that runs `modelId`: an enabled id or the connection default. */
export function credentialForModel(
  credentials: readonly Connection[],
  provider: string | null | undefined,
  modelId: string | null | undefined,
): Connection | undefined {
  if (!provider || !modelId) return undefined;
  const candidates = credentials.filter((credential) => credential.provider === provider);
  const matching = candidates.filter((credential) => credential.modelId === modelId);
  if (provider !== OPENAI_COMPATIBLE) return matching[0] ?? candidates.find((credential) => credential.enabledModelIds?.includes(modelId));
  const selected = matching[0] ?? candidates.find((credential) => credential.modelId) ?? candidates[0];
  return selected && compatibleCredential(selected, candidates, modelId);
}

/** The connection a model row runs on, in the order runs choose it. */
function connectionForModelChoice(
  credentials: readonly Connection[],
  choice: { provider: string; modelId: string; credentialId?: string | null },
): Connection | undefined {
  if (choice.credentialId) return credentials.find((entry) => entry.id === choice.credentialId);
  const owners = credentials.filter((entry) => entry.provider === choice.provider);
  const selected = owners.find((entry) => entry.modelId === choice.modelId) ?? owners[0];
  if (!selected || choice.provider !== OPENAI_COMPATIBLE) return selected;
  return compatibleCredential(selected, owners, choice.modelId) ?? selected;
}

/**
 * Models a connected provider can run: a provider's catalog models, a connection's own
 * free-form model, or the ids a connection turns on. With `byConnection`, a provider with several connections lists its models once per
 * connection, as a bot can pin one.
 */
export function connectedModelChoices(
  credentials: readonly Connection[],
  catalog: readonly RoleModel[],
  options: { byConnection?: boolean } = {},
): ConnectedModelChoice[] {
  const choices: ConnectedModelChoice[] = [];
  const modelsByProvider = new Map<string, RoleModel[]>();
  for (const entry of catalog) modelsByProvider.set(entry.provider, [...(modelsByProvider.get(entry.provider) ?? []), entry]);
  const connectionCount = new Map<string, number>();
  for (const credential of credentials) connectionCount.set(credential.provider, (connectionCount.get(credential.provider) ?? 0) + 1);
  // Several connections of one provider each list their models, so a pick names the connection.
  const ownRows = (credential: Connection) =>
    options.byConnection === true && credential.provider !== OPENAI_COMPATIBLE && (connectionCount.get(credential.provider) ?? 0) > 1;
  for (const credential of credentials) {
    const allProviderModels = modelsByProvider.get(credential.provider) ?? [];
    const providerModels = allProviderModels.filter(
      (entry) => !ownRows(credential) || !entry.credentialIds || entry.credentialIds.includes(credential.id),
    );
    const raw = credential.modelId?.trim() ?? "";
    const resolved = raw ? resolveSelectableModelId(allProviderModels, credential.provider, raw) : "";
    // A catalog model another connection serves is not this connection's own free-form model.
    const resolvedInCatalog = allProviderModels.some(
      (entry) => resolveSelectableModelId(allProviderModels, entry.provider, entry.id) === resolved,
    );
    const enabled = (credential.enabledModelIds ?? []).map((id) => id.trim()).filter(Boolean);
    const next: ConnectedModelChoice[] =
      enabled.length > 0
        ? enabled.map((id) => {
            const known = providerModels.find((entry) => entry.id === id)?.images;
            const own = credential.modelSettings?.[id]?.images;
            const served = credential.visionModelIds?.includes(id);
            const images = credential.provider === OPENAI_COMPATIBLE ? (served ?? own ?? known) : (known ?? own);
            return { ...freeFormChoice(credential, id), ...(images === undefined ? {} : { images }) };
          })
        : raw && !resolvedInCatalog
          ? [freeFormChoice(credential, resolved || raw)]
          : catalogChoices(providerModels);
    choices.push(
      ...(ownRows(credential)
        ? next.map((choice) => ({
            ...choice,
            credentialId: credential.id,
            key: modelOptionKey(choice.provider, choice.modelId, credential.id),
          }))
        : next),
    );
  }
  const seen = new Set<string>();
  return choices
    .filter((choice) => !seen.has(choice.key) && Boolean(seen.add(choice.key)))
    .map((choice) => {
      const source = providerSource(choice.provider);
      if (!source.subscriptionName && !choice.credentialId) return choice;
      const serving = connectionForModelChoice(credentials, choice);
      const { connectionName: providerLabel } = modelConnectionNames(source, serving, credentials);
      return { ...choice, providerLabel, label: withConnectionName(choice.modelLabel ?? choice.modelId, providerLabel) };
    });
}

/** A chat's model picker: the model in use when no connection offers it any more (named by `missing`, else its id), then every connected
 * model. */
export function chatModelChoices(
  connected: readonly ChatModelChoice[],
  selectedKey: string,
  missing?: { label?: string; images?: boolean | null },
): ChatModelChoice[] {
  const choices: ChatModelChoice[] = [];
  if (selectedKey && !connected.some((option) => option.key === selectedKey)) {
    const saved = parseModelOptionKey(selectedKey);
    choices.push({
      key: selectedKey,
      label: missing?.label ?? saved?.modelId ?? selectedKey,
      ...(saved ? { provider: saved.provider, modelId: saved.modelId } : {}),
      ...(missing?.images === undefined ? {} : { images: missing.images }),
    });
  }
  return choices.concat(connected);
}

/** What a model search matches: label, model id, provider id, and the provider's name for a model that names its provider. */
export const modelChoiceSearchText = (choice: ChatModelChoice) =>
  [choice.label, choice.modelId, choice.provider, choice.provider ? choice.providerLabel : undefined].filter(
    (part): part is string => part !== undefined,
  );

const MODEL_VERSION = /\d+(?:[.-]\d{1,2}(?![\da-z]))*/iu;
/** Newer models first. */
function newestFirst<T>(models: readonly T[], id: (model: T) => string): T[] {
  const version = (model: T) => {
    const match = MODEL_VERSION.exec(id(model));
    return match ? match[0].split(/[.-]/u).map(Number) : [];
  };
  return [...models].sort((left, right) => compareNumbers(version(right), version(left)));
}

/** Choices in sections by the connection that runs them, each section's models newest first;
 * a choice with no connection named leads, unheaded. */
export function groupModelChoices(choices: readonly ChatModelChoice[]) {
  const sections: { key: string; heading?: string; data: ChatModelChoice[] }[] = [];
  for (const choice of choices) {
    // The catalog has no vendor field. Its display convention is "Vendor: Model".
    const vendor = choice.modelLabel?.match(/^([^:]+): (.+)$/u);
    const heading = choice.providerLabel
      ? vendor?.[1]
        ? withConnectionName(vendor[1], choice.providerLabel)
        : choice.providerLabel
      : undefined;
    const key = heading ? `provider:${heading}` : "ungrouped";
    let section = sections.find((entry) => entry.key === key);
    if (!section) {
      section = { key, ...(heading ? { heading } : {}), data: [] };
      if (heading) sections.push(section);
      else sections.unshift(section);
    }
    section.data.push({ ...choice, title: choice.title ?? vendor?.[2] ?? choice.modelLabel ?? choice.label });
  }
  for (const section of sections) {
    if (!section.heading) continue;
    const own = section.data.filter((choice) => choice.preserveModelOrder);
    const others = newestFirst(
      section.data.filter((choice) => !choice.preserveModelOrder),
      (choice) => choice.modelId ?? "",
    );
    section.data = [...others, ...own];
  }
  return sections;
}

type ModelRelease = { family: string; version: number[]; tagged: boolean; date: number[] };
const RELEASE_TAGS: Record<string, true> = { latest: true, preview: true, exp: true };
const isYear = (part: number) => part >= 1990 && part <= 2099;

/** A model id as its vendor path, words, sizes, a version, a date and a local tag. */
function modelRelease(choice: ChatModelChoice): ModelRelease {
  const id = (choice.modelId ?? "").toLowerCase();
  // A vendor path (`anthropic/`) and a local tag (`:8b-instruct-q4_0`) name different models rather than releases.
  const vendor = id.slice(0, id.lastIndexOf("/") + 1);
  const [name = "", tag] = id.slice(vendor.length).split(/:(.*)/su);
  const words: string[] = [];
  const version: number[] = [];
  const date: number[] = [];
  let tagged = false;
  const parts = name.match(/\d+(?:\.\d+)?[a-z][a-z\d]*|[a-z]+|\d+/gu) ?? [];
  let wordAfterVersion = false;
  for (const [index, part] of parts.entries()) {
    if (!/^\d+$/u.test(part)) {
      if (RELEASE_TAGS[part]) tagged = true;
      else words.push(part);
      if (version.length) wordAfterVersion = true;
    } else if (
      date.length ||
      part.length >= 4 ||
      /^0\d/u.test(part) ||
      wordAfterVersion ||
      (/^20\d\d$/u.test(parts[index + 1] ?? "") && !/^\d+$/u.test(parts[index + 2] ?? ""))
    ) {
      date.push(Number(part));
    } else version.push(Number(part));
  }
  return {
    family: `${choice.provider ?? ""}:${choice.providerLabel ?? ""}:${vendor}${words.join("-")}:${tag ?? ""}`,
    version,
    tagged,
    // A year leads, so `12-2023` sorts before `08-2024`.
    date: [...date.filter(isYear), ...date.filter((part) => !isYear(part))],
  };
}

function compareNumbers(left: readonly number[], right: readonly number[]): number {
  for (let index = 0; index < Math.max(left.length, right.length); index++) {
    const difference = (left[index] ?? -1) - (right[index] ?? -1);
    if (difference) return difference;
  }
  return 0;
}

/** Higher versions first; within one version a stable id beats a preview, and an undated id beats snapshots. */
const compareReleases = (left: ModelRelease, right: ModelRelease) =>
  compareNumbers(left.version, right.version) ||
  Number(right.tagged) - Number(left.tagged) ||
  Number(!left.date.length) - Number(!right.date.length) ||
  compareNumbers(left.date, right.date);

/** A section's newest model of each family and the older ones behind it; the selected model stays in view. */
function latestModelChoices(choices: readonly ChatModelChoice[], selectedKey: string) {
  const releases = new Map(choices.map((choice) => [choice, choice.preserveModelOrder || !choice.modelId ? null : modelRelease(choice)]));
  const newest = new Map<string, { choice: ChatModelChoice; release: ModelRelease }>();
  for (const [choice, release] of releases) {
    if (!release) continue;
    const current = newest.get(release.family);
    if (!current || compareReleases(release, current.release) > 0) newest.set(release.family, { choice, release });
  }
  const latest: ChatModelChoice[] = [];
  const older: ChatModelChoice[] = [];
  for (const [choice, release] of releases)
    (!release || newest.get(release.family)?.choice === choice || choice.key === selectedKey ? latest : older).push(choice);
  return { latest, older };
}

/** Sections with each model's older versions held back unless the section's key is in `expanded`; `collapsed` says it has more to show. */
export function collapseOlderModels(
  sections: readonly { key: string; heading?: string; data: ChatModelChoice[] }[],
  selectedKey: string,
  expanded: ReadonlySet<string>,
) {
  return sections.map((section) => {
    const { latest, older } = section.heading ? latestModelChoices(section.data, selectedKey) : { latest: section.data, older: [] };
    const collapsed = older.length > 0 && !expanded.has(section.key);
    return { ...section, data: collapsed ? latest : section.data, collapsed };
  });
}

/** The picker key of a bot's own model, with the connection it was pinned to; "" when it has none. */
export const botModelKey = (model: { provider: string; id: string; credentialId?: string | null } | null | undefined) =>
  model ? modelOptionKey(model.provider, model.id, model.credentialId) : "";

/** A catalog label without its "Vendor: " prefix, as the model lists title their rows. */
const shortModelName = (label: string | undefined) => label?.match(/^[^:]+: (.+)$/u)?.[1] ?? label;

/**
 * The row a saved model shows as: where a provider lists a row per connection, a model saved without one, or on a connection this
 * person does not have, shows on the connection that would run it.
 */
function connectionRowKey(
  connected: readonly ConnectedModelChoice[],
  credentials: readonly Connection[],
  provider: string,
  modelId: string,
  credentialId?: string | null,
) {
  const pinned = modelOptionKey(provider, modelId, credentialId);
  if (connected.some((choice) => choice.key === pinned)) return pinned;
  const plain = modelOptionKey(provider, modelId);
  if (connected.some((choice) => choice.key === plain)) return plain;
  const served = modelOptionKey(provider, modelId, connectionForModelChoice(credentials, { provider, modelId })?.id);
  if (connected.some((choice) => choice.key === served)) return served;
  return connected.find((choice) => choice.provider === provider && choice.modelId === modelId)?.key ?? plain;
}

/**
 * A bot's model as its pickers show it: the models it can switch to, its own model as the catalog names it
 * today (`modelKey` is "" while it follows the space default), the model in effect (`shownKey`), the short name a compact picker shows,
 * and the thinking levels it offers.
 */
export function botModelState(args: {
  credentials: readonly Connection[];
  catalog: readonly RoleModel[];
  me: ModelSetup | null;
  modelKey: string;
}) {
  const { credentials, catalog, me, modelKey } = args;
  const connected = connectedModelChoices(credentials, catalog, { byConnection: true });
  const stored = modelKey ? parseModelOptionKey(modelKey) : null;
  const selectedModel = stored
    ? {
        provider: stored.provider,
        modelId: resolveSelectableModelId(catalog, stored.provider, stored.modelId),
        credentialId: stored.credentialId ?? null,
      }
    : null;
  // What the bot saved, which a pick is compared with, so choosing the row it shows on saves.
  const selectedModelKey = selectedModel ? modelOptionKey(selectedModel.provider, selectedModel.modelId, selectedModel.credentialId) : "";
  const selectedRowKey = selectedModel
    ? connectionRowKey(connected, credentials, selectedModel.provider, selectedModel.modelId, stored?.credentialId)
    : "";
  const defaultEntry =
    me?.defaultProvider && me.defaultModel
      ? catalog.find((entry) => entry.provider === me.defaultProvider && entry.id === me.defaultModel)
      : undefined;
  const defaultModelKey =
    me?.defaultProvider && me.defaultModel
      ? connectionRowKey(
          connected,
          credentials,
          me.defaultProvider,
          resolveSelectableModelId(catalog, me.defaultProvider, me.defaultModel),
          me.defaultCredentialId,
        )
      : "";
  // The model in effect: the bot's, or the space default's while it follows it.
  const shownKey = selectedRowKey || defaultModelKey;
  // The space default's model is always listed, so a pinned bot can go back to following it.
  const choices = chatModelChoices(connected, defaultModelKey, {
    ...(defaultEntry ? { label: shortModelName(defaultEntry.label) } : {}),
    ...(defaultEntry?.images === undefined ? {} : { images: defaultEntry.images }),
  });
  if (!choices.some((choice) => choice.key === shownKey)) choices.unshift(...chatModelChoices([], shownKey));
  const shown = choices.find((choice) => choice.key === shownKey);
  // Its maker's mark, and its own name without its connection or the product word the mark stands for.
  const selectedMark = modelMark(shown ?? { provider: me?.defaultProvider, modelId: me?.defaultModel, modelLabel: defaultEntry?.label });
  const fullName =
    shortModelName(shown?.modelLabel ?? shown?.label) ??
    (selectedModelKey ? undefined : (shortModelName(defaultEntry?.label) ?? me?.defaultModel ?? undefined));
  const family = selectedMark?.family ? `${selectedMark.family} ` : undefined;
  const selectedName = family && fullName?.startsWith(family) && fullName.length > family.length ? fullName.slice(family.length) : fullName;

  const provider = selectedModel?.provider ?? me?.defaultProvider ?? null;
  const modelId = selectedModel?.modelId ?? me?.defaultModel ?? null;
  const entry =
    provider && modelId
      ? catalog.find((item) => item.provider === provider && resolveSelectableModelId(catalog, item.provider, item.id) === modelId)
      : undefined;
  const pinned = parseModelOptionKey(shownKey)?.credentialId;
  const credential = pinned ? credentials.find((item) => item.id === pinned) : credentialForModel(credentials, provider, modelId);
  const onLevels = modelId ? modelThinkingLevels(credential, entry?.thinkingLevels, modelId) : [];
  const defaultThinkingLevel = modelId ? modelDefaultThinking(credential, modelId, onLevels) : "medium";
  // Off is listed only when it is the model's default, so the level in use can always be picked.
  const thinkingLevels: ThinkingLevel[] = onLevels.length && defaultThinkingLevel === "off" ? ["off", ...onLevels] : onLevels;

  const selectedRow = connected.find((choice) => choice.key === selectedRowKey);
  const pinnedRowKey =
    selectedModel?.credentialId && selectedRow && connectionForModelChoice(credentials, selectedRow)?.id === selectedModel.credentialId
      ? shownKey
      : "";
  const savedModelKey = (key: string) => (key === defaultModelKey ? "" : key);
  return {
    selectedModel,
    shownKey,
    choices,
    /** The model key to save for a pick: "" for the space default's, so the bot keeps following it; undefined for no change (re-picking
     * an explicit pin, or the model already saved). */
    pickedModelKey: (key: string): string | undefined => {
      if (key === pinnedRowKey) return undefined;
      const saved = savedModelKey(key);
      return saved !== selectedModelKey ? saved : undefined;
    },
    /** No connected provider offers a model, so a picker should offer to connect one. */
    nothingConnected: connected.length === 0,
    selectedName,
    selectedMark,
    thinkingLevels,
    defaultThinkingLevel,
    /** The level to save for a pick: none for the model's default, so the bot keeps following it. */
    savedThinkingLevel: (level: ThinkingLevel): ThinkingLevel | null => (level === defaultThinkingLevel ? null : level),
  };
}

/** A picked key as the bot's model: none for "" (the space default). */
export function botModelOf(key: string): { provider: string; id: string; credentialId?: string } | null {
  const model = key ? parseModelOptionKey(key) : null;
  return model
    ? { provider: model.provider, id: model.modelId, ...(model.credentialId ? { credentialId: model.credentialId } : {}) }
    : null;
}
