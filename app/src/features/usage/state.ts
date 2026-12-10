import { signal } from "nsh";
import type { Bootstrap, UsageBreakdown, UsageState } from "pairidaeza/native";

const empty: UsageBreakdown = {
  bots: [],
  modelOptions: [],
  totals: { runs: 0, inputTokens: null, outputTokens: null, totalTokens: null, costUsd: null, modelCalls: 0 },
  models: [],
  routines: [],
  overTimeUnit: "day",
  overTime: [],
};
const usage = signal<UsageState>({
  plans: [],
  creditsUsd: null,
  media: null,
  catalog: [],
  breakdown: empty,
  monthlyOverTime: [],
  filtered: { totals: empty.totals, models: [], routines: [], overTime: [] },
});

/** Takes usage from a workspace load. */
export function loadUsage(bootstrap: Bootstrap): void {
  usage.set(bootstrap.documents.usage.state);
}

export const plans = () => usage().plans;
export const creditsUsd = () => usage().creditsUsd;
export const media = () => usage().media;
export const catalog = () => usage().catalog;
export const base = () => usage().breakdown;
export const monthlyOverTime = () => usage().monthlyOverTime;
export const filtered = () => usage().filtered;
