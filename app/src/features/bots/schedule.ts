export type TimeOfDay = string;

export type Weekday = 0 | 1 | 2 | 3 | 4 | 5 | 6;

export const MINUTE_STEPS = [1, 2, 5, 10, 15, 20, 30] as const;
export type MinuteStep = (typeof MINUTE_STEPS)[number];

export const HOUR_STEPS = [1, 2, 3, 4, 6, 8, 12] as const;
export type HourStep = (typeof HOUR_STEPS)[number];

export type Schedule =
  | { kind: "everyMinutes"; n: MinuteStep }
  | { kind: "everyHours"; n: HourStep }
  | { kind: "daily"; time: TimeOfDay }
  | { kind: "weekdays"; time: TimeOfDay }
  | { kind: "weekly"; days: readonly Weekday[]; time: TimeOfDay }
  | { kind: "monthly"; day: number; time: TimeOfDay };

export type ScheduleKind = Schedule["kind"];

export const WEEKDAYS: readonly { day: Weekday; label: string }[] = [
  { day: 1, label: "Mon" },
  { day: 2, label: "Tue" },
  { day: 3, label: "Wed" },
  { day: 4, label: "Thu" },
  { day: 5, label: "Fri" },
  { day: 6, label: "Sat" },
  { day: 0, label: "Sun" },
];

function number(field: string, min: number, max: number): number | null {
  if (!/^\d{1,2}$/u.test(field)) return null;
  const value = Number(field);
  return value >= min && value <= max ? value : null;
}

const pad = (n: number) => String(n).padStart(2, "0");

function cronTime(time: TimeOfDay): string {
  const [hour = "0", minute = "0"] = time.split(":");
  return `${Number(minute)} ${Number(hour)}`;
}

function timeOf(minute: string, hour: string): TimeOfDay | null {
  const m = number(minute, 0, 59);
  const h = number(hour, 0, 23);
  return m === null || h === null ? null : `${pad(h)}:${pad(m)}`;
}

function step(field: string): number | null {
  if (field === "*") return 1;
  const n = /^\*\/(\d{1,2})$/u.exec(field)?.[1];
  return n === undefined ? null : Number(n);
}

export const isMinuteStep = (n: number | null): n is MinuteStep => MINUTE_STEPS.some((s) => s === n);
export const isHourStep = (n: number | null): n is HourStep => HOUR_STEPS.some((s) => s === n);

type Fields = readonly [minute: string, hour: string, day: string, month: string, weekday: string];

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

const KINDS: readonly ScheduleKind[] = ["everyMinutes", "everyHours", "daily", "weekdays", "weekly", "monthly"];

export const SCHEDULE_KINDS: readonly { value: ScheduleKind; title: string }[] = KINDS.map((value) => ({
  value,
  title: presets[value].label,
}));

const applied = <S>(preset: { cron: (s: S) => string; describe: (s: S) => string }, schedule: S) => ({
  cron: () => preset.cron(schedule),
  describe: () => preset.describe(schedule),
});

function presetOf(schedule: Schedule) {
  switch (schedule.kind) {
    case "everyMinutes":
      return applied(presets.everyMinutes, schedule);
    case "everyHours":
      return applied(presets.everyHours, schedule);
    case "daily":
      return applied(presets.daily, schedule);
    case "weekdays":
      return applied(presets.weekdays, schedule);
    case "weekly":
      return applied(presets.weekly, schedule);
    case "monthly":
      return applied(presets.monthly, schedule);
  }
}

export const toCron = (schedule: Schedule): string => presetOf(schedule).cron();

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

export const describeSchedule = (schedule: Schedule): string => presetOf(schedule).describe();

export const describeCrons = (crons: readonly string[]): string => {
  const schedule = fromCrons(crons);
  return schedule ? describeSchedule(schedule) : crons.join(", ");
};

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
