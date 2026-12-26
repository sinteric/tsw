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

export function dateParts(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 30; i++) {
    const x = dateOf(d);
    out += `${x} ${x.year} ${x.month} ${x.day} ${x.monthCode} ${x.dayOfWeek} ${x.dayOfYear} ${x.weekOfYear} ${x.yearOfWeek} ${x.daysInWeek} ${x.daysInMonth} ${x.daysInYear} ${x.monthsInYear} ${x.inLeapYear}\n`;
  }
  return out;
}

export function dateSums(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 30; i++) {
    const x = dateOf(d);
    const by = new Temporal.Duration(d.next(0, 5), d.next(0, 30), d.next(0, 10), d.next(0, 100));
    const y = x.add(by);
    out += `${x} + ${by} = ${y}, - ${x.subtract(by)}\n`;
  }
  return out;
}

export function datesApart(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 30; i++) {
    const x = dateOf(d);
    const y = dateOf(d);
    out += `${x} ${y} ${x.until(y)} ${x.until(y, { largestUnit: "year" })} ${x.since(y, { largestUnit: "month" })} ${x.until(y, { largestUnit: "week" })}`;
    out += ` ${x.until(y, { largestUnit: "year", smallestUnit: "month", roundingMode: "halfExpand" })} ${x.since(y, { smallestUnit: "week", roundingIncrement: 3, roundingMode: "ceil" })}\n`;
  }
  return out;
}

export function times(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 30; i++) {
    const x = timeOf(d);
    const y = timeOf(d);
    out += `${x} ${x.hour} ${x.minute} ${x.second} ${x.millisecond} ${x.microsecond} ${x.nanosecond} ${x.until(y)} ${x.since(y, { largestUnit: "minute", smallestUnit: "second", roundingMode: "halfEven" })}`;
    out += ` ${x.add({ hours: 5, minutes: 70, nanoseconds: 999 })} ${x.round("minute")} ${x.round({ smallestUnit: "minute", roundingIncrement: 15, roundingMode: "floor" })} ${x.toString({ smallestUnit: "minute" })} ${x.toString({ fractionalSecondDigits: 3 })}\n`;
  }
  return out;
}

export function zoned(seed: i64): string {
  const d = new Dice(seed);
  const zones = ["UTC", "Asia/Seoul", "America/New_York", "Europe/London", "Australia/Lord_Howe", "+05:30", "America/Sao_Paulo"];
  let out = "";
  for (let i = 0; i < 20; i++) {
    const zone = zones[d.next(0, 7)] ?? "UTC";
    const z = recent(d).toZonedDateTime({ timeZone: zone, plainTime: timeOf(d) });
    const w = recent(d).toZonedDateTime({ timeZone: zone, plainTime: timeOf(d) });
    out += `${z} ${z.offset} ${z.offsetNanoseconds} ${z.epochMilliseconds} ${z.hoursInDay} ${z.startOfDay()} ${z.toInstant()} ${z.withTimeZone("Asia/Tokyo")}`;
    out += ` ${z.until(w)} ${z.until(w, { largestUnit: "year" })} ${z.since(w, { largestUnit: "month", smallestUnit: "hour", roundingMode: "halfExpand" })} ${z.add({ months: 5, hours: 30 })} ${z.round("hour")} ${z.round("day")}`;
    out += ` ${z.getTimeZoneTransition("next")?.toString() ?? "none"} ${z.getTimeZoneTransition("previous")?.toString() ?? "none"}\n`;
  }
  return out;
}

export function lasting(seed: i64): string {
  const d = new Dice(seed);
  let out = "";
  for (let i = 0; i < 20; i++) {
    const x = new Temporal.Duration(d.next(0, 3), d.next(0, 20), d.next(0, 6), d.next(0, 50), d.next(0, 40), d.next(0, 100), d.next(0, 100), d.next(0, 2000));
    const t = Temporal.Duration.from({ days: d.next(0, 50), hours: d.next(0, 50), minutes: d.next(0, 500), seconds: d.next(0, 5000) });
    const relativeTo = dateOf(d);
    out += `${x} ${x.negated()} ${x.sign} ${t.round({ largestUnit: "hour" })} ${t.round({ smallestUnit: "minute", roundingIncrement: 15 })} ${t.total("hour")} ${t.total({ unit: "day" })}`;
    out += ` ${x.round({ largestUnit: "year", smallestUnit: "day", relativeTo })} ${x.total({ unit: "month", relativeTo })} ${x.round({ smallestUnit: "week", largestUnit: "week", relativeTo, roundingMode: "trunc" })} ${t.add({ hours: 3 })} ${Temporal.Duration.compare(x, t, { relativeTo })}\n`;
  }
  return out;
}

export function nowThere(): string {
  return `${Temporal.Now.instant()} ${Temporal.Now.timeZoneId()} ${Temporal.Now.zonedDateTimeISO()} ${Temporal.Now.plainDateISO("Asia/Seoul")} ${Temporal.Now.plainTimeISO()} ${Temporal.Now.plainDateTimeISO("+09:00")}`;
}
