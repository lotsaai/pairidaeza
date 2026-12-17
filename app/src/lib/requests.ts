import { RequestError, refusedWith, send } from "./auth";

export async function answer(path: string, method = "GET", body?: object | Blob, abort?: AbortSignal): Promise<string> {
  let response: Response;
  try {
    response = await send(path, method, body, abort);
  } catch {
    throw new RequestError("network");
  }
  if (!response.ok) throw await refusedWith(response);
  return response.text();
}

export function errorText<T>(error: T, fallback: string): string {
  if (error instanceof RequestError && error.code === "network") return "Could not reach the server";
  if (error instanceof RequestError && error.reason) return error.reason;
  return fallback;
}
