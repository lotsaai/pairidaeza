import { expect, test } from "nsh/test";
import { newId } from "./id";

test("newId is a UUID version 7", () => {
  expect(newId()).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/u);
});

test("newId carries the current time", () => {
  const before = Date.now();
  const id = newId();
  const after = Date.now();
  const time = Number.parseInt(id.replace(/-/gu, "").slice(0, 12), 16);
  expect(time).toBeGreaterThanOrEqual(before);
  expect(time).toBeLessThanOrEqual(after);
});

test("newId does not repeat", () => {
  const ids = new Set<string>();
  for (let i = 0; i < 10_000; i += 1) ids.add(newId());
  expect(ids.size).toBe(10_000);
});
