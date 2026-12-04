/** Complete tokens only, never substrings of prose or short handles (rakazo's `isOpaqueName`, packages/core/src/bots/display-name.ts:5). */
function isOpaqueName(name: string): boolean {
  return (
    /^__[A-Za-z0-9_-]+__$/u.test(name) ||
    /^\p{AHex}{8}(?:-\p{AHex}{4}){3}-\p{AHex}{12}$/iu.test(name) ||
    (/^c[a-z0-9]{24}$/u.test(name) && /[0-9]/u.test(name)) ||
    (/^[a-z][a-z0-9]{23}$/u.test(name) && /[0-9]/u.test(name)) ||
    (/^[A-Za-z0-9_-]{20,}$/u.test(name) &&
      /[a-z]/u.test(name) &&
      /[A-Z]/u.test(name) &&
      /[0-9]/u.test(name) &&
      !/^[A-Za-z_-]+[0-9]+$/u.test(name) &&
      !/^[A-Za-z][a-z]*(?:[A-Z][a-z]+|[0-9]|[_-][A-Za-z][a-z]+)*$/u.test(name))
  );
}

/** The name as written, or `fallback` for an empty, symbol-only or opaque one (rakazo's `displayName`, display-name.ts:22). */
export function displayName(name: string | null | undefined, fallback: string): string {
  const trimmed = name?.trim() ?? "";
  return trimmed && /[\p{L}\p{N}]/u.test(trimmed) && !isOpaqueName(trimmed) ? trimmed : fallback;
}

/** What names the account: its name unless that is its email's, with its initial and picture (rakazo's `accountDisplay`, display-name.ts:27). */
export function accountDisplay(
  account: { name?: string | null; email?: string | null; image?: string | null },
  fallback: string,
): { label: string; initial: string | null; image: string | null } {
  const email = account.email?.trim() ?? "";
  const name = displayName(account.name, "");
  const comparable = name.toLowerCase();
  const emailDerived = email && (comparable === email.toLowerCase() || comparable === email.split("@")[0]?.toLowerCase());
  const label = (emailDerived ? "" : name) || email || fallback;
  return {
    label,
    initial: label.match(/[\p{L}\p{N}]/u)?.[0]?.toUpperCase() ?? null,
    image: account.image || null,
  };
}
