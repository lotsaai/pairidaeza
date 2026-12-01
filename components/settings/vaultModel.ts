// The vault's data and the rules the editor, the detail and the list share. Each rule is a port of the rakazo source named above it.
import { locale } from "nsh";

export type VaultKind = "login" | "card" | "contact" | "api_key" | "variable";
// rakazo packages/contracts/src/integrations/vault-items.ts:14
export const VAULT_KINDS: readonly VaultKind[] = ["login", "card", "contact", "api_key", "variable"];

export type VaultAuth =
  | { type: "login" | "card" | "contact" | "command" | "bearer" }
  | { type: "header"; name: string }
  | { type: "basic"; username: string };
export type VaultAuthType = VaultAuth["type"];
export type VaultPolicy = "allow" | "ask" | "off";
export type ContactFields = Partial<Record<ContactField, string>>;
export type ContactField = "name" | "line1" | "line2" | "city" | "region" | "postalCode" | "country" | "phone" | "email";
export type CardSummary = { brand: string; last4: string; expMonth: number; expYear: number; name?: string; billing?: string };
export type LoginFieldInput = { label: string; value: string; hidden: boolean };
export type CardSecret = { number: string; expMonth: number; expYear: number; cvc?: string; name?: string; billing?: string };
/** A saved value shown to its owner: a login's fields, a card, or the value. */
export type VaultRevealed = { fields: LoginFieldInput[]; otp?: string } | { card: CardSecret } | { value: string };
export type AgentAccess = { allBots: boolean; botIds: string[] };

/** What the owner can see about a saved credential: never the protected value (rakazo `BotSecretMetadata`). */
export type VaultItem = {
  name: string;
  origin: string;
  auth: VaultAuth | null;
  title: string;
  note: string;
  preview?: { username?: string; otp?: true; card?: CardSummary; contact?: ContactFields };
  policy?: VaultPolicy;
  allBots?: boolean;
  botIds?: string[];
  alsoOn?: string[];
};
export type VaultUse = { at: string; botName: string; site: string | null; chat: { title: string } | null };
export type BotEmail = { botId: string; botName: string; address: string };
export type VaultState = {
  ownVault: boolean;
  items: VaultItem[];
  secrets: Record<string, VaultRevealed>;
  uses: Record<string, VaultUse[]>;
  botEmails: BotEmail[];
};

/** What the editor hands back: a destination and the value to save (rakazo `VaultEditorResult`). */
export type VaultEditorResult = {
  destination: { name?: string; origin: string; auth: VaultAuth };
  /** The value for its kind; undefined keeps the saved value (an edit that left it empty). */
  secret?: VaultRevealed;
  /** A contact's fields; its value is its preview. */
  contact?: ContactFields;
  title?: string;
  note?: string;
  policy?: VaultPolicy;
  allBots?: boolean;
  botIds?: string[];
  alsoOn?: string[];
};
/** What the form starts with: a saved item being edited. */
export type VaultEditorInitial = {
  name?: string;
  title?: string;
  note?: string;
  origin?: string;
  auth?: VaultAuth;
  loginFields?: LoginFieldInput[];
  otp?: string;
  card?: CardSecret;
  contact?: ContactFields;
  policy?: VaultPolicy;
  access?: AgentAccess;
  botsNote?: string;
  alsoOn?: string[];
};
export type BillingContact = { name: string; title: string };

export function vaultKind(type: VaultAuthType): VaultKind {
  if (type === "login" || type === "card" || type === "contact") return type;
  return type === "command" ? "variable" : "api_key";
}

// rakazo apps/web/src/components/vault/kinds.tsx:23-40
export const kindOne: Record<VaultKind, string> = {
  login: "Login",
  card: "Card",
  contact: "Contact",
  api_key: "API key",
  variable: "Variable",
};
export const kindMany: Record<VaultKind, string> = {
  login: "Logins",
  card: "Cards",
  contact: "Contacts",
  api_key: "Keys",
  variable: "Variables",
};
// rakazo apps/web/src/components/vault/VaultSettings.tsx:299-305
export const newHeading: Record<VaultKind, string> = {
  login: "New login",
  card: "New card",
  contact: "New contact",
  api_key: "New API key",
  variable: "New variable",
};

// A contact isn't secret, so it has no Allow or Block (contracts vault-items.ts:62).
export const hasVaultAccess = (kind: VaultKind) => kind !== "contact";

/** The host a site shows as, without a leading `www.`; the origin itself when it has none (core vault.ts:19). */
export function siteHost(origin: string): string {
  return (URL.canParse(origin) && new URL(origin).host.replace(/^www\./, "")) || origin;
}
/** A login's other sites as its details show them: each host, or the saved text if it has none (vault-items.ts:48). */
export const otherSitesText = (sites: readonly string[]) =>
  sites.map((site) => (URL.canParse(site) && new URL(site).host) || site).join(", ");

export const VAULT_ALSO_ON_LIMIT = 10;
export const LOGIN_FIELD_LIMIT = 8;
export const VAULT_ITEM_LIMIT = 1_000;
const BOT_SECRET_VALUE_MAX_LENGTH = 16_384;
const AUTHENTICATOR_KEY_MAX_LENGTH = 1024;

/** The environment variable a command credential is exported as (bot-secrets.ts:139). */
export const commandVariableName = (credentialName: string) => credentialName.toUpperCase().replace(/-/g, "_");

const RESERVED_COMMAND_VARIABLE_NAMES = new Set([
  "PATH",
  "HOME",
  "USER",
  "LOGNAME",
  "SHELL",
  "PWD",
  "OLDPWD",
  "TERM",
  "IFS",
  "ENV",
  "BASH_ENV",
  "BASHOPTS",
  "SHELLOPTS",
  "CDPATH",
  "GLOBIGNORE",
  "PROMPT_COMMAND",
  "PS4",
  "TMPDIR",
  "DISPLAY",
  "XAUTHORITY",
  "SSH_AUTH_SOCK",
  "NODE_OPTIONS",
  "NODE_PATH",
  "PYTHONPATH",
  "PYTHONHOME",
  "PYTHONSTARTUP",
  "PERL5LIB",
  "PERL5OPT",
  "RUBYOPT",
  "JAVA_TOOL_OPTIONS",
  "JDK_JAVA_OPTIONS",
  "HTTP_PROXY",
  "HTTPS_PROXY",
  "ALL_PROXY",
  "NO_PROXY",
  "SSL_CERT_FILE",
  "SSL_CERT_DIR",
  "SSLKEYLOGFILE",
  "REQUESTS_CA_BUNDLE",
  "CURL_CA_BUNDLE",
  "NODE_EXTRA_CA_CERTS",
  "NODE_TLS_REJECT_UNAUTHORIZED",
  "GIT_SSL_CAINFO",
  "GIT_SSL_NO_VERIFY",
  "OPENSSL_CONF",
  "OPENSSL_ENGINES",
  "OPENSSL_MODULES",
  "GIT_SSH",
  "GIT_SSH_COMMAND",
  "GIT_ASKPASS",
  "GIT_PROXY_COMMAND",
  "GIT_EXTERNAL_DIFF",
  "GIT_PAGER",
  "GIT_EDITOR",
  "GIT_EXEC_PATH",
  "GIT_TEMPLATE_DIR",
  "GCONV_PATH",
  "SSH_ASKPASS",
  "SSH_ASKPASS_REQUIRE",
]);
const RESERVED_COMMAND_VARIABLE_PREFIXES = ["LD_", "DYLD_", "RAKAZO_", "GIT_CONFIG_", "NPM_CONFIG_"];
/** Why a variable name cannot be exported, or undefined when it can (bot-secrets.ts:144). */
export function commandVariableProblem(variable: string): "invalid" | "reserved" | undefined {
  if (!/^[A-Z_][A-Z0-9_]{0,63}$/.test(variable)) return "invalid";
  if (RESERVED_COMMAND_VARIABLE_NAMES.has(variable) || RESERVED_COMMAND_VARIABLE_PREFIXES.some((prefix) => variable.startsWith(prefix)))
    return "reserved";
  return undefined;
}
export const isBotSecretName = (name: string) => /^[a-z][a-z0-9_-]{0,63}$/.test(name);

// --- Cards (bot-secrets.ts:594-696) ---

const luhnValid = (digits: string) => {
  let sum = 0;
  for (let index = 0; index < digits.length; index++) {
    let digit = Number(digits[digits.length - 1 - index]);
    if (index % 2 === 1) {
      digit *= 2;
      if (digit > 9) digit -= 9;
    }
    sum += digit;
  }
  return sum % 10 === 0;
};
const CARD_BRANDS: [RegExp, string][] = [
  [/^4/, "Visa"],
  [/^(5[1-5]|222[1-9]|22[3-9]|2[3-6]|27[01]|2720)/, "Mastercard"],
  [/^3[47]/, "Amex"],
  [/^(6011|65|64[4-9]|622)/, "Discover"],
  [/^3(0[0-5]|[68])/, "Diners Club"],
  [/^35(2[89]|[3-8])/, "JCB"],
  [/^62/, "UnionPay"],
];
/** The card network a number belongs to, by its first digits; "Card" when it is not known. */
export const cardBrand = (number: string) => {
  const digits = number.replace(/\D/g, "");
  return CARD_BRANDS.find(([prefix]) => prefix.test(digits))?.[1] ?? "Card";
};
/** MM/YY, as checkouts and card faces show an expiry. */
export const cardExpiry = (card: { expMonth: number; expYear: number }) =>
  `${String(card.expMonth).padStart(2, "0")}/${String(card.expYear % 100).padStart(2, "0")}`;
/** What a card is called when its owner gave it no title. */
export const cardTitle = (card: { brand: string; last4: string }) => `${card.brand} ·· ${card.last4}`;
/** Parses an expiry as people type it ("08/28", "8/2028", "0828") into a month and four-digit year. */
export function parseCardExpiry(text: string): { expMonth: number; expYear: number } | undefined {
  const match = /^(\d{1,2})\s*(?:[/\-.]\s*)?(\d{2}|\d{4})$/.exec(text.trim());
  if (!match) return undefined;
  const expMonth = Number(match[1]);
  const year = Number(match[2]);
  if (expMonth < 1 || expMonth > 12) return undefined;
  return { expMonth, expYear: year < 100 ? 2000 + year : year };
}
/** Whether a card as typed can be saved (`CardSecretValue.safeParse`), and the card it saves. */
export function cardSecret(input: {
  number: string;
  expMonth: number;
  expYear: number;
  cvc: string;
  name: string;
  billing: string;
}): CardSecret | undefined {
  const number = input.number.replace(/[\s-]/g, "");
  if (!/^\d{12,19}$/.test(number) || !luhnValid(number)) return undefined;
  if (!Number.isInteger(input.expMonth) || input.expMonth < 1 || input.expMonth > 12) return undefined;
  if (!Number.isInteger(input.expYear) || input.expYear < 2000 || input.expYear > 2100) return undefined;
  const cvc = input.cvc.trim();
  if (!/^(\d{3,4})?$/.test(cvc)) return undefined;
  const name = input.name.trim();
  if (name.length > 200) return undefined;
  if (input.billing && !isBotSecretName(input.billing)) return undefined;
  return {
    number,
    expMonth: input.expMonth,
    expYear: input.expYear,
    ...(cvc ? { cvc } : {}),
    ...(name ? { name } : {}),
    ...(input.billing ? { billing: input.billing } : {}),
  };
}

// --- Contacts (bot-secrets.ts:573-592) ---

export const CONTACT_FIELD_LIMITS: Record<ContactField, number> = {
  name: 200,
  line1: 200,
  line2: 200,
  city: 100,
  region: 100,
  postalCode: 20,
  country: 100,
  phone: 40,
  email: 254,
};
/** The contact as saved (trimmed, empty fields left out), or undefined while it holds nothing or a field is too long. */
export function contactSecret(input: Record<ContactField, string>): ContactFields | undefined {
  const saved: ContactFields = {};
  for (const field of Object.keys(CONTACT_FIELD_LIMITS) as ContactField[]) {
    const text = input[field].trim();
    if (text.length > CONTACT_FIELD_LIMITS[field]) return undefined;
    if (text) saved[field] = text;
  }
  return Object.keys(saved).length ? saved : undefined;
}

// --- Logins (bot-secrets.ts:279-383, vault.ts:116-155) ---

/** An authenticator key as people paste it: a base32 secret, or an otpauth://totp link; undefined when it is neither (bot-secrets.ts:328). */
export function authenticatorKey(text: string): { secret: string; algorithm: string; digits: number; period: number } | undefined {
  if (text.trim().length > AUTHENTICATOR_KEY_MAX_LENGTH) return undefined;
  let secret = text;
  const options = { algorithm: "sha1", digits: 6, period: 30 };
  if (/^otpauth:/i.test(text.trim())) {
    if (!URL.canParse(text.trim())) return undefined;
    const url = new URL(text.trim());
    if (url.host.toLowerCase() !== "totp") return undefined;
    const params = new Map<string, string>();
    url.searchParams.forEach((value, key) => params.set(key.toLowerCase(), value));
    secret = params.get("secret") ?? "";
    const algorithm = (params.get("algorithm") ?? "SHA1").toLowerCase();
    if (algorithm !== "sha1" && algorithm !== "sha256" && algorithm !== "sha512") return undefined;
    options.algorithm = algorithm;
    options.digits = Number(params.get("digits") ?? 6);
    options.period = Number(params.get("period") ?? 30);
    if (![6, 8].includes(options.digits) || ![30, 60].includes(options.period)) return undefined;
  }
  secret = secret.replace(/[\s-]/g, "").toUpperCase();
  const padding = secret.length - secret.replace(/=+$/, "").length;
  secret = secret.slice(0, secret.length - padding);
  const remainder = secret.length % 8;
  if ([1, 3, 6].includes(remainder) || (padding > 0 && padding !== (8 - remainder) % 8)) return undefined;
  return /^[A-Z2-7]{16,256}$/.test(secret) ? { ...options, secret } : undefined;
}

/** A site as an HTTPS origin a login can be saved for (vault-items.ts:30, bot-secrets.ts:165-189). */
export function otherSiteOrigin(site: string): string | undefined {
  if (site.length > 2048 || !URL.canParse(site)) return undefined;
  const url = new URL(site);
  if (url.username || url.password || url.hostname.includes("*")) return undefined;
  return originProblem(url.origin) ? undefined : url.origin;
}
/** Other sites as typed for a login, or why they can't be saved: too many, or one that can't. */
export type OtherSites = string[] | "too_many" | "invalid";
export function typedOtherSites(text: string): OtherSites {
  const sites = text.split(/[\s,]+/).filter(Boolean);
  if (sites.length > VAULT_ALSO_ON_LIMIT) return "too_many";
  return sites.every((site) => otherSiteOrigin(site)) ? sites : "invalid";
}

const uniqueLabels = (labels: readonly string[]) => new Set(labels.map((label) => label.trim().toLowerCase())).size === labels.length;
/** The login as it would be saved (`LoginSecretValue.safeParse`), or undefined while a field or the key is not valid. */
export function loginSecret(fields: readonly LoginFieldInput[], otp?: string): { fields: LoginFieldInput[]; otp?: string } | undefined {
  if (fields.length < 1 || fields.length > LOGIN_FIELD_LIMIT) return undefined;
  const saved: LoginFieldInput[] = [];
  for (const field of fields) {
    const label = field.label.trim();
    if (label.length < 1 || label.length > 64 || field.value.length > 4096) return undefined;
    const value = field.hidden ? field.value : field.value.trim();
    if (value.length === 0) return undefined;
    saved.push({ label, value, hidden: field.hidden });
  }
  if (!uniqueLabels(saved.map((field) => field.label))) return undefined;
  const key = otp?.trim();
  if (key !== undefined && (key.length > AUTHENTICATOR_KEY_MAX_LENGTH || (key !== "" && !authenticatorKey(key)))) return undefined;
  const login = { fields: saved, ...(key !== undefined ? { otp: key } : {}) };
  return JSON.stringify(login).length <= BOT_SECRET_VALUE_MAX_LENGTH ? login : undefined;
}

/** A login's save as the editor sends it, or no save while what was typed can't be sent (core vault.ts:116). */
export function vaultLoginSave(input: {
  fields?: readonly LoginFieldInput[];
  otp: string;
  savedOtp: string;
  alsoOn: string;
  savedAlsoOn: string;
}): { keyUnreadable: boolean; sites: OtherSites; save: { secret?: VaultRevealed; alsoOn?: string[] } | undefined } {
  const { fields, otp } = input;
  const keyUnreadable = otp.trim() !== "" && !authenticatorKey(otp);
  const sites = typedOtherSites(input.alsoOn);
  const keyChanged = otp !== input.savedOtp;
  const login = fields ? loginSecret(fields, keyChanged ? otp : undefined) : undefined;
  const save =
    !Array.isArray(sites) || (fields ? !login : keyChanged)
      ? undefined
      : {
          ...(fields && login ? { secret: login } : {}),
          ...(input.alsoOn !== input.savedAlsoOn ? { alsoOn: sites } : {}),
        };
  return { keyUnreadable, sites, save };
}

/** Why a site can't be saved for an item, or undefined: the server's rules on a destination (bot-secrets.ts:194-252). */
export function originProblem(origin: string): string | undefined {
  if (!URL.canParse(origin)) return "Expected an HTTPS origin without a path, credentials, query, or fragment";
  const url = new URL(origin);
  if (url.username || url.password || url.search || url.hash || url.pathname !== "/" || url.protocol !== "https:")
    return "Expected an HTTPS origin without a path, credentials, query, or fragment";
  return undefined;
}

// --- Titles, names and the list's line (vault-items.ts server side, contracts vault-items.ts:74-111) ---

/** The title an item shows: the one its owner gave, or one read from the item itself (adapters vault-items.ts:180). */
export function vaultItemTitle(row: { name: string; origin: string; title: string }, preview: VaultItem["preview"]): string {
  if (row.title) return row.title;
  if (preview?.card) return cardTitle(preview.card);
  if (preview?.contact?.name) return preview.contact.name;
  if (URL.canParse(row.origin)) return new URL(row.origin).host.replace(/^www\./, "");
  return row.name;
}
/** A free handle for a new item, from its title: "Home" becomes home, a second "Home" home-2 (adapters vault-items.ts:268). */
export function newVaultItemName(taken: readonly string[], base: string, kind: string): string {
  const slug = base
    .normalize("NFKD")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^[^a-z]+|-$/g, "")
    .slice(0, 56);
  const stem = slug || kind;
  if (!taken.includes(stem)) return stem;
  for (let suffix = 2; ; suffix++) {
    const candidate = `${stem}-${suffix}`;
    if (!taken.includes(candidate)) return candidate;
  }
}
/** The line under an item's title in a vault list (contracts vault-items.ts:74). */
export function vaultItemSubtitle(item: VaultItem): string {
  if (!item.auth) return "";
  const { preview } = item;
  const site = URL.canParse(item.origin) ? new URL(item.origin).host.replace(/^www\./, "") : item.origin;
  const ownSite = item.title === site ? undefined : site;
  const line = (...parts: (string | undefined)[]) => parts.filter(Boolean).join(" · ");
  switch (vaultKind(item.auth.type)) {
    case "login":
      return line(preview?.username, ownSite);
    case "card":
      return line(preview?.card ? `Expires ${cardExpiry(preview.card)}` : undefined, item.note || undefined);
    case "contact": {
      const contact: ContactFields = preview?.contact ?? {};
      const address = [contact.line1, contact.city].filter(Boolean).join(", ");
      return [contact.name && contact.name !== item.title ? contact.name : undefined, address || undefined, contact.phone, contact.email]
        .filter(Boolean)
        .slice(0, 2)
        .join(" · ");
    }
    case "api_key":
      return line(kindOne.api_key, ownSite);
    case "variable":
      return `$${commandVariableName(item.name)}`;
  }
}

/** The first letter or digit, so an IPv6 site shows "1", not "[" (kinds.tsx:43). */
export const initial = (text: string): string | undefined =>
  Array.from(text)
    .find((char) => /[\p{L}\p{N}]/u.test(char))
    ?.toUpperCase();

// --- Bots (i18n vault.ts, core vault.ts:44-114) ---

export const vaultPolicyLabels: Record<VaultPolicy, string> = { allow: "Allow", ask: "Ask first", off: "Block" };
export const vaultOwnSpaceNote = () =>
  "This Space keeps its own vault. Its bots save and use items there, not here: open the Space's settings, then Vault.";
const ownVaultText = () => "This Space keeps its own vault, so its bots can't use account items.";
/** Said under an account item's bots: that this Space can't use it, or, where there are other Spaces, that a choice covers only this one's bots. */
export function vaultBotsNote(space: { ownVault: boolean; otherSpaces: boolean }): string | undefined {
  if (space.ownVault) return ownVaultText();
  if (space.otherSpaces) return "This limits only this Space's bots. Your other Spaces choose for their own.";
  return undefined;
}
/** What an item's details say of which bots may use it, or "" when every bot may. */
export function vaultBotsLine(item: {
  blockable: boolean;
  policy?: VaultPolicy;
  allBots?: boolean;
  botIds?: readonly string[];
  unusedHere: boolean;
  chosen?: readonly string[] | "loading" | "failed";
}): string {
  if (item.unusedHere) return ownVaultText();
  const blocked = item.policy === "off";
  const policy = item.blockable && (blocked || item.policy === "ask") && item.policy ? vaultPolicyLabels[item.policy] : "";
  const { chosen } = item;
  const bots =
    blocked || item.allBots !== false || chosen === "loading"
      ? ""
      : chosen === "failed"
        ? "Could not load bots. Reload to try again."
        : chosen
          ? chosen.join(", ") || "No bots"
          : item.botIds?.length
            ? "Chosen bots"
            : "No bots";
  return [policy, bots].filter(Boolean).join(" · ");
}
/** The Bots controls an item's editor shows: which policies it offers, whether bots are picked, and whether the note is said. */
export function vaultAccessControls(input: {
  kind: VaultKind;
  policy: VaultPolicy;
  access?: AgentAccess;
  bots: readonly { id: string }[];
  note?: string;
}): { policies: VaultPolicy[]; picker: boolean; note: string | undefined } {
  const { kind, policy, access, bots, note } = input;
  return {
    policies: hasVaultAccess(kind)
      ? (["allow", "ask", "off"] as const).filter((option) => option !== "ask" || kind === "login" || policy === "ask")
      : [],
    picker:
      Boolean(access) &&
      policy !== "off" &&
      bots.length > 0 &&
      (access?.allBots || access?.botIds.every((id) => bots.some((bot) => bot.id === id)) === true),
    note: note && policy !== "off" && !access?.allBots ? note : undefined,
  };
}
/** Whether items can be limited to chosen bots: yes unless the saved ones show the server can't (core vault.ts:100). */
export const vaultBotsChoosable = (items: readonly { allBots?: boolean }[] | null | undefined) =>
  !items?.length || items.some((item) => item.allBots !== undefined);

// --- Saving: what the server does with a put (adapters vault-items.ts) ---

/** The item after a save, as the server lists it: a new item takes a free name and a title read from its value. */
export function savedVaultItem(
  items: readonly VaultItem[],
  result: VaultEditorResult,
  secrets: Record<string, VaultRevealed>,
): { item: VaultItem; secret?: VaultRevealed } {
  const { destination } = result;
  const existing = destination.name ? items.find((item) => item.name === destination.name) : undefined;
  const secret = result.secret ?? (existing ? secrets[existing.name] : undefined);
  const preview: VaultItem["preview"] = (() => {
    if (destination.auth.type === "card" && secret && "card" in secret) {
      const { card } = secret;
      return {
        card: {
          brand: cardBrand(card.number),
          last4: card.number.slice(-4),
          expMonth: card.expMonth,
          expYear: card.expYear,
          ...(card.name ? { name: card.name } : {}),
          ...(card.billing ? { billing: card.billing } : {}),
        },
      };
    }
    if (destination.auth.type === "contact") return { contact: result.contact ?? existing?.preview?.contact ?? {} };
    if (destination.auth.type === "login" && secret && "fields" in secret) {
      const username = secret.fields.find((field) => !field.hidden)?.value;
      return { ...(username ? { username } : {}), ...(secret.otp ? { otp: true as const } : {}) };
    }
    return undefined;
  })();
  const origin = destination.origin && URL.canParse(destination.origin) ? new URL(destination.origin).origin : destination.origin;
  const title = result.title !== undefined ? result.title : (existing?.title ?? "");
  const name =
    destination.name ??
    newVaultItemName(
      items.map((item) => item.name),
      title || vaultItemTitle({ name: "", title: "", origin }, preview),
      vaultKind(destination.auth.type),
    );
  const limited = result.allBots === false;
  const item: VaultItem = {
    name,
    origin,
    auth: destination.auth,
    title: vaultItemTitle({ name, title, origin }, preview),
    note: result.note !== undefined ? result.note : (existing?.note ?? ""),
    ...(preview ? { preview } : {}),
    ...((result.policy ?? existing?.policy) ? { policy: result.policy ?? existing?.policy } : {}),
    allBots: result.allBots !== undefined ? result.allBots : (existing?.allBots ?? true),
    botIds: limited ? (result.botIds ?? []) : result.allBots === true ? [] : (existing?.botIds ?? []),
    ...((result.alsoOn ?? existing?.alsoOn) ? { alsoOn: result.alsoOn ?? existing?.alsoOn } : {}),
  };
  return { item, ...(secret ? { secret } : {}) };
}

/** Relative money: "$12.50" (core spending.ts:formatMinorAmount). */
export function formatMinorAmount(amount: number, currency: string): string {
  try {
    const formatter = new Intl.NumberFormat(locale(), { style: "currency", currency: currency.toUpperCase() });
    const digits = formatter.resolvedOptions().maximumFractionDigits ?? 2;
    return formatter.format(amount / 10 ** digits);
  } catch {
    return `${(amount / 100).toFixed(2)} ${currency.toUpperCase()}`;
  }
}
