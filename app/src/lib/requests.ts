import { RequestError, send } from "./auth";

/** Reads a route's answer text, rejecting a request the server refused or never answered with why. */
export async function answer(path: string, method = "GET", body?: object | Blob, abort?: AbortSignal): Promise<string> {
  let response: Response;
  try {
    response = await send(path, method, body, abort);
  } catch {
    throw new RequestError("network");
  }
  if (response.status === 401) throw new RequestError("unauthorized", 401);
  if (!response.ok) throw new RequestError("http", response.status);
  return response.text();
}

/** What a failed action shows (rakazo `errorText` with its fallback): the reason a person can act on, else `fallback`. */
export function errorText<T>(error: T, fallback: string): string {
  if (error instanceof RequestError && error.code === "network") return "Could not reach the server";
  return fallback;
}
