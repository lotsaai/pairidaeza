import { effect, signal, Text, View, type ViewRef } from "nsh";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "nsh/base";
import type { UsageBot, UsageRange } from "pairidaeza/native";
import { Field } from "../../../components/Field";
import { Notice } from "../../../components/Notice";
import { SectionHeading } from "../../../components/SectionHeading";
import { Segmented } from "../../../components/Segmented";
import { SelectField } from "../../../components/SelectField";
import { Spinner } from "../../../components/Spinner";
import { Tooltip } from "../../../components/Tooltip";
import { catalog, catalogStatus, media } from "../../models";
import { allSpaces } from "../../spaces";
import { useUsage } from "../state";

// rakazo's usageFormatters (usage-model-labels.ts:45-60), in English.
const number = (value: number | null | undefined) => (value == null ? "—" : value.toLocaleString("en-US"));
const usd = (value: number) => `$${value.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
const cost = (value: number | null | undefined) => (value == null ? "—" : value > 0 && value < 0.01 ? `<${usd(0.01)}` : usd(value));
const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const dayLabel = (date: string, monthly: boolean) => {
  const at = new Date(`${date}T00:00:00Z`);
  return monthly ? `${months[at.getUTCMonth()]} ${at.getUTCFullYear()}` : `${months[at.getUTCMonth()]} ${at.getUTCDate()}`;
};

// rakazo's usage-model-labels.ts:12-43,71-122
type CatalogName = { provider: string; id: string; label: string; providerName?: string };
const modelKey = ({ provider, model }: { provider: string; model: string }) => JSON.stringify([provider, model]);
const canonicalProvider = (provider: string) => (provider === "azure-openai-responses" ? "azure" : provider);
/** The chat catalog and the image and video models, which have their own catalog. */
const usageCatalog = (): CatalogName[] => [
  ...catalog(),
  ...[...media().image.options, ...media().video.options].map((option) => ({
    provider: option.provider,
    id: option.modelId,
    label: option.label,
  })),
];
function modelLabels(models: { provider: string; model: string }[], entries: CatalogName[], fallbackLabel: string) {
  const catalogModels = new Map<string, CatalogName>();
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

const botLabel = (bot: Pick<UsageBot, "name" | "deleted">) =>
  !bot.name ? "Deleted bot" : bot.deleted ? `${bot.name} (deleted)` : bot.name;

/** The bars' heights in percent of the tallest; a day whose tokens are unknown fills the bar in a muted colour (usageHistoryBars). */
function bars<Point extends { totalTokens?: number | null }>(points: readonly Point[]) {
  const maximum = points.reduce((max, point) => Math.max(max, point.totalTokens ?? 0), 1);
  return points.map((point) => {
    const tokens = point.totalTokens;
    return {
      ...point,
      unknownTokens: tokens == null,
      barHeight: tokens == null ? 100 : tokens === 0 ? 0 : Math.max(4, Math.round((tokens / maximum) * 100)),
    };
  });
}

const rangeOptions: { value: UsageRange; label: string }[] = [
  { value: "today", label: "Today" },
  { value: "7d", label: "7 days" },
  { value: "30d", label: "30 days" },
  { value: "all", label: "All time" },
];

const headCell = "px-2 py-2.5";
const numCell = "flex-1 items-end px-2 py-2";
const numText = "text-right text-sm tabular-nums text-foreground";
const headText = "text-sm font-medium text-muted-foreground";

/** Settings > Usage: the filters, the totals, usage over time and the tables (rakazo's UsageSettingsPanel.tsx:39-377). */
export function UsageSettings() {
  const range = signal<UsageRange>("30d");
  // Usage is the account's; a Space is picked only to break it down.
  const selectedSpace = signal<string | null>(null);
  // A Space left while this is open goes back to all of them.
  const spaceId = () => {
    const chosen = selectedSpace();
    return allSpaces().length > 1 && allSpaces().some((space) => space.id === chosen) ? chosen : null;
  };
  const selectedBot = signal<UsageBot | null>(null);
  const selectedModel = signal<{ key: string; label: string } | null>(null);
  const botId = () => selectedBot()?.id ?? "all";
  const modelId = () => selectedModel()?.key ?? "all";

  const usage = useUsage(() => {
    const key = modelId();
    const model = key === "all" ? null : (JSON.parse(key) as [string, string]);
    return {
      range: range(),
      spaceId: spaceId(),
      botId: botId() === "all" ? null : botId(),
      model: model ? { provider: model[0], model: model[1] } : null,
    };
  });
  const isError = () => usage.error() !== undefined;
  // A failed read shows no answer; one loading again shows the previous selection's until it answers.
  const data = () => (isError() ? undefined : usage());
  const isPlaceholderData = () => usage.loading() && data() !== undefined;

  const fallbackLabel = () =>
    catalogStatus() === "loaded" ? "Unlisted model" : catalogStatus() === "failed" ? "Model name unavailable" : "Loading model name…";

  // The lists keep the previous result while the next one loads; the numbers never do, nor after a failed read.
  const fresh = () => (isPlaceholderData() || isError() ? undefined : data());
  const bots = () => {
    const chosen = selectedBot();
    return data()?.bots ?? (chosen ? [chosen] : []);
  };
  const models = () => fresh()?.models ?? [];
  const routines = () => {
    const rows = fresh()?.routines ?? [];
    return rows.some((row) => row.id) ? rows : [];
  };
  const overTime = () => fresh()?.overTime ?? [];
  const totals = () => fresh()?.totals;
  const monthly = () => (data()?.overTimeUnit ?? "day") === "month";
  const labels = () => modelLabels(data()?.modelOptions ?? [], usageCatalog(), fallbackLabel());
  const modelOptions = () => {
    const chosen = selectedModel();
    return data() ? labels().options : chosen ? [chosen] : [];
  };

  // A new date range can drop the selected bot or model from the lists: go back to all.
  effect(() => {
    const answer = data();
    if (!answer || isPlaceholderData()) return;
    if (botId() !== "all" && !answer.bots.some((bot) => bot.id === botId())) selectedBot.set(null);
    if (modelId() !== "all" && !modelOptions().some((model) => model.key === modelId())) selectedModel.set(null);
  });

  const every = () => overTime().length <= 8;
  const axisPoints = () => {
    const points = overTime();
    return every() ? points : [points[0], points[points.length - 1]].filter((point) => point != null);
  };
  const stats = () => [
    { label: "Runs", value: number(totals()?.runs) },
    { label: "Tokens", value: `${number(totals()?.totalTokens)}${totals()?.tokensPartial ? "+" : ""}` },
    { label: "Cost", value: cost(totals()?.costUsd) },
  ];

  // The panel takes the focus as the section opens (SettingsOverlay.tsx:199-201, 295-297).
  let panel: ViewRef | undefined;
  effect(() => panel?.focus());

  return (
    <View ref={(node: ViewRef) => (panel = node)} focusable testID="usage-settings" class="gap-4">
      <View class="flex-row flex-wrap items-end gap-3">
        <If when={allSpaces().length > 1}>
          <View class="min-w-[180px] flex-1">
            <Field label="Space">
              <SelectField
                label="Space"
                class="w-fit"
                value={spaceId() ?? "all"}
                onChange={(id) => {
                  selectedSpace.set(id === "all" ? null : id);
                  selectedBot.set(null);
                }}
                items={[{ value: "all", title: "All Spaces" }, ...allSpaces().map((space) => ({ value: space.id, title: space.name }))]}
              />
            </Field>
          </View>
        </If>
        <View class="min-w-[180px] flex-1">
          <Field label="Bot">
            <SelectField
              label="Bot"
              class="w-fit"
              value={botId()}
              onChange={(id) => selectedBot.set(bots().find((bot) => bot.id === id) ?? null)}
              items={[{ value: "all", title: "All bots" }, ...bots().map((bot) => ({ value: bot.id, title: botLabel(bot) }))]}
            />
          </Field>
        </View>
        <View class="min-w-[180px] flex-1">
          <Field label="Model">
            <SelectField
              label="Model"
              class="w-fit"
              value={modelId()}
              onChange={(key) => selectedModel.set(modelOptions().find((model) => model.key === key) ?? null)}
              items={[{ value: "all", title: "All models" }, ...modelOptions().map((model) => ({ value: model.key, title: model.label }))]}
            />
          </Field>
        </View>
        <View class="min-w-[220px]">
          <Field label="Date range">
            <Segmented
              class="w-full"
              accessibilityLabel="Date range"
              value={range()}
              options={rangeOptions}
              onChange={(next) => range.set(next)}
            />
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

      <If when={overTime().length > 0}>
        <View class="rounded-xl border border-border px-4 py-3">
          <SectionHeading variant="label" class="mb-3">
            Usage over time
          </SectionHeading>
          <View testID="usage-bars" class="h-24 flex-row items-end gap-1">
            <Each of={bars(overTime())} key={(point) => point.date}>
              {(point) => {
                const label = () => `${dayLabel(point().date, monthly())}: ${number(point().totalTokens)} tokens, ${cost(point().costUsd)}`;
                return (
                  <View
                    role="button"
                    focusable
                    accessibilityLabel={label()}
                    tooltip={<Tooltip label={label()} />}
                    class="h-full min-w-0 flex-1 justify-end rounded-sm focus-visible:ring-2 focus-visible:ring-ring"
                  >
                    <View
                      class={`w-full rounded-sm ${point().unknownTokens ? "bg-muted" : "bg-foreground/70"}`}
                      style={{ height: (96 * point().barHeight) / 100 }}
                    />
                  </View>
                );
              }}
            </Each>
          </View>
          <View
            testID="usage-axis"
            importantForAccessibility="no-hide-descendants"
            class={`mt-1 flex-row ${every() ? "gap-1" : "justify-between"}`}
          >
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

      <If
        when={models().length > 0}
        else={
          isError() ? (
            <Notice>Could not load usage.</Notice>
          ) : !fresh() ? (
            <View class="items-center py-4" accessibilityLabel="Loading usage…">
              <Spinner size={20} />
            </View>
          ) : (
            <Text class="text-[13px] text-muted-foreground">No usage for this selection.</Text>
          )
        }
      >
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
              <Each of={models()} key={(row) => `${row.provider}:${row.model}`}>
                {(row, index) => {
                  const display = () => labels().byKey.get(modelKey(row()));
                  const names = () => labels().labelsFor(row());
                  const providerLabel = () => (display() ? display()?.providerLabel : names().providerLabel);
                  return (
                    <TableRow class={`flex-row ${index() === models().length - 1 ? "" : "border-b border-border"}`}>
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
                      <Text class="text-sm text-foreground">{row().id ? (row().name ?? "") : "Chats and other work"}</Text>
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
