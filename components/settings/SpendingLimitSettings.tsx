import { signal, Text, View } from "nsh";
import { dismiss, failedOp, isPending, type OpRef } from "../../ops";
import { Input } from "../ui/Input";
import { formatRelativeTime } from "./relativeTime";
import { SelectField } from "../ui/SelectField";
import { SettingsGroup } from "./SettingsGroup";
import { SettingsRow } from "./SettingsRow";
import { TextButton } from "../ui/TextButton";
import { formatMinorAmount } from "./vaultModel";

export type SpendingCurrency = "usd" | "eur" | "gbp" | "ils";
export type SpendingPeriod = "day" | "week" | "month" | "none";
export type SpendingLimit = { amount: number; currency: SpendingCurrency; period: SpendingPeriod };
export type SpendingStatus = { limit: SpendingLimit | null; spent: number; shown: boolean };
export type SpendingPayment = { id: string; site: string; amount: number; currency: string; botName: string | null; createdAt: string };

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
const GROUPED = /^(\d{1,3}(?:([.,\s])\d{3})(?:\2\d{3})*)(?:([.,])(\d{1,2}))?$/;
const PLAIN = /^(?=[.,]?\d)(\d*)(?:[.,](\d{1,2}))?$/;
function minorUnits(number: string): number | null {
  const text = number
    .replace(/[\u00a0\u202f]/g, " ")
    .trim()
    .replace(/[.,]$/, "");
  const grouped = GROUPED.exec(text);
  const plain = grouped ? null : PLAIN.exec(text);
  if (grouped && grouped[3] === grouped[2]) return null;
  const whole = grouped ? grouped[1]!.replace(/[.,\s]/g, "") : plain?.[1];
  const fraction = grouped ? grouped[4] : plain?.[2];
  if (whole === undefined) return null;
  const amount = Number(whole) * 100 + Number((fraction ?? "").padEnd(2, "0"));
  return Number.isSafeInteger(amount) && amount <= MAX_AMOUNT ? amount : null;
}
function parseLimitInput(text: string): number | null {
  const trimmed = text.trim();
  const leadingDecimal = /^[.,]\d{1,2}$/.test(trimmed);
  if (!leadingDecimal && !/^\d(?:[\d.,\s\u00a0\u202f]*\d)?[.,]?$/.test(trimmed)) return null;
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
  op: OpRef;
}) {
  const editing = signal<SpendingLimit | null>(null);
  const amountText = signal("");
  const saving = () => isPending(props.op);
  const failure = () => failedOp(props.op);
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
    const record = failure();
    if (record) dismiss(record.id);
  }
  function run(next: SpendingLimit | null) {
    props.onSave(next).then(
      () => editing.set(null),
      () => undefined,
    );
  }
  function submit() {
    const current = editing();
    const value = amount();
    if (current && value !== null) run({ ...current, amount: value });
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
                  <TextButton label="Remove" variant="danger" disabled={saving()} onPress={() => run(null)} />
                </If>
              </View>
            )}
          </If>
          <If when={failure()}>
            <Text role="alert" class="-mt-1 text-[13px] text-destructive">
              Could not save spending limit
            </Text>
          </If>
        </SettingsRow>
        <If when={props.payments.length > 0}>
          <RecentPayments payments={props.payments} />
        </If>
      </SettingsGroup>
    </If>
  );
}
