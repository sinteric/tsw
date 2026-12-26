function step(n: i64): i64 {
  return (n * 1103515245 + 12345) % 2147483648;
}

function within(n: i64, first: i64, count: i64): i64 {
  return first + (n >> 8) % count;
}

class Dice {
  at: i64;
  constructor(seed: i64) {
    const n = seed % 100000;
    this.at = step(n < 0 ? -n : n);
  }
  next(first: i64, count: i64): i64 {
    this.at = step(this.at);
    return within(this.at, first, count);
  }
}

function dateOf(d: Dice): Temporal.PlainDate {
  return new Temporal.PlainDate(d.next(1880, 260), d.next(1, 12), d.next(1, 28));
}

function recent(d: Dice): Temporal.PlainDate {
  return new Temporal.PlainDate(d.next(1995, 120), d.next(1, 12), d.next(1, 28));
}

function timeOf(d: Dice): Temporal.PlainTime {
  return new Temporal.PlainTime(d.next(0, 24), d.next(0, 60), d.next(0, 60), d.next(0, 1000), d.next(0, 1000), d.next(0, 1000));
}

type Mode = "ceil" | "floor" | "expand" | "trunc" | "halfCeil" | "halfFloor" | "halfExpand" | "halfTrunc" | "halfEven";
type Day = "year" | "month" | "week" | "day";
type Time = "hour" | "minute" | "second" | "millisecond" | "microsecond" | "nanosecond";
type Unit = Day | Time;
type Pick = "compatible" | "earlier" | "later" | "reject";

function mode(d: Dice): Mode {
  const all: Mode[] = ["ceil", "floor", "expand", "trunc", "halfCeil", "halfFloor", "halfExpand", "halfTrunc", "halfEven"];
  return all[d.next(0, 9)] ?? "ceil";
}

function day(d: Dice): Day {
  const all: Day[] = ["year", "month", "week", "day"];
  return all[d.next(0, 4)] ?? "day";
}

function time(d: Dice): Time {
  const all: Time[] = ["hour", "minute", "second", "millisecond", "microsecond", "nanosecond"];
  return all[d.next(0, 6)] ?? "hour";
}

function unit(d: Dice): Unit {
  return d.next(0, 2) === 0 ? day(d) : time(d);
}

function pick(d: Dice): Pick {
  const all: Pick[] = ["compatible", "earlier", "later", "reject"];
  return all[d.next(0, 4)] ?? "reject";
}

function zone(d: Dice): string {
  const zones = ["UTC", "Asia/Seoul", "America/New_York", "Europe/London", "Australia/Lord_Howe", "-03:30", "America/Sao_Paulo", "Pacific/Apia", "Europe/Lisbon", "Asia/Tehran"];
  return zones[d.next(0, 10)] ?? "UTC";
}

function said(f: () => string): string {
  try {
    return f();
  } catch (e) {
    return e instanceof Error ? e.name : "?";
  }
}

function by(d: Dice): i64 {
  const all = [1, 1, 2, 5, 10, 15, 30, 100, 7, 500];
  return all[d.next(0, 10)] ?? 1;
}

function near(d: Dice, zone: string): Temporal.ZonedDateTime {
  const z = recent(d).toZonedDateTime(zone);
  const at = z.getTimeZoneTransition("next") ?? z;
  return at.add({ minutes: d.next(-200, 400), nanoseconds: d.next(-3, 7) });
}

export function dateSteps(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 40; i++) {
    const [x, y] = [dateOf(d), dateOf(d)];
    const how = { largestUnit: day(d), smallestUnit: day(d), roundingIncrement: by(d), roundingMode: mode(d) };
    out += `${x} ${y} ${how.largestUnit} ${how.smallestUnit} ${how.roundingIncrement} ${how.roundingMode} ${said(() => x.until(y, { ...how }).toString())} ${said(() => x.since(y, { ...how }).toString())}\n`;
  }
  return out;
}

export function timeSteps(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 40; i++) {
    const [x, y] = [timeOf(d), timeOf(d)];
    const how = { largestUnit: time(d), smallestUnit: time(d), roundingIncrement: by(d), roundingMode: mode(d) };
    const to = { smallestUnit: how.smallestUnit, roundingIncrement: how.roundingIncrement, roundingMode: how.roundingMode };
    out += `${x} ${y} ${how.largestUnit} ${how.smallestUnit} ${how.roundingIncrement} ${how.roundingMode} ${said(() => x.until(y, { ...how }).toString())} ${said(() => x.since(y, { ...how }).toString())} ${said(() => x.round({ ...to }).toString())}\n`;
  }
  return out;
}

export function plainSteps(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 40; i++) {
    const x = dateOf(d).toPlainDateTime(timeOf(d));
    const y = d.next(0, 3) === 0 ? x.add({ hours: d.next(-90, 180), nanoseconds: d.next(-5, 10) }) : dateOf(d).toPlainDateTime(timeOf(d));
    const how = { largestUnit: unit(d), smallestUnit: unit(d), roundingIncrement: by(d), roundingMode: mode(d) };
    out += `${x} ${y} ${how.largestUnit} ${how.smallestUnit} ${how.roundingIncrement} ${how.roundingMode} ${said(() => x.until(y, { ...how }).toString())} ${said(() => x.since(y, { ...how }).toString())} ${x.add({ months: d.next(-20, 40), days: 0 })}`;
    const to = { smallestUnit: time(d), roundingIncrement: by(d), roundingMode: mode(d) };
    out += ` ${said(() => x.round({ ...to }).toString())} ${x.round("day")} ${Temporal.PlainDateTime.compare(x, y)} ${x.equals(y)} ${x.toPlainTime()} ${x.toPlainDate()}\n`;
  }
  return out;
}

export function zonedSteps(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 15; i++) {
    const there = zone(d);
    const x = near(d, there);
    const y = d.next(0, 2) === 0 ? x.add({ hours: d.next(-90, 180), nanoseconds: d.next(-5, 10) }) : near(d, there);
    const how = { largestUnit: unit(d), smallestUnit: unit(d), roundingIncrement: by(d), roundingMode: mode(d) };
    out += `${x} ${y} ${how.largestUnit} ${how.smallestUnit} ${how.roundingIncrement} ${how.roundingMode} ${said(() => x.until(y, { ...how }).toString())} ${said(() => x.since(y, { ...how }).toString())}`;
    const to = { smallestUnit: time(d), roundingIncrement: by(d), roundingMode: mode(d) };
    out += ` ${to.smallestUnit} ${to.roundingIncrement} ${to.roundingMode} ${said(() => x.round({ ...to }).toString())} ${x.round("day")} ${x.startOfDay()} ${x.hoursInDay} ${said(() => x.with({ hour: 2, minute: 30 }, { disambiguation: pick(d) }).toString())}`;
    out += ` ${x.toPlainDateTime().toZonedDateTime(there)} ${x.withPlainTime("02:15")} ${x.withPlainTime()} ${x.add({ days: 1 })} ${x.subtract({ months: 1, hours: 3 })} ${x.toString({ smallestUnit: "minute", timeZoneName: "never" })}\n`;
  }
  return out;
}

export function gaps(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 25; i++) {
    const there = zone(d);
    const x = near(d, there).toPlainDateTime().add({ minutes: d.next(-90, 180) });
    const how = pick(d);
    out += `${x} ${there} ${how} ${said(() => x.toZonedDateTime(there, { disambiguation: how }).toString())} ${said(() => x.toPlainDate().toZonedDateTime(there).toString())}`;
    out += ` ${said(() => Temporal.ZonedDateTime.from(`${x}+01:00[${there}]`, { offset: "use" }).toString())} ${said(() => Temporal.ZonedDateTime.from(`${x}-04:00[${there}]`, { offset: "prefer", disambiguation: how }).toString())} ${said(() => Temporal.ZonedDateTime.from(`${x}+09:00[${there}]`).toString())}\n`;
  }
  return out;
}

export function lengths(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 30; i++) {
    const s = d.next(0, 2) * 2 - 1;
    const x = Temporal.Duration.from({ years: s * d.next(0, 3), months: s * d.next(0, 20), weeks: s * d.next(0, 6), days: s * d.next(0, 50), hours: s * d.next(0, 40), minutes: s * d.next(0, 100), nanoseconds: s * d.next(0, 100000) });
    const t = Temporal.Duration.from({ days: s * d.next(0, 50), hours: s * d.next(0, 50), minutes: s * d.next(0, 500), seconds: s * d.next(0, 5000), milliseconds: s * d.next(0, 9000) });
    const relativeTo = dateOf(d);
    const zoned = near(d, zone(d));
    const [largestUnit, smallestUnit, roundingIncrement, roundingMode] = [unit(d), unit(d), by(d), mode(d)];
    const u = unit(d);
    out += `${x} ${t} ${relativeTo} ${zoned} ${largestUnit} ${smallestUnit} ${roundingIncrement} ${roundingMode} ${u}`;
    out += ` ${said(() => x.round({ largestUnit, smallestUnit, roundingIncrement, roundingMode, relativeTo }).toString())} ${said(() => x.round({ largestUnit, smallestUnit, roundingIncrement, roundingMode, relativeTo: zoned }).toString())} ${said(() => t.round({ largestUnit, smallestUnit, roundingIncrement, roundingMode }).toString())}`;
    out += ` ${said(() => String(x.total({ unit: u, relativeTo })))} ${said(() => String(x.total({ unit: u, relativeTo: zoned })))} ${said(() => String(t.total(u)))} ${said(() => x.add(t).toString())} ${t.subtract({ hours: 7 })}`;
    out += ` ${Temporal.Duration.compare(x, t, { relativeTo: zoned })} ${x.toString({ smallestUnit: "second", roundingMode: "ceil" })} ${x.abs()} ${x.with({ hours: s * 2 })} ${x.blank}\n`;
  }
  return out;
}
