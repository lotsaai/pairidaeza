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

/** Reads usage for the selection, without a bot or model its answer no longer offers; `selection` is the one applied. */
export const useUsage = (selection: () => UsageSelection) =>
  resource(selection, async (chosen, { signal }): Promise<{ breakdown: UsageBreakdown; selection: UsageSelection }> => {
    const read = async (current: UsageSelection) => UsageDecoder.breakdown(await answer(usagePath(current), "GET", undefined, signal));
    const breakdown = await read(chosen);
    const botOffered = !chosen.botId || breakdown.bots.some((bot) => bot.id === chosen.botId);
    const { model } = chosen;
    const modelOffered =
      !model || breakdown.modelOptions.some((option) => option.provider === model.provider && option.model === model.model);
    if (botOffered && modelOffered) return { breakdown, selection: chosen };
    const applied = { ...chosen, botId: botOffered ? chosen.botId : null, model: modelOffered ? model : null };
    return { breakdown: await read(applied), selection: applied };
  });
