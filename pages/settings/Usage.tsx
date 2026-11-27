import { signal, Text, View } from "nsh";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "nsh/base";
import { defineNamespace } from "../../api";
import { Field } from "../../components/ui/Field";
import { ProgressBar } from "../../components/ui/ProgressBar";
import { Segmented } from "../../components/ui/Segmented";
import { SelectField } from "../../components/ui/SelectField";
import { Tooltip } from "../../components/ui/Tooltip";

type Totals = {
  inputTokens: number | null;
  outputTokens: number | null;
  totalTokens: number | null;
  costUsd: number | null;
  modelCalls: number;
};
type Model = Totals & { provider: string; model: string; cachedTokens: number | null };
type Point = Totals & { date: string };
type Routine = Totals & { id: string | null; name: string | null; botName: string | null; runs: number };
type Bot = { id: string; name: string | null; deleted: boolean };
type Breakdown = {
  bots: Bot[];
  modelOptions: { provider: string; model: string }[];
  totals: Totals & { runs: number; tokensPartial?: boolean };
  models: Model[];
  routines: Routine[];
  overTimeUnit: "day" | "month";
  overTime: Point[];
};
type Range = "today" | "7d" | "30d" | "all";
type UsageState = {
  plans: {
    credentialId: string;
    name: string;
    label: string;
    windows: { period: "session" | "week" | "month"; usedPercent: number; resetsInHours: number }[];
  }[];
  creditsUsd: number | null;
  media: { leftCents: number; limitCents: number } | null;
  catalog: { provider: string; id: string; label: string; providerName?: string }[];
  breakdown: Breakdown;
  monthlyOverTime: Point[];
  filtered: Pick<Breakdown, "totals" | "models" | "routines" | "overTime">;
};

// Read only: usage has no operations.
const empty: Breakdown = {
  bots: [],
  modelOptions: [],
  totals: { runs: 0, inputTokens: null, outputTokens: null, totalTokens: null, costUsd: null, modelCalls: 0 },
  models: [],
  routines: [],
  overTimeUnit: "day",
  overTime: [],
};
const usageNs = defineNamespace<UsageState>("usage", {
  plans: [],
  creditsUsd: null,
  media: null,
  catalog: [],
  breakdown: empty,
  monthlyOverTime: [],
  filtered: { totals: empty.totals, models: [], routines: [], overTime: [] },
});
const plans = usageNs.field("plans");
const creditsUsd = usageNs.field("creditsUsd");
const media = usageNs.field("media");
const catalog = usageNs.field("catalog");
const base = usageNs.field("breakdown");
const monthlyOverTime = usageNs.field("monthlyOverTime");
const filtered = usageNs.field("filtered");

const number = (value: number | null | undefined) => (value == null ? "—" : value.toLocaleString("en-US"));
const usd = (value: number) => `$${value.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
const cost = (value: number | null | undefined) => (value == null ? "—" : value > 0 && value < 0.01 ? `<${usd(0.01)}` : usd(value));

const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const dayLabel = (date: string, monthly: boolean) => {
  const at = new Date(`${date}T00:00:00Z`);
  return monthly ? `${months[at.getUTCMonth()]} ${at.getUTCFullYear()}` : `${months[at.getUTCMonth()]} ${at.getUTCDate()}`;
};

/** A short wait until `at`, such as "2h 30m" or "3d 4h" (rakazo's formatTimeUntil, in English). */
function timeUntil(hours: number): string {
  const minutes = Math.max(1, Math.ceil(hours * 60));
  if (minutes < 60) return `${minutes}m`;
  const whole = Math.floor(minutes / 60);
  return whole < 24 ? `${whole}h ${minutes % 60}m` : `${Math.floor(whole / 24)}d ${whole % 24}h`;
}

// rakazo's usage-model-labels.ts
const modelKey = ({ provider, model }: { provider: string; model: string }) => JSON.stringify([provider, model]);
const canonicalProvider = (provider: string) => (provider === "azure-openai-responses" ? "azure" : provider);
function modelLabels(models: { provider: string; model: string }[], entries: UsageState["catalog"], fallbackLabel: string) {
  const catalogModels = new Map<string, UsageState["catalog"][number]>();
  const providerNames = new Map<string, string>();
  for (const entry of entries) {
    const provider = canonicalProvider(entry.provider);
    const key = modelKey({ provider, model: entry.id });
    if (!catalogModels.has(key)) catalogModels.set(key, entry);
    if (entry.providerName && !providerNames.has(provider)) providerNames.set(provider, entry.providerName);
  }
  const labelsFor = ({ provider, model }: { provider: string; model: string }) => {
    const canonical = canonicalProvider(provider);
    const entry = catalogModels.get(modelKey({ provider: canonical, model }));
    return { modelLabel: entry?.label ?? fallbackLabel, providerLabel: entry?.providerName ?? providerNames.get(canonical) };
  };
  const names = models.map((model) => ({ key: modelKey(model), ...labelsFor(model) }));
  const labelCounts = new Map<string, number>();
  for (const model of names) labelCounts.set(model.modelLabel, (labelCounts.get(model.modelLabel) ?? 0) + 1);
  const candidates = names.map((model) => {
    const sharedName = (labelCounts.get(model.modelLabel) ?? 0) > 1;
    return {
      key: model.key,
      label: sharedName && model.providerLabel ? `${model.modelLabel} (${model.providerLabel})` : model.modelLabel,
      providerLabel: sharedName ? undefined : model.providerLabel,
    };
  });
  const needsReferences = new Set(candidates.map((model) => model.label)).size < candidates.length;
  const references = new Map(
    candidates
      .map((model) => model.key)
      .sort()
      .map((key, index) => [key, index + 1] as const),
  );
  const options = candidates.map((model) => ({
    ...model,
    label: needsReferences ? `${references.get(model.key)}. ${model.label}` : model.label,
  }));
  return { options, byKey: new Map(options.map((model) => [model.key, model])), labelsFor };
}

const rangeOptions: { value: Range; label: string }[] = [
  { value: "today", label: "Today" },
  { value: "7d", label: "7 days" },
  { value: "30d", label: "30 days" },
  { value: "all", label: "All time" },
];
const periodLabel = { session: "Session", week: "Weekly", month: "Monthly" } as const;
const planRow = "px-4 py-3";

function WindowUsage(props: { period: "session" | "week" | "month"; usedPercent: number; resetsInHours: number }) {
  const used = () => Math.round(props.usedPercent);
  const reset = () => timeUntil(props.resetsInHours);
  return (
    <View class="min-w-0 flex-1">
      <View class="flex-row items-baseline justify-between gap-2">
        <Text class="shrink truncate text-[13px] text-muted-foreground">{periodLabel[props.period]}</Text>
        <Text class="text-[13px] tabular-nums text-foreground">{used()}%</Text>
      </View>
      <View class="mt-1.5">
        <ProgressBar value={used()} label={periodLabel[props.period]} />
      </View>
      <If when={reset()}>{(text) => <Text class="mt-1.5 truncate text-xs text-muted-foreground">{`Resets in ${text()}`}</Text>}</If>
    </View>
  );
}

/** Each subscription's allowances and the credit balance; nothing for a member with no subscription or credits (rakazo's PlanUsage). */
function PlanUsage() {
  return (
    <If when={plans().length > 0 || creditsUsd() !== null || media() !== null}>
      <View class="mb-3 rounded-xl border border-border">
        <Each of={plans()} key={(plan) => plan.credentialId}>
          {(plan, index) => (
            <View class={`${planRow} ${index() === 0 ? "" : "border-t border-border"}`}>
              <View class="mb-2.5 flex-row items-baseline justify-between gap-3">
                <Text class="font-medium text-foreground">{plan().name}</Text>
                <If when={plan().label !== plan().name}>
                  <Text class="min-w-0 shrink truncate text-[13px] text-muted-foreground">{plan().label}</Text>
                </If>
              </View>
              <View class="flex-row flex-wrap gap-x-5 gap-y-3">
                <Each of={plan().windows} key={(window) => window.period}>
                  {(window) => (
                    <View class="min-w-[45%] flex-1">
                      <WindowUsage period={window().period} usedPercent={window().usedPercent} resetsInHours={window().resetsInHours} />
                    </View>
                  )}
                </Each>
              </View>
            </View>
          )}
        </Each>
        <If when={creditsUsd() !== null}>
          {() => (
            <View class={`flex-row items-baseline justify-between gap-3 ${planRow} ${plans().length > 0 ? "border-t border-border" : ""}`}>
              <Text class="font-medium text-foreground">Credits</Text>
              <Text class="text-sm tabular-nums text-foreground">{`${usd(creditsUsd() ?? 0)} left`}</Text>
            </View>
          )}
        </If>
        <If when={media()}>
          {(balance) => (
            <View
              class={`flex-row items-baseline justify-between gap-3 ${planRow} ${plans().length > 0 || creditsUsd() !== null ? "border-t border-border" : ""}`}
            >
              <Text class="font-medium text-foreground">Images and video</Text>
              <Text class="text-sm tabular-nums text-foreground">{`${usd(balance().leftCents / 100)} of ${usd(balance().limitCents / 100)} left`}</Text>
            </View>
          )}
        </If>
      </View>
    </If>
  );
}

const headCell = "px-2 py-2.5";
const numCell = "flex-1 items-end px-2 py-2";
const numText = "text-right text-sm tabular-nums text-foreground";
const headText = "text-sm font-medium text-muted-foreground";

/** Settings > Usage: the filters, the totals, usage over time and the tables (rakazo's UsageSettingsPanel). */
function UsagePanel() {
  const range = signal<Range>("30d");
  const selectedBot = signal("all");
  const selectedModel = signal("all");
  // The server answers per selection; this mock answers as rakazo's e2e route does (apps/web/e2e/account/usage-limits.spec.ts:215-240).
  const data = () => {
    const narrowed = selectedBot() === "bot-1" && range() === "7d";
    return { ...base(), overTime: range() === "30d" ? monthlyOverTime() : base().overTime, ...(narrowed ? filtered() : {}) };
  };
  const labels = () => modelLabels(data().modelOptions, catalog(), "Unlisted model");
  // A new date range can drop the selected bot or model from the lists: go back to all.
  const botId = () => (selectedBot() !== "all" && data().bots.some((bot) => bot.id === selectedBot()) ? selectedBot() : "all");
  const modelId = () =>
    selectedModel() !== "all" && labels().options.some((option) => option.key === selectedModel()) ? selectedModel() : "all";
  const monthly = () => data().overTimeUnit === "month";
  const maxTokens = () => Math.max(1, ...data().overTime.map((point) => point.totalTokens ?? 0));
  const every = () => data().overTime.length <= 8;
  const axisPoints = () =>
    every() ? data().overTime : [data().overTime[0], data().overTime[data().overTime.length - 1]].filter((point) => point != null);
  const stats = () => [
    { label: "Runs", value: number(data().totals.runs) },
    { label: "Tokens", value: `${number(data().totals.totalTokens)}${data().totals.tokensPartial ? "+" : ""}` },
    { label: "Cost", value: cost(data().totals.costUsd) },
  ];
  const routines = () => (data().routines.some((row) => row.id) ? data().routines : []);
  return (
    <View class="gap-4">
      <View class="flex-row flex-wrap items-end gap-3">
        <View class="min-w-[180px] flex-1">
          <Field label="Bot">
            <SelectField
              label="Bot"
              class="w-fit"
              value={botId()}
              onChange={(id) => selectedBot.set(id)}
              items={[
                { value: "all", title: "All bots" },
                ...data().bots.map((bot) => ({
                  value: bot.id,
                  title: bot.name == null ? "Deleted bot" : bot.deleted ? `${bot.name} (deleted)` : bot.name,
                })),
              ]}
            />
          </Field>
        </View>
        <View class="min-w-[180px] flex-1">
          <Field label="Model">
            <SelectField
              label="Model"
              class="w-fit"
              value={modelId()}
              onChange={(key) => selectedModel.set(key)}
              items={[
                { value: "all", title: "All models" },
                ...labels().options.map((option) => ({ value: option.key, title: option.label })),
              ]}
            />
          </Field>
        </View>
        <View class="min-w-[220px]">
          <Field label="Date range">
            <Segmented class="w-full" value={range()} options={rangeOptions} onChange={(next) => range.set(next)} />
          </Field>
        </View>
      </View>

      <View class="flex-row gap-3">
        <Each of={stats()} key={(stat) => stat.label}>
          {(stat) => (
            <View class="flex-1 rounded-xl border border-border px-4 py-3">
              <Text class="text-[13px] text-muted-foreground">{stat().label}</Text>
              <Text class="mt-1 text-lg font-medium tabular-nums text-foreground">{stat().value}</Text>
            </View>
          )}
        </Each>
      </View>

      <If when={data().overTime.length > 0}>
        <View class="rounded-xl border border-border px-4 py-3">
          <Text role="header" class="mb-3 text-xs font-medium text-muted-foreground">
            Usage over time
          </Text>
          <View class="h-24 flex-row items-end gap-1">
            <Each of={data().overTime} key={(point) => point.date}>
              {(point) => {
                const label = () => `${dayLabel(point().date, monthly())}: ${number(point().totalTokens)} tokens, ${cost(point().costUsd)}`;
                const unknown = () => point().totalTokens == null;
                const height = () => {
                  const value = point().totalTokens ?? 0;
                  return unknown() ? 100 : value === 0 ? 0 : Math.max(4, Math.round((value / maxTokens()) * 100));
                };
                return (
                  <View
                    role="button"
                    focusable
                    accessibilityLabel={label()}
                    tooltip={<Tooltip label={label()} />}
                    class="h-full min-w-0 flex-1 justify-end rounded-sm focus-visible:ring-2 focus-visible:ring-ring"
                  >
                    <View
                      class={`w-full rounded-sm ${unknown() ? "bg-muted" : "bg-foreground/70"}`}
                      style={{ height: (96 * height()) / 100 }}
                    />
                  </View>
                );
              }}
            </Each>
          </View>
          <View importantForAccessibility="no-hide-descendants" class={`mt-1 flex-row ${every() ? "gap-1" : "justify-between"}`}>
            <Each of={axisPoints()} key={(point) => point.date}>
              {(point, index) => (
                <Text
                  class={
                    every()
                      ? "min-w-0 flex-1 truncate text-center text-[11px] text-muted-foreground"
                      : `text-[11px] text-muted-foreground ${index() === 0 ? "text-start" : "text-end"}`
                  }
                >
                  {dayLabel(point().date, monthly())}
                </Text>
              )}
            </Each>
          </View>
        </View>
      </If>

      <If when={data().models.length > 0} else={<Text class="text-[13px] text-muted-foreground">No usage for this selection.</Text>}>
        <View class="rounded-xl border border-border px-2">
          <Table accessibilityLabel="Usage by model">
            <TableHeader>
              <TableRow class="flex-row border-b border-border">
                <TableHead class={`flex-[2] ${headCell}`}>
                  <Text class={headText}>Model</Text>
                </TableHead>
                <Each of={["Calls", "Input", "Cached", "Output", "Cost"]} key={(name) => name}>
                  {(name) => (
                    <TableHead class={numCell}>
                      <Text class={`text-right ${headText}`}>{name()}</Text>
                    </TableHead>
                  )}
                </Each>
              </TableRow>
            </TableHeader>
            <TableBody>
              <Each of={data().models} key={(row) => `${row.provider}:${row.model}`}>
                {(row, index) => {
                  const display = () => labels().byKey.get(modelKey(row()));
                  const names = () => labels().labelsFor(row());
                  const providerLabel = () => (display() ? display()?.providerLabel : names().providerLabel);
                  return (
                    <TableRow class={`flex-row ${index() === data().models.length - 1 ? "" : "border-b border-border"}`}>
                      <TableCell class={`flex-[2] ${headCell}`}>
                        <Text class="text-sm text-foreground">{display()?.label ?? names().modelLabel}</Text>
                        <If when={providerLabel()}>{(label) => <Text class="text-xs text-muted-foreground">{label()}</Text>}</If>
                      </TableCell>
                      <TableCell class={numCell}>
                        <Text class={numText}>{number(row().modelCalls)}</Text>
                      </TableCell>
                      <TableCell class={numCell}>
                        <Text class={numText}>{number(row().inputTokens)}</Text>
                      </TableCell>
                      <TableCell class={numCell}>
                        <Text class={numText}>{number(row().cachedTokens)}</Text>
                      </TableCell>
                      <TableCell class={numCell}>
                        <Text class={numText}>{number(row().outputTokens)}</Text>
                      </TableCell>
                      <TableCell class={numCell}>
                        <Text class={numText}>{cost(row().costUsd)}</Text>
                      </TableCell>
                    </TableRow>
                  );
                }}
              </Each>
            </TableBody>
          </Table>
        </View>
      </If>

      <If when={routines().length > 0}>
        <View class="rounded-xl border border-border px-2">
          <Table accessibilityLabel="Usage by routine">
            <TableHeader>
              <TableRow class="flex-row border-b border-border">
                <TableHead class={`flex-[2] ${headCell}`}>
                  <Text class={headText}>Routine</Text>
                </TableHead>
                <Each of={["Runs", "Tokens", "Cost"]} key={(name) => name}>
                  {(name) => (
                    <TableHead class={numCell}>
                      <Text class={`text-right ${headText}`}>{name()}</Text>
                    </TableHead>
                  )}
                </Each>
              </TableRow>
            </TableHeader>
            <TableBody>
              <Each of={routines()} key={(row) => row.id ?? "none"}>
                {(row, index) => (
                  <TableRow class={`flex-row ${index() === routines().length - 1 ? "" : "border-b border-border"}`}>
                    <TableCell class={`flex-[2] ${headCell}`}>
                      <Text class="text-sm text-foreground">{row().id ? row().name : "Chats and other work"}</Text>
                      <If when={row().botName}>{(name) => <Text class="text-xs text-muted-foreground">{name()}</Text>}</If>
                    </TableCell>
                    <TableCell class={numCell}>
                      <Text class={numText}>{number(row().runs)}</Text>
                    </TableCell>
                    <TableCell class={numCell}>
                      <Text class={numText}>{number(row().totalTokens)}</Text>
                    </TableCell>
                    <TableCell class={numCell}>
                      <Text class={numText}>{cost(row().costUsd)}</Text>
                    </TableCell>
                  </TableRow>
                )}
              </Each>
            </TableBody>
          </Table>
        </View>
      </If>
    </View>
  );
}

/** Usage settings: the plan allowances, then the usage breakdown. */
export function UsageSettings() {
  return (
    <View>
      <PlanUsage />
      <UsagePanel />
    </View>
  );
}
