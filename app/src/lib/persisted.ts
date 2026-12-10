// Values kept in the app's storage across launches (JSON). A store holds the value in its own signal, reads it with `readKept` when
// it loads and writes it with `keep` when it changes; nothing here runs on its own.
import { Storage } from "nsh";

/** The saved value of `key`, or null when none is saved. Saved data `decode` refuses, or storage that cannot be read, is logged and
 * reads as null. */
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

/** Saves `value` under `key`; a write storage refuses is logged. */
export function keep<T>(key: string, value: T): void {
  Storage.setItem(key, JSON.stringify(value)).catch((error: Error) => console.error(`Cannot save ${key}`, error));
}

/** The key of a value kept per user. */
export const userKey = (key: string, userId: string) => `${key}:${userId}`;
