import { resource } from "nsh";
import { type UsageBreakdown, UsageDecoder, type UsageRange } from "pairidaeza/native";
import { answer } from "../../lib/requests";

export type UsageSelection = {
  range: UsageRange;
  spaceId: string | null;
  botId: string | null;
  model: { provider: string; model: string } | null;
};

const usagePath = (selection: UsageSelection) => {
  const query = [`range=${encodeURIComponent(selection.range)}`];
  if (selection.spaceId) query.push(`spaceId=${encodeURIComponent(selection.spaceId)}`);
  if (selection.botId) query.push(`botId=${encodeURIComponent(selection.botId)}`);
  if (selection.model) {
    query.push(`provider=${encodeURIComponent(selection.model.provider)}`, `model=${encodeURIComponent(selection.model.model)}`);
  }
  return `/api/v1/me/usage?${query.join("&")}`;
};

export const useUsage = (selection: () => UsageSelection) =>
  resource(selection, async (current, { signal }): Promise<UsageBreakdown> =>
    UsageDecoder.breakdown(await answer(usagePath(current), "GET", undefined, signal)),
  );
