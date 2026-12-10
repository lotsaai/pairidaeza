import { signal, Text, View } from "nsh";
import { failureText } from "../../../components/FailureNote";
import { FailureNote } from "../../../components/FailureNote";
import { Input } from "../../../components/Input";
import { formatRelativeTime } from "../../../lib/relativeTime";
import { SelectField } from "../../../components/SelectField";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsRow } from "../../../components/SettingsRow";
import { TextButton } from "../../../components/TextButton";
import { formatMinorAmount } from "../../vault";

import type { SpendingCurrency, SpendingLimit, SpendingPayment, SpendingPeriod, SpendingStatus } from "pairidaeza/native";

export type { SpendingCurrency, SpendingLimit, SpendingPayment, SpendingPeriod, SpendingStatus };

// rakazo packages/contracts/src/billing/payments.ts:124, :132
const SPENDING_CURRENCIES: SpendingCurrency[] = ["usd", "eur", "gbp", "ils"];
const MAX_SPENDING_LIMIT = 100_000_000;
const MAX_AMOUNT = 2_147_483_647;
const FIRST_PAYMENTS = 5;

const periods: { value: SpendingPeriod; title: string }[] = [
  { value: "day", title: "Daily" },
  { value: "week", title: "Weekly" },
  { value: "month", title: "Monthly" },
  { value: "none", title: "No reset" },
];
const currencies = SPENDING_CURRENCIES.map((currency) => ({ value: currency, title: currency.toUpperCase() }));

// rakazo packages/core/src/billing/spending.ts:68-100 (minorUnits, parseLimitInput)
const GROUPED = /^(\d{1,3}(?:([.,\s])\d{3})(?:\2\d{3})*)(?:([.,])(\d{1,2}))?$/u;
const PLAIN = /^(?=[.,]?\d)(\d*)(?:[.,](\d{1,2}))?$/u;
function minorUnits(number: string): number | null {
  const text = number
    .replace(/[\u00a0\u202f]/gu, " ")
    .trim()
    .replace(/[.,]$/u, "");
  const grouped = GROUPED.exec(text);
  const plain = grouped ? null : PLAIN.exec(text);
  if (grouped && grouped[3] === grouped[2]) return null;
  const whole = grouped ? grouped[1]?.replace(/[.,\s]/gu, "") : plain?.[1];
  const fraction = grouped ? grouped[4] : plain?.[2];
  if (whole === undefined) return null;
  const amount = Number(whole) * 100 + Number((fraction ?? "").padEnd(2, "0"));
  return Number.isSafeInteger(amount) && amount <= MAX_AMOUNT ? amount : null;
}
function parseLimitInput(text: string): number | null {
  const trimmed = text.trim();
  const leadingDecimal = /^[.,]\d{1,2}$/u.test(trimmed);
  if (!leadingDecimal && !/^\d(?:[\d.,\s\u00a0\u202f]*\d)?[.,]?$/u.test(trimmed)) return null;
  const amount = minorUnits(trimmed);
  return amount && amount <= MAX_SPENDING_LIMIT ? amount : null;
}

function summary({ amount, currency, period }: SpendingLimit) {
  const shown = formatMinorAmount(amount, currency);
  if (period === "day") return `${shown} a day`;
  if (period === "week") return `${shown} a week`;
  if (period === "month") return `${shown} a month`;
  return `${shown} in total`;
}

/** Recent payments: the first five, then the rest on request. */
function RecentPayments(props: { payments: SpendingPayment[] }) {
  const all = signal(false);
  const shown = () => (all() ? props.payments : props.payments.slice(0, FIRST_PAYMENTS));
  return (
    <SettingsRow label="Recent payments">
      <View>
        <Each of={shown()} key={(payment) => payment.id}>
          {(payment, index) => (
            <View class={`flex-row items-baseline justify-between gap-4 py-2 ${index() === 0 ? "" : "border-t border-border"}`}>
              <View class="min-w-0 shrink">
                <Text class="truncate text-[13px] text-foreground">{payment().site}</Text>
                <Text class="truncate text-xs text-muted-foreground">
                  {[payment().botName, formatRelativeTime(payment().createdAt)].filter(Boolean).join(" · ")}
                </Text>
              </View>
              <Text class="shrink-0 text-[13px] tabular-nums text-foreground">
                {formatMinorAmount(payment().amount, payment().currency)}
              </Text>
            </View>
          )}
        </Each>
      </View>
      <If when={!all() && props.payments.length > FIRST_PAYMENTS}>
        <View class="-ms-2 self-start">
          <TextButton label="Show all" variant="ghost" onPress={() => all.set(true)} />
        </View>
      </If>
    </SettingsRow>
  );
}

/** The account's spending limit, once the user has a way to pay (rakazo `SpendingLimitSettings`). */
export function SpendingLimitSettings(props: {
  status: SpendingStatus;
  payments: SpendingPayment[];
  /** Saves the limit, or removes it with null; rejects when the server refuses. */
  onSave: (limit: SpendingLimit | null) => Promise<void>;
}) {
  const editing = signal<SpendingLimit | null>(null);
  const amountText = signal("");
  const saving = signal(false);
  const failure = signal<string | null>(null);
  let retry: SpendingLimit | null = null;
  const amount = () => parseLimitInput(amountText());

  function spentText({ currency, period }: SpendingLimit) {
    const shown = formatMinorAmount(props.status.spent, currency);
    if (period === "day") return `${shown} spent today`;
    if (period === "week") return `${shown} spent this week`;
    if (period === "month") return `${shown} spent this month`;
    return `${shown} spent`;
  }
  function edit() {
    const limit = props.status.limit;
    editing.set(limit ?? { amount: 0, currency: "usd", period: "month" });
    amountText.set(limit ? String(limit.amount / 100) : "");
    failure.set(null);
  }
  async function run(next: SpendingLimit | null) {
    if (saving()) return;
    retry = next;
    saving.set(true);
    failure.set(null);
    try {
      await props.onSave(next);
      editing.set(null);
    } catch (error) {
      failure.set(failureText(error));
    } finally {
      saving.set(false);
    }
  }
  function submit() {
    const current = editing();
    const value = amount();
    if (current && value !== null) void run({ ...current, amount: value });
  }

  return (
    <If when={props.status.shown}>
      <SettingsGroup>
        <SettingsRow
          first
          label="Spending limit"
          control={
            editing() ? undefined : (
              <>
                <Text class="text-[13px] text-muted-foreground">{props.status.limit ? summary(props.status.limit) : "None"}</Text>
                <TextButton label={props.status.limit ? "Edit" : "Set"} onPress={edit} />
              </>
            )
          }
        >
          <If when={props.status.limit && !editing()}>
            <Text class="-mt-1 text-[13px] text-muted-foreground">{props.status.limit ? spentText(props.status.limit) : ""}</Text>
          </If>
          <If when={editing()}>
            {(current) => (
              <View class="flex-row flex-wrap items-center gap-2">
                <Input
                  accessibilityLabel="Amount"
                  keyboardType="decimal-pad"
                  class="w-28"
                  value={amountText()}
                  readonly={saving()}
                  autoFocus
                  onChange={({ value }) => amountText.set(value)}
                  onSubmit={submit}
                />
                <SelectField
                  label="Currency"
                  class="w-24"
                  items={currencies}
                  value={current().currency}
                  disabled={saving()}
                  onChange={(value) => editing.update((limit) => (limit ? { ...limit, currency: value as SpendingCurrency } : limit))}
                />
                <SelectField
                  label="Resets"
                  class="w-32"
                  items={periods}
                  value={current().period}
                  disabled={saving()}
                  onChange={(value) => editing.update((limit) => (limit ? { ...limit, period: value as SpendingPeriod } : limit))}
                />
                <TextButton label="Save" variant="primary" disabled={saving() || amount() === null} onPress={submit} />
                <TextButton label="Cancel" variant="ghost" disabled={saving()} onPress={() => editing.set(null)} />
                <If when={props.status.limit}>
                  <TextButton label="Remove" variant="danger" disabled={saving()} onPress={() => void run(null)} />
                </If>
              </View>
            )}
          </If>
          <If when={failure()}>
            <FailureNote message={failure() ?? ""} onDismiss={() => failure.set(null)} onRetry={() => void run(retry)} />
          </If>
        </SettingsRow>
        <If when={props.payments.length > 0}>
          <RecentPayments payments={props.payments} />
        </If>
      </SettingsGroup>
    </If>
  );
}
