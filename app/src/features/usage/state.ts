import { resource } from "nsh";
import { type UsageBreakdown, UsageDecoder, type UsageRange } from "pairidaeza/native";
import { answer } from "../../lib/requests";

/** What the page narrows usage to (rakazo `UsageBreakdownInput`): a space, a bot and a model only when one is picked. */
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

/** The server's breakdown of `selection`, read again whenever it changes, for as long as the calling component lives. The last answer
 * stays while the next loads (react-query `keepPreviousData`); `loading()` says it is the previous selection's. */
export const useUsage = (selection: () => UsageSelection) =>
  resource(selection, async (current, { signal }): Promise<UsageBreakdown> =>
    UsageDecoder.breakdown(await answer(usagePath(current), "GET", undefined, signal)),
  );
