// An extension point: the feature that owns it creates one, other features add items to it when their module loads.
import { type Accessor, computed, signal } from "nsh";

export interface Registry<T> {
  /** Sets `owner`'s items: registering again under the same owner replaces them, so a hot update never doubles them. */
  add(owner: string, items: readonly T[]): void;
  /** Every owner's items, in the order the owners first registered. */
  readonly items: Accessor<readonly T[]>;
}

export function registry<T>(): Registry<T> {
  const byOwner = signal<ReadonlyMap<string, readonly T[]>>(new Map());
  return {
    add: (owner, items) => byOwner.update((all) => new Map(all).set(owner, items)),
    items: computed(() => [...byOwner().values()].flat()),
  };
}
