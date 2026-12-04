import { cleanup, effect, type JSX, signal, Text, View } from "nsh";
import { allBots } from "../../bots";
import { IconButton } from "../../../components/IconButton";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { TextButton } from "../../../components/TextButton";
import { useCopyText } from "../../../components/useCopyText";
import { VaultItemActivity, VaultItemUses } from "./VaultItemActivity";
import {
  cardExpiry,
  type CardSecret,
  commandVariableName,
  type ContactFields,
  hasVaultAccess,
  isBotSecretName,
  kindOne,
  otherSitesText,
  siteHost,
  type VaultAuth,
  vaultBotsLine,
  type VaultItem,
  vaultKind,
  type VaultRevealed,
  type VaultUse,
} from "../vaultModel";
import { VaultTile } from "./VaultTile";

/** How long a shown value stays on screen. */
export const REVEAL_MS = 30_000;

const MASK = "••••••••";

/** One line of an item: its label, its value, and what can be done with the value (rakazo `DetailRow`). */
type Row = {
  key: string;
  label: string;
  text: string;
  mono?: boolean;
  tabular?: boolean;
  copy?: string;
  /** The value's show and hide button sits on this row. */
  show?: boolean;
  testId?: string;
};

function addressLines(contact: ContactFields) {
  const place = [contact.city, [contact.region, contact.postalCode].filter(Boolean).join(" ")].filter(Boolean).join(", ");
  return [contact.line1, contact.line2, place, contact.country].filter(Boolean).join("\n");
}

function DetailRow(props: { row: Row; first: boolean; action?: JSX.Element }) {
  const { copied, copy } = useCopyText();
  return (
    <View class={`min-h-11 flex-row items-center gap-3 py-2 ${props.first ? "" : "border-t border-border"}`} testID={props.row.testId}>
      <Text class="w-28 shrink-0 text-[13px] text-muted-foreground">{props.row.label}</Text>
      <Text
        class={`min-w-0 flex-1 text-sm text-foreground ${props.row.mono ? "font-mono text-[13px]" : ""} ${props.row.tabular ? "tabular-nums" : ""}`}
      >
        {props.row.text}
      </Text>
      {props.action}
      <If when={props.row.copy}>
        {(text) => (
          <IconButton small icon={copied() ? "check" : "copy"} label={copied() ? "Copied" : "Copy"} onPress={() => void copy(text())} />
        )}
      </If>
    </View>
  );
}

/**
 * One vault item, opened from the list in Settings' own panel: what it holds, with protected values masked until the owner
 * confirms it's them, and Edit and Remove (rakazo `VaultItemDetail`).
 */
export function VaultItemDetail(props: {
  /** An account item seen from a Space that keeps its own vault, whose bots never use it. */
  ownVault: boolean;
  item: VaultItem;
  /** Saved contacts' titles by name, for a card's billing address. */
  contactTitles: Record<string, string>;
  uses: VaultUse[];
  busy: boolean;
  error: string | null;
  /** Back to the list. */
  onClose: () => void;
  /** Resolves with the value, or null when the person didn't confirm. */
  onReveal: () => Promise<VaultRevealed | null>;
  /** Opens the editor; a login or card brings its revealed value to start from. */
  onEdit: (revealed?: VaultRevealed) => void;
  onRemove: () => Promise<boolean>;
}) {
  // An item saved under a name the current rules refuse can only be removed.
  const auth = (): VaultAuth | null => (props.item.auth && isBotSecretName(props.item.name) ? props.item.auth : null);
  const kind = () => {
    const current = auth();
    return current ? vaultKind(current.type) : null;
  };
  const itemKindLabel = () => {
    const current = kind();
    return current ? kindOne[current] : "These saved settings can't be read. Remove it and add it again.";
  };
  const revealed = signal<VaultRevealed | null>(null);
  const revealing = signal(false);
  const confirmingRemove = signal(false);
  const usesOpen = signal(false);
  let attempt = 0;
  cleanup(() => {
    attempt += 1;
  });
  effect(() => {
    // Revealing again restarts the hide timer: each reveal is a new value.
    if (!revealed()) return;
    const timer = setTimeout(hide, REVEAL_MS);
    cleanup(() => clearTimeout(timer));
  });

  function hide() {
    attempt += 1;
    revealed.set(null);
    revealing.set(false);
  }
  async function reveal(): Promise<VaultRevealed | null> {
    const current = ++attempt;
    revealing.set(true);
    try {
      const shown = await props.onReveal();
      if (current !== attempt) return null;
      // A copy, so revealing again restarts the hide timer.
      if (shown) revealed.set({ ...shown });
      return shown;
    } finally {
      if (current === attempt) revealing.set(false);
    }
  }
  async function edit() {
    if (kind() === "login" || kind() === "card") {
      const shown = revealed() ?? (await reveal());
      if (!shown) return;
      hide();
      props.onEdit(shown);
    } else props.onEdit();
  }

  const rows = (): Row[] => {
    const item = props.item;
    const current = auth();
    const shown = revealed();
    const revealedValue = shown && "value" in shown ? shown.value : undefined;
    const revealedCard: CardSecret | undefined = shown && "card" in shown ? shown.card : undefined;
    const card = item.preview?.card;
    const contact = item.preview?.contact;
    const list: Row[] = [];
    if (current && kind() === "login") {
      list.push({ key: "site", label: "Site", text: siteHost(item.origin), copy: item.origin });
      if (item.alsoOn?.length) list.push({ key: "also-on", label: "Also on", text: otherSitesText(item.alsoOn) });
      if (shown && "fields" in shown) {
        shown.fields.forEach((field, index) =>
          list.push({
            key: `field-${index}`,
            testId: "vault-item-field",
            label: field.label,
            text: field.value,
            mono: field.hidden,
            copy: field.value,
            show: index === 0,
          }),
        );
      } else {
        if (item.preview?.username)
          list.push({ key: "username", label: "Username", text: item.preview.username, copy: item.preview.username });
        list.push({ key: "password", label: "Password", text: MASK, mono: true, show: true });
      }
      // Shown and hidden with the password: the same reveal holds both.
      const otp = shown && "fields" in shown ? (shown.otp ?? undefined) : undefined;
      if (item.preview?.otp || otp)
        list.push({ key: "otp", label: "Authenticator key", text: otp ?? MASK, mono: true, copy: otp, testId: "vault-item-otp" });
    }
    if (current && kind() === "card" && card) {
      const number = revealedCard?.number.replace(/(\d{4})(?=\d)/gu, "$1 ");
      list.push(
        {
          key: "number",
          label: "Number",
          text: number ?? `•••• ${card.last4}`,
          mono: true,
          tabular: true,
          copy: revealedCard?.number,
          show: true,
          testId: "vault-item-card-number",
        },
        { key: "expiry", label: "Expires", text: cardExpiry(card), copy: cardExpiry(card) },
        {
          key: "cvc",
          label: "Security code",
          text: revealedCard ? (revealedCard.cvc ?? "") : "•••",
          mono: true,
          copy: revealedCard?.cvc ?? undefined,
        },
      );
      if (card.name) list.push({ key: "name", label: "Name on card", text: card.name, copy: card.name });
      // A billing contact removed since the card was saved shows as no billing address.
      const billingTitle = card.billing ? props.contactTitles[card.billing] : undefined;
      if (billingTitle) list.push({ key: "billing", label: "Billing address", text: billingTitle });
    }
    if (current && kind() === "contact" && contact) {
      const address = addressLines(contact);
      if (contact.name) list.push({ key: "name", label: "Full name", text: contact.name, copy: contact.name });
      if (address) list.push({ key: "address", label: "Address", text: address, copy: address });
      if (contact.phone) list.push({ key: "phone", label: "Phone", text: contact.phone, copy: contact.phone });
      if (contact.email) list.push({ key: "email", label: "Email", text: contact.email, copy: contact.email });
    }
    if (current && (kind() === "api_key" || kind() === "variable")) {
      if (current.type === "command") {
        const variable = `$${commandVariableName(item.name)}`;
        list.push({ key: "variable", label: "Variable", text: variable, mono: true, copy: variable });
      } else {
        list.push({ key: "site", label: "Site", text: item.origin, copy: item.origin });
        list.push({
          key: "type",
          label: "Type",
          text:
            current.type === "header"
              ? `Header "${current.name}"`
              : current.type === "basic"
                ? `Basic auth (${current.username})`
                : "Bearer token",
        });
      }
      list.push({
        key: "value",
        label: "Value",
        text: revealedValue ?? MASK,
        mono: true,
        copy: revealedValue,
        show: true,
        testId: "vault-item-value",
      });
    }
    if (item.note) list.push({ key: "note", label: "When to use", text: item.note });
    // The bots it is limited to are named, never as every bot when it can't be read.
    const chosen = allBots()
      .filter((bot) => item.botIds?.includes(bot.id))
      .map((bot) => bot.name);
    const itemKind = kind();
    const access = itemKind
      ? vaultBotsLine({
          blockable: hasVaultAccess(itemKind),
          policy: item.policy ?? undefined,
          allBots: item.allBots ?? undefined,
          botIds: item.botIds ?? undefined,
          unusedHere: props.ownVault,
          chosen,
        })
      : "";
    if (access) list.push({ key: "access", label: "Bots", text: access, testId: "vault-item-access-detail" });
    return list;
  };

  const showButton = () => (
    <IconButton
      small
      icon={revealed() ? "eye-off" : "eye"}
      label={revealed() ? "Hide" : "Show"}
      testID="vault-item-show"
      disabled={props.busy || revealing()}
      onPress={() => (revealed() ? hide() : void reveal())}
    />
  );

  return (
    <If when={!usesOpen()} else={<VaultItemUses title={props.item.title} uses={props.uses} onBack={() => usesOpen.set(false)} />}>
      <View class="gap-4" testID="vault-item-detail">
        <SettingsPageHeader
          title={props.item.title}
          leading={<VaultTile kind={kind()} title={props.item.title} origin={props.item.origin} />}
          subtitle={itemKindLabel()}
          onBack={() => !props.busy && props.onClose()}
        />
        <If when={rows().length > 0}>
          <View>
            <Each of={rows()} key={(row) => row.key}>
              {(row, index) => <DetailRow row={row()} first={index() === 0} action={row().show ? showButton() : undefined} />}
            </Each>
          </View>
        </If>
        <VaultItemActivity uses={props.uses} onOpen={() => usesOpen.set(true)} />
        <If when={props.error}>
          {(error) => (
            <Text role="alert" class="text-[13px] text-destructive">
              {error()}
            </Text>
          )}
        </If>
        <If
          when={confirmingRemove()}
          else={
            <View class="flex-row gap-2">
              <If when={auth()}>
                <TextButton label="Edit" variant="secondary" disabled={props.busy || revealing()} onPress={() => void edit()} />
              </If>
              <View class="flex-1" />
              <TextButton
                label="Remove"
                variant="danger"
                disabled={props.busy}
                onPress={() => {
                  hide();
                  confirmingRemove.set(true);
                }}
              />
            </View>
          }
        >
          <View class="gap-2">
            <Text class="text-[13px] text-foreground">{`Remove ${props.item.title}? Bots will no longer be able to use it.`}</Text>
            <View class="flex-row gap-2">
              <TextButton label="Remove" variant="destructive" disabled={props.busy} onPress={() => void props.onRemove()} />
              <TextButton label="Cancel" variant="ghost" disabled={props.busy} onPress={() => confirmingRemove.set(false)} />
            </View>
          </View>
        </If>
      </View>
    </If>
  );
}
