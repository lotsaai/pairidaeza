// A routine's schedule as the editor offers it: a preset, written to and read from one cron pattern by the table below. A routine
// whose patterns match no preset (several patterns, or one the app did not write) has no preset and shows its patterns as they are.

/** A time of day on a 24-hour clock, as `TimeField` writes it: `"HH:MM"`. */
export type TimeOfDay = string;

/** A day of the week as cron numbers it: 0 for Sunday to 6 for Saturday. */
export type Weekday = 0 | 1 | 2 | 3 | 4 | 5 | 6;

/** Minutes between runs that divide the hour, so every run is the same distance from the last. */
export const MINUTE_STEPS = [1, 2, 5, 10, 15, 20, 30] as const;
export type MinuteStep = (typeof MINUTE_STEPS)[number];

/** Hours between runs that divide the day. */
export const HOUR_STEPS = [1, 2, 3, 4, 6, 8, 12] as const;
export type HourStep = (typeof HOUR_STEPS)[number];

/** A schedule the editor offers. */
export type Schedule =
  | { kind: "everyMinutes"; n: MinuteStep }
  | { kind: "everyHours"; n: HourStep }
  | { kind: "daily"; time: TimeOfDay }
  | { kind: "weekdays"; time: TimeOfDay }
  | { kind: "weekly"; days: readonly Weekday[]; time: TimeOfDay }
  | { kind: "monthly"; day: number; time: TimeOfDay };

export type ScheduleKind = Schedule["kind"];

/** Weekdays in the order a week reads in the editor, Monday first, with their short names. */
export const WEEKDAYS: readonly { day: Weekday; label: string }[] = [
  { day: 1, label: "Mon" },
  { day: 2, label: "Tue" },
  { day: 3, label: "Wed" },
  { day: 4, label: "Thu" },
  { day: 5, label: "Fri" },
  { day: 6, label: "Sat" },
  { day: 0, label: "Sun" },
];

/** A cron number field: digits only, within `min` and `max`. */
function number(field: string, min: number, max: number): number | null {
  if (!/^\d{1,2}$/u.test(field)) return null;
  const value = Number(field);
  return value >= min && value <= max ? value : null;
}

const pad = (n: number) => String(n).padStart(2, "0");

/** The minute and hour fields of a time of day. */
function cronTime(time: TimeOfDay): string {
  const [hour = "0", minute = "0"] = time.split(":");
  return `${Number(minute)} ${Number(hour)}`;
}

/** The time of day of a pattern's minute and hour fields, or null when they are not one time. */
function timeOf(minute: string, hour: string): TimeOfDay | null {
  const m = number(minute, 0, 59);
  const h = number(hour, 0, 23);
  return m === null || h === null ? null : `${pad(h)}:${pad(m)}`;
}

/** The step of a `*` or `*\/n` field, or null when the field is anything else. */
function step(field: string): number | null {
  if (field === "*") return 1;
  const n = /^\*\/(\d{1,2})$/u.exec(field)?.[1];
  return n === undefined ? null : Number(n);
}

/** Whether `n` is a step the Every few minutes preset offers. */
export const isMinuteStep = (n: number | null): n is MinuteStep => MINUTE_STEPS.some((s) => s === n);
/** Whether `n` is a step the Every few hours preset offers. */
export const isHourStep = (n: number | null): n is HourStep => HOUR_STEPS.some((s) => s === n);

/** The five fields of a cron pattern. */
type Fields = readonly [minute: string, hour: string, day: string, month: string, weekday: string];

/** Each preset: its label in the editor, its pattern, the preset a pattern means (null when it means another), and how a list
 * reads it. */
const presets: {
  [K in ScheduleKind]: {
    label: string;
    cron: (s: Extract<Schedule, { kind: K }>) => string;
    read: (f: Fields) => Extract<Schedule, { kind: K }> | null;
    describe: (s: Extract<Schedule, { kind: K }>) => string;
  };
} = {
  everyMinutes: {
    label: "Every few minutes",
    cron: (s) => `${s.n === 1 ? "*" : `*/${s.n}`} * * * *`,
    read: ([minute, hour, day, month, weekday]) => {
      const n = step(minute);
      return hour === "*" && day === "*" && month === "*" && weekday === "*" && isMinuteStep(n) ? { kind: "everyMinutes", n } : null;
    },
    describe: (s) => (s.n === 1 ? "Every minute" : `Every ${s.n} minutes`),
  },
  everyHours: {
    label: "Every few hours",
    cron: (s) => `0 ${s.n === 1 ? "*" : `*/${s.n}`} * * *`,
    read: ([minute, hour, day, month, weekday]) => {
      const n = step(hour);
      return minute === "0" && day === "*" && month === "*" && weekday === "*" && isHourStep(n) ? { kind: "everyHours", n } : null;
    },
    describe: (s) => (s.n === 1 ? "Every hour" : `Every ${s.n} hours`),
  },
  daily: {
    label: "Daily",
    cron: (s) => `${cronTime(s.time)} * * *`,
    read: ([minute, hour, day, month, weekday]) => {
      const time = timeOf(minute, hour);
      return time && day === "*" && month === "*" && weekday === "*" ? { kind: "daily", time } : null;
    },
    describe: (s) => `Daily at ${s.time}`,
  },
  weekdays: {
    label: "Weekdays",
    cron: (s) => `${cronTime(s.time)} * * 1-5`,
    read: ([minute, hour, day, month, weekday]) => {
      const time = timeOf(minute, hour);
      return time && day === "*" && month === "*" && weekday === "1-5" ? { kind: "weekdays", time } : null;
    },
    describe: (s) => `Weekdays at ${s.time}`,
  },
  weekly: {
    label: "Weekly",
    cron: (s) => `${cronTime(s.time)} * * ${[...s.days].sort((a, b) => a - b).join(",")}`,
    read: ([minute, hour, day, month, weekday]) => {
      const time = timeOf(minute, hour);
      const days = weekday.split(",").map((d) => number(d, 0, 6));
      const valid = days.filter((d): d is Weekday => d !== null);
      if (!time || day !== "*" || month !== "*" || valid.length !== days.length) return null;
      const sorted = valid.filter((d, i) => valid.indexOf(d) === i).sort((a, b) => a - b);
      // The pattern this preset writes, and no other spelling of the same days.
      return sorted.join(",") === weekday ? { kind: "weekly", days: sorted, time } : null;
    },
    describe: (s) =>
      `${WEEKDAYS.filter((w) => s.days.includes(w.day))
        .map((w) => w.label)
        .join(", ")} at ${s.time}`,
  },
  monthly: {
    label: "Monthly",
    cron: (s) => `${cronTime(s.time)} ${s.day} * *`,
    read: ([minute, hour, day, month, weekday]) => {
      const time = timeOf(minute, hour);
      const d = number(day, 1, 31);
      return time && d !== null && month === "*" && weekday === "*" ? { kind: "monthly", day: d, time } : null;
    },
    describe: (s) => `Monthly on day ${s.day} at ${s.time}`,
  },
};

/** The presets in the order the editor lists them. */
const KINDS: readonly ScheduleKind[] = ["everyMinutes", "everyHours", "daily", "weekdays", "weekly", "monthly"];

/** The presets as the editor's picker lists them. */
export const SCHEDULE_KINDS: readonly { value: ScheduleKind; title: string }[] = KINDS.map((value) => ({
  value,
  title: presets[value].label,
}));

/** The cron pattern of a schedule. */
export function toCron(schedule: Schedule): string {
  // Each entry takes the schedule of its own kind; TypeScript cannot follow the pairing through the index.
  const preset = presets[schedule.kind] as { cron: (s: Schedule) => string };
  return preset.cron(schedule);
}

/** The preset a routine's patterns mean, or null when they are not one pattern any preset writes. */
export function fromCrons(crons: readonly string[]): Schedule | null {
  const [only, ...rest] = crons;
  if (only === undefined || rest.length > 0) return null;
  const [minute, hour, day, month, weekday, ...more] = only.trim().split(/\s+/u);
  if (minute === undefined || hour === undefined || day === undefined || month === undefined || weekday === undefined) return null;
  if (more.length > 0) return null;
  const fields: Fields = [minute, hour, day, month, weekday];
  for (const kind of KINDS) {
    const read = presets[kind].read(fields);
    if (read) return read;
  }
  return null;
}

/** How a list reads a schedule. */
export function describeSchedule(schedule: Schedule): string {
  const preset = presets[schedule.kind] as { describe: (s: Schedule) => string };
  return preset.describe(schedule);
}

/** How a list reads a routine's patterns: its preset, or the patterns as they are. */
export const describeCrons = (crons: readonly string[]): string => {
  const schedule = fromCrons(crons);
  return schedule ? describeSchedule(schedule) : crons.join(", ");
};

/** The schedule a preset starts from when the editor switches to it, keeping the time of day the schedule had. */
export function switchKind(from: Schedule, kind: ScheduleKind): Schedule {
  const time = "time" in from ? from.time : "09:00";
  switch (kind) {
    case "everyMinutes":
      return { kind, n: 15 };
    case "everyHours":
      return { kind, n: 1 };
    case "daily":
    case "weekdays":
      return { kind, time };
    case "weekly":
      return { kind, days: from.kind === "weekly" ? from.days : [1], time };
    case "monthly":
      return { kind, day: from.kind === "monthly" ? from.day : 1, time };
  }
}
