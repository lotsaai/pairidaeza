import { Storage } from "nsh";

export async function readKept<T>(key: string, decode: (text: string) => T): Promise<T | null> {
  let saved: string | null;
  try {
    saved = await Storage.getItem(key);
  } catch (error) {
    console.error(`Cannot read saved ${key}`, error);
    return null;
  }
  if (saved === null) return null;
  try {
    return decode(saved);
  } catch (error) {
    console.error(`Ignoring saved ${key}`, error);
    return null;
  }
}

export function keep<T>(key: string, value: T): void {
  Storage.setItem(key, JSON.stringify(value)).catch((error: Error) => console.error(`Cannot save ${key}`, error));
}

export const userKey = (key: string, userId: string) => `${key}:${userId}`;
