// The review of a CSV export read on this device (rakazo packages/contracts/src/integrations/vault-import.ts and
// packages/i18n/src/vault.ts): the file is parsed and planned here, never uploaded.
import { loginSecret, originProblem, VAULT_ITEM_LIMIT, type VaultItem } from "./vaultModel";

export const VAULT_IMPORT_FILE_LIMIT = 5_000_000;
/** The most logins one import request sends; a larger file goes in several. */
export const VAULT_IMPORT_BATCH_LIMIT = 100;

/** One login read from an export file on the person's device. */
export type VaultImportRow = { title: string; origin: string; username: string; password: string };
export type VaultImportReason = "notHttps" | "noPassword" | "duplicate" | "invalid" | "limit";
export type VaultImportSkipped = Record<VaultImportReason, number>;
export type VaultImportResult = {
  added: number;
  skipped: VaultImportSkipped;
  /** Each sent row that wasn't saved, by its place in the rows sent. */
  notSaved: { index: number; reason: VaultImportReason }[];
};
/** A row the import leaves out, as the review names it: never a username, password or key. */
export type VaultImportProblem = { line: number; label: string; reason: VaultImportReason | "repeat" };
export type VaultCsv =
  | { rows: VaultImportRow[]; lines: number[]; skipped: VaultImportSkipped; problems: VaultImportProblem[] }
  | { error: "too_large" | "unreadable" | "no_logins" };
export type VaultImportCount = "added" | "toAdd" | "duplicate" | "repeat" | "notHttps" | "noPassword" | "full" | "notSaved";
export type VaultImportPlan = {
  rows: VaultImportRow[];
  lines: number[];
  duplicate: number;
  /** Logins that look past the room left in the Vault, before the server says. */
  full: number;
  /** Of those, the ones sent all the same. */
  pastRoom: number;
  problems: VaultImportProblem[];
  /** Rows repeating a sent one, with the place of the one they follow. */
  repeats: (VaultImportProblem & { of: number })[];
};

export const noneSkipped = (): VaultImportSkipped => ({ notHttps: 0, noPassword: 0, duplicate: 0, invalid: 0, limit: 0 });

const REASONS: VaultImportReason[] = ["notHttps", "noPassword", "duplicate", "invalid", "limit"];

// Common column names, compared without case, spaces or punctuation.
const COLUMNS = {
  title: ["name", "title", "account", "accountname", "itemname"],
  url: ["url", "uri", "loginuri", "loginurl", "website", "websiteurl", "site", "web", "hostname"],
  // Several may be present: each row uses the first that isn't empty.
  username: ["username", "user", "login", "loginusername", "loginname", "userid", "email", "emailaddress"],
  password: ["password", "loginpassword", "pass"],
};
type Column = keyof typeof COLUMNS;

/** Rows and fields of a CSV text (RFC 4180): any other quote makes the text unreadable, as reading past it would change a value. */
function csvRecords(text: string): { records: string[][]; starts: number[] } | undefined {
  const records: string[][] = [];
  const starts: number[] = [];
  let record: string[] = [];
  let field = "";
  let quoted = false;
  let closed = false;
  let line = 1;
  let start = 1;
  for (let index = text.charCodeAt(0) === 0xfeff ? 1 : 0; index < text.length; index++) {
    const char = text[index];
    if (quoted) {
      if (char !== '"') {
        field += char;
        if (char === "\n" || (char === "\r" && text[index + 1] !== "\n")) line++;
      } else if (text[index + 1] === '"') {
        field += '"';
        index++;
      } else {
        quoted = false;
        closed = true;
      }
      continue;
    }
    if (closed && char !== "," && char !== "\n" && char !== "\r") return undefined;
    closed = false;
    if (char === '"') {
      if (field !== "") return undefined;
      quoted = true;
    } else if (char === ",") {
      record.push(field);
      field = "";
    } else if (char === "\n" || char === "\r") {
      if (char === "\r" && text[index + 1] === "\n") index++;
      record.push(field);
      records.push(record);
      starts.push(start);
      start = ++line;
      record = [];
      field = "";
    } else field += char;
  }
  if (quoted) return undefined;
  if (field !== "" || record.length) {
    records.push([...record, field]);
    starts.push(start);
  }
  return { records, starts };
}

const blank = (record: string[]) => record.every((value) => value.trim() === "");
// 80 UTF-16 units, as a title holds, without leaving half of a character such as an emoji.
const shortTitle = (text: string) => text.slice(0, 80).replace(/[\uD800-\uDBFF]$/u, "");

/**
 * A cell may list several sites, split by commas or lines; the login is saved for the first HTTPS one. A site written without a scheme
 * is taken as HTTPS when its host has a dot, and a host's trailing dot is dropped.
 */
function vaultImportOrigin(cell: string): string | undefined {
  for (const site of cell.split(/[,\r\n]+/u).map((part) => part.trim())) {
    const bare = !site.includes("://");
    const url = bare ? `https://${site}` : site;
    if (!URL.canParse(url)) continue;
    const parsed = new URL(url);
    parsed.hostname = parsed.hostname.replace(/\.$/u, "");
    // URL parsing reads "3.14" as the address 3.0.0.14, so a number needs all four parts as written.
    let written: string;
    try {
      written = decodeURIComponent(site.replace(/[\t\r\n]/gu, "").match(/^[^\\/?#:]*/u)?.[0] ?? "").replace(/\.$/u, "");
    } catch {
      continue;
    }
    if (bare && (!parsed.hostname.includes(".") || (/^(\d+\.){3}\d+$/u.test(parsed.hostname) && !/^(\d+\.){3}\d+$/u.test(written))))
      continue;
    if (parsed.protocol === "https:" && !parsed.username && !parsed.password) return parsed.origin;
  }
  return undefined;
}

/** The logins in a password manager's CSV export, matched by column name, never by vendor. */
export function parseVaultCsv(text: string): VaultCsv {
  if (text.length > VAULT_IMPORT_FILE_LIMIT) return { error: "too_large" };
  const read = csvRecords(text);
  if (!read) return { error: "unreadable" };
  const { records, starts } = read;
  // Blank records are skipped. A row is named by the file's line it starts on, the header's being 1.
  const start = records.findIndex((record) => !blank(record));
  const header = records[start] ?? [];
  const body = start < 0 ? [] : records.slice(start + 1);
  const keys = header.map((name) => name.toLowerCase().replace(/[^a-z0-9]/gu, ""));
  const columns = Object.fromEntries(
    (Object.keys(COLUMNS) as Column[]).map((column) => [
      column,
      COLUMNS[column].flatMap((alias) => keys.flatMap((key, index) => (key === alias ? [index] : []))),
    ]),
  ) as Record<Column, number[]>;
  if (!columns.url.length || !columns.password.length) return { error: "no_logins" };
  // Trimmed, so never used for the password: that is read below exactly as the file has it.
  const value = (record: string[], column: Column) => columns[column].map((index) => (record[index] ?? "").trim()).find(Boolean) ?? "";
  const skipped = noneSkipped();
  const rows: VaultImportRow[] = [];
  const lines: number[] = [];
  const problems: VaultImportProblem[] = [];
  for (const [index, record] of body.entries()) {
    if (blank(record)) continue;
    const line = starts[start + 1 + index] ?? 0;
    // More cells than the header: a comma in an unquoted value shifted them, so no cell can be trusted.
    if (record.length > header.length) {
      skipped.invalid++;
      problems.push({ line, label: "", reason: "invalid" });
      continue;
    }
    const origin = vaultImportOrigin(value(record, "url"));
    // The first that isn't empty, as for the other columns, but a password keeps its spaces.
    const password = columns.password.map((at) => record[at] ?? "").find(Boolean) ?? "";
    const row: VaultImportRow = {
      title: shortTitle(value(record, "title")).trim(),
      origin: origin ?? "",
      username: value(record, "username"),
      password,
    };
    const reason: VaultImportReason | undefined = !origin
      ? "notHttps"
      : !password
        ? "noPassword"
        : // Also what the server refuses: a site no login may be for, or a value too long once saved.
          row.title.length > 80 ||
            row.origin.length > 2048 ||
            row.username.length > 4096 ||
            row.password.length > 4096 ||
            originProblem(origin) ||
            !loginSecret(vaultImportLogin(row).fields)
          ? "invalid"
          : undefined;
    if (reason) {
      skipped[reason]++;
      const title = shortTitle(value(record, "title"));
      problems.push({ line, label: title || (origin ? new URL(origin).host : ""), reason });
    } else {
      rows.push(row);
      lines.push(line);
    }
  }
  return { rows, lines, skipped, problems };
}

/** The login an import saves for a row: its username, when it has one, and its password. */
export function vaultImportLogin(row: VaultImportRow) {
  return {
    fields: [
      ...(row.username.trim() ? [{ label: "Username", value: row.username, hidden: false }] : []),
      { label: "Password", value: row.password, hidden: true },
    ],
  };
}

/** What makes two logins one to an import: the site and the username, trimmed. */
const vaultLoginKey = (origin: string, username = "") => JSON.stringify([origin, username.trim()]);
const importLabel = (row: VaultImportRow) => row.title || new URL(row.origin).host;

/**
 * The rows to send: a login already saved for the same site (its own or one it is also on) and username is left out and counted.
 * Every other row is sent once, up to what one import takes; a repeat in the file takes no place either.
 */
export function newVaultImportRows(
  rows: readonly VaultImportRow[],
  saved: readonly VaultItem[],
  lines: readonly number[] = [],
): VaultImportPlan {
  const known = new Set(
    saved.flatMap((item) =>
      // One whose value the list couldn't read may be anyone's: the server checks it.
      item.auth?.type === "login" && item.preview
        ? [item.origin, ...(item.alsoOn ?? [])].map((site) => vaultLoginKey(site, item.preview?.username ?? undefined))
        : [],
    ),
  );
  const plan = {
    rows: [] as VaultImportRow[],
    lines: [] as number[],
    problems: [] as VaultImportProblem[],
    repeats: [] as (VaultImportProblem & { of: number })[],
  };
  const sent = new Map<string, number>();
  for (const [index, row] of rows.entries()) {
    const line = lines[index] ?? index + 1;
    const id = vaultLoginKey(row.origin, row.username);
    const of = sent.get(id);
    if (of !== undefined) {
      plan.repeats.push({ line, label: importLabel(row), reason: "repeat", of });
      continue;
    }
    const reason = known.has(id) ? "duplicate" : plan.rows.length >= VAULT_ITEM_LIMIT ? "limit" : undefined;
    if (reason) plan.problems.push({ line, label: importLabel(row), reason });
    else {
      sent.set(id, plan.rows.length);
      plan.rows.push(row);
      plan.lines.push(line);
    }
  }
  const unsent = plan.problems.filter(({ reason }) => reason === "limit").length;
  const pastRoom = Math.max(0, plan.rows.length - Math.max(0, VAULT_ITEM_LIMIT - saved.length));
  return { ...plan, duplicate: plan.problems.length - unsent, full: unsent + pastRoom, pastRoom };
}

// Before the server answers, a repeat is just that. Once it answered, a repeat of a login it saved is already saved, and a repeat
// of one it turned down is turned down the same way.
function repeatAnswers(plan: Pick<VaultImportPlan, "repeats">, result?: VaultImportResult) {
  return plan.repeats.map(({ of, ...repeat }) => ({
    ...repeat,
    reason: result ? (result.notSaved.find(({ index }) => index === of)?.reason ?? "duplicate") : repeat.reason,
  }));
}

/** The rows left out, by their place in the file: what the file and the vault left out, then what the server turned down. */
export function vaultImportProblems(
  file: readonly VaultImportProblem[],
  plan: VaultImportPlan,
  result?: VaultImportResult,
): VaultImportProblem[] {
  const server = (result?.notSaved ?? []).flatMap(({ index, reason }) => {
    const row = plan.rows[index];
    return row ? [{ line: plan.lines[index] ?? index + 1, label: importLabel(row), reason }] : [];
  });
  return [...file, ...plan.problems, ...server, ...repeatAnswers(plan, result)].sort((left, right) => left.line - right.line);
}

/** What an import review shows, before saving and after. Only the first count is shown at zero. */
export function vaultImportCounts(
  skipped: VaultImportSkipped,
  plan: VaultImportPlan,
  result?: VaultImportResult,
): [VaultImportCount, number][] {
  const server = { ...(result?.skipped ?? noneSkipped()) };
  let repeats = 0;
  for (const { reason } of repeatAnswers(plan, result)) {
    if (reason === "repeat") repeats++;
    else server[reason]++;
  }
  const counts: [VaultImportCount, number][] = [
    result ? ["added", result.added] : ["toAdd", plan.rows.length - plan.pastRoom],
    ["duplicate", plan.duplicate + server.duplicate],
    ["repeat", repeats],
    ["notHttps", skipped.notHttps + server.notHttps],
    ["noPassword", skipped.noPassword + server.noPassword],
    // Before saving, a guess; after, what the server found had no room.
    ["full", result ? plan.full - plan.pastRoom + server.limit : plan.full],
    ["notSaved", skipped.invalid + server.invalid],
  ];
  return counts.filter(([, count], index) => index === 0 || count > 0);
}

/** Sends `rows` a batch at a time and answers as one request for all of them would (rakazo `sendVaultImport`). */
export async function sendVaultImport(
  rows: readonly VaultImportRow[],
  send: (rows: VaultImportRow[]) => Promise<VaultImportResult>,
): Promise<VaultImportResult> {
  const merged: VaultImportResult = { added: 0, skipped: noneSkipped(), notSaved: [] };
  for (let offset = 0; offset < rows.length; offset += VAULT_IMPORT_BATCH_LIMIT) {
    if (merged.skipped.limit > 0) {
      for (let index = offset; index < rows.length; index++) {
        merged.skipped.limit++;
        merged.notSaved.push({ index, reason: "limit" });
      }
      break;
    }
    const result = await send(rows.slice(offset, offset + VAULT_IMPORT_BATCH_LIMIT));
    merged.added += result.added;
    for (const reason of REASONS) merged.skipped[reason] += result.skipped[reason];
    for (const { index, reason } of result.notSaved) merged.notSaved.push({ index: offset + index, reason });
  }
  return merged;
}

// --- Copy (rakazo packages/i18n/src/vault.ts:170-231) ---

export const vaultImportLabels: Record<VaultImportCount, string> = {
  added: "Added",
  toAdd: "To add",
  duplicate: "Already saved",
  repeat: "Repeated in the file",
  notHttps: "Not on an HTTPS site",
  noPassword: "No password", // betterleaks:allow
  full: "Vault full",
  notSaved: "Not saved",
};
/** Said in the review of logins about to be added, where no item's Bots setting is in sight. */
export const vaultImportBotsNote = "Bots can use each imported login until you change its Bots setting.";
const reasonLabels: Record<VaultImportReason | "repeat", string> = {
  notHttps: vaultImportLabels.notHttps,
  noPassword: vaultImportLabels.noPassword,
  duplicate: vaultImportLabels.duplicate,
  repeat: vaultImportLabels.repeat,
  invalid: vaultImportLabels.notSaved,
  limit: vaultImportLabels.full,
};
export const vaultImportFileProblems = {
  too_large: "This file is too large to import.",
  unreadable: "This file can't be read as CSV.",
  no_logins: "No website and password columns found.",
};

// A short list: the counts already say how many, and a long export would bury the review.
const IMPORT_PROBLEMS_SHOWN = 5;

/** An import review's left-out rows, one line each by row and site, never by username. */
export function vaultImportProblemLines(problems: readonly VaultImportProblem[]): string[] {
  const shown = problems.slice(0, IMPORT_PROBLEMS_SHOWN);
  const more = Math.max(0, problems.length - IMPORT_PROBLEMS_SHOWN);
  return [
    ...shown.map(({ line, label, reason }) => [`Row ${line}`, label, reasonLabels[reason]].filter(Boolean).join(" · ")),
    ...(more > 0 ? [`And ${more} more`] : []),
  ];
}
