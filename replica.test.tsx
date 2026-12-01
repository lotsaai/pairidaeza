import { expect, test } from "nsh/test";
import { changeset, enqueue, mergeState, type Op, replay, visibleState } from "./replica";

type S = { items: string[]; note: string };
const base: S = { items: ["a"], note: "" };

const op = (id: string, partial: Partial<Op<S>> & Pick<Op<S>, "apply">): Op<S> => ({
  id,
  kind: "test.op",
  target: "",
  mode: "optimistic",
  fields: ["items", "note"],
  ...partial,
});
const append = (id: string, item: string, mode: Op<S>["mode"] = "optimistic"): Op<S> =>
  op(id, {
    mode,
    fields: ["items"],
    apply: (s) => (s.items.includes(item) ? s : { ...s, items: [...s.items, item] }),
  });
const setNote = (id: string, note: string, coalesce?: string): Op<S> =>
  op(id, { fields: ["note"], coalesce, apply: (s) => (s.note === note ? s : { ...s, note }) });

test("replay applies ops in order", () => {
  expect(replay([append("1", "b"), setNote("2", "x"), setNote("3", "y")], base)).toEqual({ items: ["a", "b"], note: "y" });
});

test("visibleState skips pessimistic ops and keeps them for the PATCH body", () => {
  const pessimistic = append("1", "b", "pessimistic");
  expect(visibleState([pessimistic, setNote("2", "x")], base)).toEqual({ items: ["a"], note: "x" });
  expect(changeset(pessimistic, base)).toEqual({ items: ["a", "b"] });
});

test("replay throws when an op changes a field it did not declare", () => {
  const sneaky = op("1", { fields: ["note"], apply: (s) => ({ ...s, items: [] }) });
  expect(() => replay([sneaky], base)).toThrow("changed undeclared field items");
});

test("changeset names only changed declared fields, whole", () => {
  const both = op("1", { apply: (s) => ({ items: [...s.items, "b"], note: s.note }) });
  expect(changeset(both, base)).toEqual({ items: ["a", "b"] });
});

test("changeset is empty for an op that changes nothing", () => {
  expect(changeset(setNote("1", ""), base)).toEqual({});
  expect(changeset(append("2", "a"), base)).toEqual({});
});

test("mergeState keeps the reference of an unchanged field and ignores undeclared server fields", () => {
  const merged = mergeState(base, { items: ["a"], note: "n", extra: 1 });
  expect(merged.items === base.items).toBe(true);
  expect(merged.note).toBe("n");
  expect("extra" in merged).toBe(false);
});

test("enqueue replaces an unsent op with the same coalesce key in place and never the one in flight", () => {
  const entry = (o: Op<S>) => ({ op: o });
  const first = entry(setNote("1", "a", "note"));
  const other = entry(append("2", "b"));
  const second = entry(setNote("3", "b", "note"));
  const replaced = enqueue([first, other], second, null);
  expect(replaced.queue.map((q) => q.op.id)).toEqual(["3", "2"]);
  expect(replaced.replaced?.op.id).toBe("1");
  const kept = enqueue([first, other], second, "1");
  expect(kept.queue.map((q) => q.op.id)).toEqual(["1", "2", "3"]);
  expect(kept.replaced).toBeUndefined();
});

test("an idempotent op applied twice equals applied once", () => {
  const once = replay([append("1", "b")], base);
  expect(replay([append("1", "b")], once)).toEqual(once);
});

test("a rebase replays the same op over a newer base and keeps the other change", () => {
  const add = append("1", "b");
  expect(replay([add], base)).toEqual({ items: ["a", "b"], note: "" });
  expect(replay([add], { ...base, items: ["a", "c"] })).toEqual({ items: ["a", "c", "b"], note: "" });
});
