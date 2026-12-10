// The current space's messages that match the search palette's query, as the server finds them.
import { computed, resource } from "nsh";
import { type SearchHit, SearchDecoder } from "pairidaeza/native";
import { send } from "../../lib/auth";
import { paletteQuery } from "../search";
import { currentSpaceId } from "../spaces";

/** How long the query holds still before the server is asked. */
const SEARCH_DELAY_MS = 200;
/** The longest query the server takes, in characters. */
const SEARCH_QUERY_MAX = 200;

/** What the server is asked: the trimmed query cut at its limit; empty asks nothing. */
const asked = computed(() => [...paletteQuery().trim()].slice(0, SEARCH_QUERY_MAX).join(""));

// Each change of the query or space is a new load: only the latest counts, so a query typed A → B → A never shows old hits.
const found = resource(
  () => {
    const q = asked();
    const spaceId = currentSpaceId();
    return q && spaceId ? { spaceId, q } : undefined;
  },
  async (search, { signal: abort }) => {
    await new Promise<void>((resolve) => setTimeout(resolve, SEARCH_DELAY_MS));
    const path = `/api/v1/spaces/${encodeURIComponent(search.spaceId)}/search?q=${encodeURIComponent(search.q)}`;
    const response = await send(path, "GET", undefined, abort);
    if (!response.ok) throw new Error(`Searching failed (HTTP ${response.status})`);
    return SearchDecoder.results(await response.text()).hits;
  },
);

/** The matching messages, best first; none while the search runs or after it failed. */
export const foundMessages = (): readonly SearchHit[] => (found.state() === "ready" ? (found() ?? []) : []);

/** Whether the server search is running or failed. */
export const messageSearchStatus = (): "idle" | "loading" | "failed" =>
  found.loading() ? "loading" : found.state() === "errored" ? "failed" : "idle";

/** Asks the server again. */
export const retryMessageSearch = (): void => {
  found.refetch();
};
