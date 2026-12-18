import { computed, resource } from "nsh";
import { type SearchHit, SearchDecoder } from "pairidaeza/native";
import { send, sessionUser } from "../../lib/auth";
import { paletteQuery } from "../search";
import { currentSpaceId } from "../spaces";

const SEARCH_DELAY_MS = 200;
const SEARCH_QUERY_MAX = 200;

// Signed out there is nothing to search: loading this module reads no other.
const asked = computed(() => (sessionUser() ? [...paletteQuery().trim()].slice(0, SEARCH_QUERY_MAX).join("") : ""));

const found = resource(
  () => {
    const q = asked();
    const spaceId = q && currentSpaceId();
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

export const foundMessages = (): readonly SearchHit[] => (found.state() === "ready" ? (found() ?? []) : []);

export const messageSearchStatus = (): "idle" | "loading" | "failed" =>
  found.loading() ? "loading" : found.state() === "errored" ? "failed" : "idle";

export const retryMessageSearch = (): void => {
  found.refetch();
};
