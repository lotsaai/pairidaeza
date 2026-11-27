import { Text, View } from "nsh";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/icons";
import { initial, type VaultKind } from "./vaultModel";

const kindIcons: Record<VaultKind, IconName> = {
  login: "key-round",
  card: "credit-card",
  contact: "map-pin",
  api_key: "braces",
  variable: "square-terminal",
};

/** The initial of a site's own name, so `app.example.com` shows "E", not "A" (rakazo kinds.tsx `siteLetter`). */
function siteLetter(origin: string | undefined): string | undefined {
  if (!origin || !URL.canParse(origin)) return undefined;
  const { hostname } = new URL(origin);
  // shortcut: the last two labels, three under a two-letter country code with a generic second level (co.uk); upgrade to the public suffix list (rakazo uses tldts) when sites under other suffixes show the wrong letter.
  const labels = hostname.split(".");
  const generic =
    labels.length > 2 &&
    labels[labels.length - 1]!.length === 2 &&
    ["co", "com", "org", "net", "ac", "gov", "edu"].includes(labels[labels.length - 2]!);
  const domain = labels.slice(generic ? -3 : -2).join(".");
  return initial(domain || hostname);
}

/**
 * An item's icon. A login shows its site's first letter on an inverted plate, as a site's own mark would stand out;
 * everything else shows its kind. (rakazo shows the site's icon, fetched through the API, first: the server has none to fetch here.)
 * `compact` is the menu's bare icon: no plate, 20 points.
 */
export function VaultTile(props: { kind: VaultKind | null; title: string; origin?: string; compact?: boolean }) {
  const letter = () => (props.kind === "login" && !props.compact ? (siteLetter(props.origin) ?? initial(props.title)) : undefined);
  return (
    <View
      class={`shrink-0 items-center justify-center ${props.compact ? "size-5" : `size-9 rounded-md ${letter() ? "bg-foreground" : "bg-accent"}`}`}
    >
      <If when={letter()} else={<Icon name={props.kind ? kindIcons[props.kind] : "key-round"} size={16} tone="foreground" />}>
        {(text) => <Text class="text-sm font-semibold text-background">{text()}</Text>}
      </If>
    </View>
  );
}
