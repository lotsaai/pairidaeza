// Signals kept in the app's storage across launches.
import { computed, effect, type Signal, signal, Storage, untracked } from "nsh";
import { sessionUser } from "./auth";

/** Reads a saved value: one `decode` refuses is logged and dropped (null). */
function parseSaved<T>(key: string, saved: string, decode: (text: string) => T): T | null {
  try {
    return decode(saved);
  } catch (error) {
    console.error(`Ignoring saved ${key}`, error);
    return null;
  }
}

/** A signal kept in the app's storage across launches (JSON); writes start once the saved value has loaded.
 * Saved data `decode` refuses is logged and the initial value stays; storage that cannot be read is logged and nothing is written. */
export function persisted<T>(key: string, initial: T, decode: (text: string) => T): Signal<T> {
  const value = signal<T>(initial);
  const loaded = signal(false);
  Storage.getItem(key)
    .then((saved) => {
      const kept = saved === null ? null : parseSaved(key, saved, decode);
      if (kept !== null) value.set(kept);
      loaded.set(true);
    })
    .catch((error: Error) => console.error(`Cannot read saved ${key}`, error));
  effect(() => {
    const v = value();
    if (loaded()) void Storage.setItem(key, JSON.stringify(v));
  });
  return value;
}

/** The signed-in user's id; null while signed out. */
const userId = computed(() => sessionUser()?.id ?? null);

/** A signal kept per signed-in user across launches (JSON under `<key>:<user id>`); it reloads when the user changes and keeps nothing while signed out.
 * Saved data `decode` refuses, or storage that cannot be read, is logged and the initial value stays. */
export function persistedPerUser<T>(key: string, initial: T, decode: (text: string) => T): Signal<T> {
  const value = signal<T>(initial);
  const loadedKey = signal<string | null>(null);
  effect(() => {
    const user = userId();
    const userKey = user ? `${key}:${user}` : null;
    untracked(() => {
      loadedKey.set(null);
      value.set(initial);
    });
    if (!userKey) return;
    Storage.getItem(userKey)
      .then((saved) => {
        if (userId() !== user) return;
        const kept = saved === null ? null : parseSaved(userKey, saved, decode);
        if (kept !== null) value.set(kept);
        loadedKey.set(userKey);
      })
      .catch((error: Error) => console.error(`Cannot read saved ${userKey}`, error));
  });
  effect(() => {
    const v = value();
    const k = loadedKey();
    if (k) void Storage.setItem(k, JSON.stringify(v));
  });
  return value;
}
