import { expect, test } from "nsh/test";
import { fromCrons, type Schedule, toCron } from "./schedule";

const presets: Schedule[] = [
  { kind: "everyMinutes", n: 1 },
  { kind: "everyMinutes", n: 15 },
  { kind: "everyHours", n: 1 },
  { kind: "everyHours", n: 6 },
  { kind: "daily", time: "07:05" },
  { kind: "weekdays", time: "09:00" },
  { kind: "weekly", days: [1, 3, 5], time: "18:30" },
  { kind: "monthly", day: 31, time: "00:00" },
];

test("every preset reads back from the cron pattern it writes", () => {
  expect(presets.map((schedule) => fromCrons([toCron(schedule)]))).toEqual(presets);
});

test("presets write the patterns the scheduler reads", () => {
  expect(presets.map(toCron)).toEqual([
    "* * * * *",
    "*/15 * * * *",
    "0 * * * *",
    "0 */6 * * *",
    "5 7 * * *",
    "0 9 * * 1-5",
    "30 18 * * 1,3,5",
    "0 0 31 * *",
  ]);
});

test("patterns no preset writes have no preset, so the editor shows them read-only", () => {
  expect(
    [["*/7 * * * *"], ["0 9 * * 1-5", "0 17 * * 1-5"], ["0 9 1 1 *"], ["0 9 * * 5,1"], ["0 9 * * MON"], ["0 9 * *"]].map((crons) =>
      fromCrons(crons),
    ),
  ).toEqual([null, null, null, null, null, null]);
});
