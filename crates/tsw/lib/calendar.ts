class tsw$RangeError extends Error {
  name = "RangeError";
}

type tsw$PlainDate = { readonly year: i64; readonly month: i64; readonly day: i64 };

type tsw$PlainTime = { readonly ns: i64 };

type tsw$PlainDateTime = { readonly date: tsw$PlainDate; readonly ns: i64 };

type tsw$Instant = { readonly days: i64; readonly ns: i64 };

type tsw$ZonedDateTime = {
  readonly timeZoneId: string;
  readonly at: tsw$Instant;
  readonly there: tsw$PlainDateTime;
  readonly offset: i64;
};

type tsw$Duration = {
  readonly years: i64;
  readonly months: i64;
  readonly weeks: i64;
  readonly days: i64;
  readonly hours: i64;
  readonly minutes: i64;
  readonly seconds: i64;
  readonly milliseconds: i64;
  readonly microseconds: i64;
  readonly nanoseconds: i64;
};

type tsw$PlainDateLike = { readonly is: tsw$PlainDate };

type tsw$PlainTimeLike = { readonly is: tsw$PlainTime };

type tsw$PlainDateTimeLike = { readonly is: tsw$PlainDateTime };

type tsw$InstantLike = { readonly is: tsw$Instant };

type tsw$ZonedDateTimeLike = { readonly is: tsw$ZonedDateTime };

type tsw$DurationLike = { readonly is: tsw$Duration };

type tsw$RelativeLike = { readonly date: tsw$PlainDate; readonly zoned: tsw$ZonedDateTime | null };

type tsw$DateFields = { readonly year: i64; readonly month: i64; readonly day: i64 };

type tsw$RelativeFields = { readonly year: i64; readonly month: i64; readonly day: i64 };

type tsw$DateParts = { readonly year?: i64; readonly month?: i64; readonly day?: i64 };

type tsw$TimeParts = {
  readonly hour?: i64;
  readonly minute?: i64;
  readonly second?: i64;
  readonly millisecond?: i64;
  readonly microsecond?: i64;
  readonly nanosecond?: i64;
};

type tsw$DateTimeFields = {
  readonly year: i64;
  readonly month: i64;
  readonly day: i64;
  readonly hour?: i64;
  readonly minute?: i64;
  readonly second?: i64;
  readonly millisecond?: i64;
  readonly microsecond?: i64;
  readonly nanosecond?: i64;
};

type tsw$DateTimeParts = {
  readonly year?: i64;
  readonly month?: i64;
  readonly day?: i64;
  readonly hour?: i64;
  readonly minute?: i64;
  readonly second?: i64;
  readonly millisecond?: i64;
  readonly microsecond?: i64;
  readonly nanosecond?: i64;
};

type tsw$ZonedFields = {
  readonly timeZone: string;
  readonly year: i64;
  readonly month: i64;
  readonly day: i64;
  readonly hour?: i64;
  readonly minute?: i64;
  readonly second?: i64;
  readonly millisecond?: i64;
  readonly microsecond?: i64;
  readonly nanosecond?: i64;
  readonly offset?: string;
};

type tsw$ZonedParts = {
  readonly year?: i64;
  readonly month?: i64;
  readonly day?: i64;
  readonly hour?: i64;
  readonly minute?: i64;
  readonly second?: i64;
  readonly millisecond?: i64;
  readonly microsecond?: i64;
  readonly nanosecond?: i64;
  readonly offset?: string;
};

type tsw$DurationParts = {
  readonly years?: i64;
  readonly months?: i64;
  readonly weeks?: i64;
  readonly days?: i64;
  readonly hours?: i64;
  readonly minutes?: i64;
  readonly seconds?: i64;
  readonly milliseconds?: i64;
  readonly microseconds?: i64;
  readonly nanoseconds?: i64;
};

type tsw$Overflow = "constrain" | "reject";

type tsw$Disambiguation = "compatible" | "earlier" | "later" | "reject";

type tsw$OffsetUse = "use" | "ignore" | "prefer" | "reject";

type tsw$RoundingMode =
  | "ceil"
  | "floor"
  | "expand"
  | "trunc"
  | "halfCeil"
  | "halfFloor"
  | "halfExpand"
  | "halfTrunc"
  | "halfEven";

type tsw$DateUnit =
  | "year"
  | "years"
  | "month"
  | "months"
  | "week"
  | "weeks"
  | "day"
  | "days";

type tsw$TimeUnit =
  | "hour"
  | "hours"
  | "minute"
  | "minutes"
  | "second"
  | "seconds"
  | "millisecond"
  | "milliseconds"
  | "microsecond"
  | "microseconds"
  | "nanosecond"
  | "nanoseconds";

type tsw$DayUnit = "day" | "days" | tsw$TimeUnit;

type tsw$Unit = tsw$DateUnit | tsw$TimeUnit;

type tsw$TextUnit = "minute" | "minutes" | tsw$SecondUnit;

type tsw$SecondUnit =
  | "second"
  | "seconds"
  | "millisecond"
  | "milliseconds"
  | "microsecond"
  | "microseconds"
  | "nanosecond"
  | "nanoseconds";

type tsw$OverflowOptions = { readonly overflow?: tsw$Overflow };

type tsw$ZoneOptions = { readonly disambiguation?: tsw$Disambiguation };

type tsw$ZonedOptions = {
  readonly overflow?: tsw$Overflow;
  readonly disambiguation?: tsw$Disambiguation;
  readonly offset?: tsw$OffsetUse;
};

type tsw$DateSteps = {
  readonly largestUnit?: "auto" | tsw$DateUnit;
  readonly smallestUnit?: tsw$DateUnit;
  readonly roundingIncrement?: i64;
  readonly roundingMode?: tsw$RoundingMode;
};

type tsw$TimeSteps = {
  readonly largestUnit?: "auto" | tsw$TimeUnit;
  readonly smallestUnit?: tsw$TimeUnit;
  readonly roundingIncrement?: i64;
  readonly roundingMode?: tsw$RoundingMode;
};

type tsw$Steps = {
  readonly largestUnit?: "auto" | tsw$Unit;
  readonly smallestUnit?: tsw$Unit;
  readonly roundingIncrement?: i64;
  readonly roundingMode?: tsw$RoundingMode;
};

const tsw$DAY = 86400000000000;

const tsw$LAST = 100000000;

function tsw$wrong(message: string): never {
  throw new tsw$RangeError(message);
}

class tsw$TypeError extends Error {
  name = "TypeError";
}

function tsw$given(some: boolean, one: string): void {
  if (!some) {
    throw new tsw$TypeError("no field is given: write at least one, such as " + one);
  }
}

function tsw$floor(a: i64, b: i64): i64 {
  return a % b < 0 ? idiv(a, b) - 1 : idiv(a, b);
}

function tsw$leap(year: i64): boolean {
  return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}

function tsw$monthDays(year: i64, month: i64): i64 {
  if (month === 2) {
    return tsw$leap(year) ? 29 : 28;
  }
  return month === 4 || month === 6 || month === 9 || month === 11 ? 30 : 31;
}

function tsw$dayNumber(year: i64, month: i64, day: i64): i64 {
  const y = month > 2 ? year : year - 1;
  const ages = idiv(y + 400000, 400);
  const rest = y + 400000 - ages * 400;
  const past = idiv(153 * (month > 2 ? month - 3 : month + 9) + 2, 5) + day - 1;
  return ages * 146097 + rest * 365 + idiv(rest, 4) - idiv(rest, 100) + past - 146816468;
}

function tsw$numbered(days: i64): tsw$PlainDate {
  const n = days + 146816468;
  const ages = idiv(n, 146097);
  const rest = n - ages * 146097;
  const y = idiv(rest - idiv(rest, 1460) + idiv(rest, 36524) - idiv(rest, 146096), 365);
  const past = rest - (365 * y + idiv(y, 4) - idiv(y, 100));
  const m = idiv(5 * past + 2, 153);
  const month = m < 10 ? m + 3 : m - 9;
  return {
    year: ages * 400 + y - 400000 + (month <= 2 ? 1 : 0),
    month,
    day: past - idiv(153 * m + 2, 5) + 1,
  };
}

function tsw$dayOf(d: tsw$PlainDate): i64 {
  return tsw$dayNumber(d.year, d.month, d.day);
}

function tsw$yearIn(year: i64): i64 {
  if (year < -271821 || year > 275760) {
    tsw$wrong("the year " + String(year) + " is out of range");
  }
  return year;
}

function tsw$dated(year: i64, month: i64, day: i64): tsw$PlainDate {
  const n = tsw$dayNumber(tsw$yearIn(year), month, day);
  if (n < -tsw$LAST - 1 || n > tsw$LAST) {
    tsw$wrong("the date is out of range");
  }
  return { year, month, day };
}

function tsw$dateAt(days: i64): tsw$PlainDate {
  if (days < -tsw$LAST - 1 || days > tsw$LAST) {
    tsw$wrong("the date is out of range");
  }
  return tsw$numbered(days);
}

function tsw$ranged(value: i64, first: i64, last: i64, what: string, keep: boolean): i64 {
  if (value >= first && value <= last) {
    return value;
  }
  if (!keep) {
    tsw$wrong(String(value) + " is not a " + what + ", which is from " + String(first) + " to " + String(last));
  }
  return value < first ? first : last;
}

function tsw$positive(value: i64, what: string): i64 {
  if (value < 1) {
    tsw$wrong(String(value) + " is not a " + what + ": it starts at 1");
  }
  return value;
}

function tsw$dateFrom(year: i64, month: i64, day: i64, keep: boolean): tsw$PlainDate {
  const m = tsw$ranged(tsw$positive(month, "month"), 1, 12, "month", keep);
  const last = tsw$monthDays(tsw$yearIn(year), m);
  return tsw$dated(year, m, tsw$ranged(tsw$positive(day, "day"), 1, last, "day of this month", keep));
}

function tsw$clock(
  hour: i64,
  minute: i64,
  second: i64,
  millisecond: i64,
  microsecond: i64,
  nanosecond: i64,
  keep: boolean,
): i64 {
  const seconds =
    tsw$ranged(hour, 0, 23, "hour", keep) * 3600 +
    tsw$ranged(minute, 0, 59, "minute", keep) * 60 +
    tsw$ranged(second, 0, 59, "second", keep);
  return (
    seconds * 1000000000 +
    tsw$ranged(millisecond, 0, 999, "millisecond", keep) * 1000000 +
    tsw$ranged(microsecond, 0, 999, "microsecond", keep) * 1000 +
    tsw$ranged(nanosecond, 0, 999, "nanosecond", keep)
  );
}

function tsw$clockPart(ns: i64, unit: i64): i64 {
  return idiv(ns, tsw$unitSize(unit)) % (unit === 4 ? 24 : unit < 7 ? 60 : 1000);
}

function tsw$clockGiven(t: tsw$TimeParts): boolean {
  return (
    t.hour != null ||
    t.minute != null ||
    t.second != null ||
    t.millisecond != null ||
    t.microsecond != null ||
    t.nanosecond != null
  );
}

function tsw$clockWith(ns: i64, t: tsw$TimeParts, keep: boolean): i64 {
  return tsw$clock(
    t.hour ?? tsw$clockPart(ns, 4),
    t.minute ?? tsw$clockPart(ns, 5),
    t.second ?? tsw$clockPart(ns, 6),
    t.millisecond ?? tsw$clockPart(ns, 7),
    t.microsecond ?? tsw$clockPart(ns, 8),
    t.nanosecond ?? tsw$clockPart(ns, 9),
    keep,
  );
}

function tsw$datedTime(date: tsw$PlainDate, ns: i64): tsw$PlainDateTime {
  if (tsw$dayOf(date) === -tsw$LAST - 1 && ns === 0) {
    tsw$wrong("the date and time are out of range");
  }
  return { date, ns };
}

function tsw$instantAt(days: i64, ns: i64): tsw$Instant {
  if (days < -tsw$LAST || days > tsw$LAST || (days === tsw$LAST && ns > 0)) {
    tsw$wrong("the instant is out of range");
  }
  return { days, ns };
}

function tsw$span(days: i64, ns: i64): tsw$Instant {
  const more = tsw$floor(ns, tsw$DAY);
  return { days: days + more, ns: ns - more * tsw$DAY };
}

function tsw$sum(a: tsw$Instant, b: tsw$Instant): tsw$Instant {
  return tsw$span(a.days + b.days, a.ns + b.ns);
}

function tsw$minus(a: tsw$Instant, b: tsw$Instant): tsw$Instant {
  return tsw$span(a.days - b.days, a.ns - b.ns);
}

function tsw$turned(a: tsw$Instant): tsw$Instant {
  return a.ns === 0 ? { days: -a.days, ns: 0 } : { days: -a.days - 1, ns: tsw$DAY - a.ns };
}

function tsw$signOf(a: tsw$Instant): i64 {
  return a.days < 0 ? -1 : a.days === 0 && a.ns === 0 ? 0 : 1;
}

function tsw$length(a: tsw$Instant): tsw$Instant {
  return a.days < 0 ? tsw$turned(a) : a;
}

function tsw$order(a: i64, b: i64): i64 {
  return a < b ? -1 : a > b ? 1 : 0;
}

function tsw$orderOf(a: tsw$Instant, b: tsw$Instant): i64 {
  return a.days === b.days ? tsw$order(a.ns, b.ns) : tsw$order(a.days, b.days);
}

function tsw$epoch(t: tsw$PlainDateTime): tsw$Instant {
  return { days: tsw$dayOf(t.date), ns: t.ns };
}

function tsw$datesOrder(a: tsw$PlainDate, b: tsw$PlainDate): i64 {
  if (a.year !== b.year) {
    return tsw$order(a.year, b.year);
  }
  return a.month === b.month ? tsw$order(a.day, b.day) : tsw$order(a.month, b.month);
}

function tsw$unitOf(unit: tsw$Unit): i64 {
  switch (unit) {
    case "year":
    case "years":
      return 0;
    case "month":
    case "months":
      return 1;
    case "week":
    case "weeks":
      return 2;
    case "day":
    case "days":
      return 3;
    case "hour":
    case "hours":
      return 4;
    case "minute":
    case "minutes":
      return 5;
    case "second":
    case "seconds":
      return 6;
    case "millisecond":
    case "milliseconds":
      return 7;
    case "microsecond":
    case "microseconds":
      return 8;
    default:
      return 9;
  }
}

function tsw$largest(unit: "auto" | tsw$Unit | null): i64 {
  return unit == null || unit === "auto" ? -1 : tsw$unitOf(unit);
}

const tsw$SIZES: readonly i64[] = [
  tsw$DAY,
  tsw$DAY,
  tsw$DAY,
  tsw$DAY,
  3600000000000,
  60000000000,
  1000000000,
  1000000,
  1000,
  1,
];

function tsw$unitSize(unit: i64): i64 {
  return tsw$SIZES[unit] ?? 1;
}

const tsw$NAMES: readonly string[] = [
  "year",
  "month",
  "week",
  "day",
  "hour",
  "minute",
  "second",
  "millisecond",
  "microsecond",
  "nanosecond",
];

function tsw$unitName(unit: i64): string {
  return tsw$NAMES[unit] ?? "";
}

type tsw$How = { readonly largest: i64; readonly smallest: i64; readonly by: i64; readonly mode: tsw$RoundingMode };

function tsw$modeOf(mode: tsw$RoundingMode, below: boolean): i64 {
  switch (mode) {
    case "ceil":
      return below ? 0 : 1;
    case "floor":
      return below ? 1 : 0;
    case "expand":
      return 1;
    case "trunc":
      return 0;
    case "halfCeil":
      return below ? 2 : 3;
    case "halfFloor":
      return below ? 3 : 2;
    case "halfExpand":
      return 3;
    case "halfTrunc":
      return 2;
    default:
      return 4;
  }
}

function tsw$up(mode: i64, half: i64, odd: boolean): boolean {
  if (mode < 2) {
    return mode === 1;
  }
  return half > 0 || (half === 0 && (mode === 3 || (mode === 4 && odd)));
}

function tsw$nearest(days: i64, ns: i64, size: i64, mode: i64): i64 {
  const rest = ns % size;
  if (rest === 0) {
    return ns;
  }
  const odd = ((days % 2) * idiv(tsw$DAY, size) + idiv(ns, size)) % 2 !== 0;
  return ns - rest + (tsw$up(mode, tsw$order(rest, size - rest), odd) ? size : 0);
}

function tsw$roundedDays(a: tsw$Instant, by: i64, mode: i64): i64 {
  const rest = a.days % by;
  if (rest === 0 && a.ns === 0) {
    return a.days;
  }
  const whole: tsw$Instant = { days: rest, ns: a.ns };
  const half = tsw$orderOf(tsw$sum(whole, whole), { days: by, ns: 0 });
  return a.days - rest + (tsw$up(mode, half, idiv(a.days, by) % 2 !== 0) ? by : 0);
}

function tsw$roundedSpan(a: tsw$Instant, unit: i64, by: i64, how: tsw$RoundingMode): tsw$Instant {
  const size = tsw$length(a);
  const mode = tsw$modeOf(how, a.days < 0);
  const made: tsw$Instant =
    unit < 4
      ? { days: tsw$roundedDays(size, by, mode), ns: 0 }
      : tsw$span(size.days, tsw$nearest(size.days, size.ns, tsw$unitSize(unit) * by, mode));
  return a.days < 0 ? tsw$turned(made) : made;
}

function tsw$stepOk(by: i64, unit: i64, day: boolean): i64 {
  const all = unit === 4 ? 24 : unit < 7 ? 60 : 1000;
  if (by < 1 || by > 1000000000) {
    tsw$wrong("roundingIncrement is from 1 to 1000000000, not " + String(by));
  }
  if (unit > 3 && !day && (by >= all || all % by !== 0)) {
    tsw$wrong(String(by) + " " + tsw$unitName(unit) + "s do not divide the next unit");
  }
  if (day && unit > 3 && tsw$DAY % (tsw$unitSize(unit) * by) !== 0) {
    tsw$wrong(String(by) + " " + tsw$unitName(unit) + "s do not divide a day");
  }
  return by;
}

function tsw$howFor(
  largestUnit: i64,
  smallestUnit: i64,
  by: i64,
  mode: tsw$RoundingMode,
  most: i64,
): tsw$How {
  const usual = smallestUnit < most ? smallestUnit : most;
  const largest = largestUnit < 0 ? usual : largestUnit;
  if (largest > smallestUnit) {
    tsw$wrong("the largest unit, " + tsw$unitName(largest) + ", is smaller than the smallest, " + tsw$unitName(smallestUnit));
  }
  return {
    largest,
    smallest: smallestUnit,
    by: tsw$stepOk(by, smallestUnit, false),
    mode,
  };
}

function tsw$opposite(mode: tsw$RoundingMode): tsw$RoundingMode {
  switch (mode) {
    case "ceil":
      return "floor";
    case "floor":
      return "ceil";
    case "halfCeil":
      return "halfFloor";
    case "halfFloor":
      return "halfCeil";
    default:
      return mode;
  }
}

function tsw$dateSum(
  date: tsw$PlainDate,
  years: i64,
  months: i64,
  weeks: i64,
  days: i64,
  keep: boolean,
): tsw$PlainDate {
  const all = (date.year + years) * 12 + date.month - 1 + months;
  const year = tsw$yearIn(tsw$floor(all, 12));
  const month = all - year * 12 + 1;
  const day = tsw$ranged(date.day, 1, tsw$monthDays(year, month), "day of this month", keep);
  return tsw$dateAt(tsw$dayNumber(year, month, day) + weeks * 7 + days);
}

type tsw$Gap = {
  readonly years: i64;
  readonly months: i64;
  readonly weeks: i64;
  readonly days: i64;
  readonly time: tsw$Instant;
};

function tsw$moved(date: tsw$PlainDate, by: tsw$Gap): tsw$PlainDate {
  return tsw$dateSum(date, by.years, by.months, by.weeks, by.days, true);
}

const tsw$NONE: tsw$Gap = { years: 0, months: 0, weeks: 0, days: 0, time: { days: 0, ns: 0 } };

function tsw$datesGap(a: tsw$PlainDate, b: tsw$PlainDate, largest: i64): tsw$Gap {
  const sign = tsw$datesOrder(b, a);
  if (sign === 0) {
    return { ...tsw$NONE };
  }
  if (largest > 1) {
    const days = tsw$dayOf(b) - tsw$dayOf(a);
    return largest === 2 ? { ...tsw$NONE, weeks: idiv(days, 7), days: days % 7 } : { ...tsw$NONE, days };
  }
  let months = (b.year - a.year) * 12 + b.month - a.month;
  if (sign * (a.day - b.day) > 0) {
    months -= sign;
  }
  const from = tsw$dateSum(a, 0, months, 0, 0, true);
  const days = tsw$dayOf(b) - tsw$dayOf(from);
  return largest === 0
    ? { ...tsw$NONE, years: idiv(months, 12), months: months % 12, days }
    : { ...tsw$NONE, months, days };
}

function tsw$gapSign(a: tsw$Gap): i64 {
  const all = [a.years, a.months, a.weeks, a.days, tsw$signOf(a.time)];
  const first = all.find((x) => x !== 0) ?? 0;
  return tsw$order(first, 0);
}

function tsw$timesGap(a: tsw$PlainDateTime, b: tsw$PlainDateTime, largest: i64): tsw$Gap {
  let time = tsw$span(0, b.ns - a.ns);
  let to = b.date;
  const sign = tsw$signOf(time);
  if (sign !== 0 && sign === tsw$datesOrder(a.date, b.date)) {
    to = tsw$numbered(tsw$dayOf(to) + sign);
    time = tsw$span(-sign, b.ns - a.ns);
  }
  const gap = tsw$datesGap(a.date, to, largest < 3 ? largest : 3);
  if (largest > 3) {
    return { ...tsw$NONE, time: tsw$sum(time, { days: gap.days, ns: 0 }) };
  }
  return { ...gap, time };
}

type tsw$Place = { readonly start: tsw$PlainDateTime; readonly zone: string | null };

function tsw$placed(date: tsw$PlainDate, from: tsw$Place): tsw$Instant {
  const ns = from.start.ns;
  return from.zone == null
    ? tsw$epoch({ date, ns })
    : tsw$placeOf(from.zone, tsw$datedTime(date, ns), "compatible");
}

type tsw$Nudge = {
  readonly gap: tsw$Gap;
  readonly to: tsw$Instant;
  readonly grew: boolean;
  readonly total: number;
};

function tsw$multiple(value: i64, by: i64): i64 {
  return value - (value % by);
}

function tsw$window(gap: tsw$Gap, unit: i64, value: i64): tsw$Gap {
  const { years, months, weeks } = gap;
  if (unit === 0) {
    return { ...tsw$NONE, years: value };
  }
  if (unit === 1) {
    return { ...tsw$NONE, years, months: value };
  }
  return unit === 2
    ? { ...tsw$NONE, years, months, weeks: value }
    : { ...tsw$NONE, years, months, weeks, days: value };
}

function tsw$unitCount(gap: tsw$Gap, start: tsw$PlainDate, unit: i64): i64 {
  if (unit === 0) {
    return gap.years;
  }
  if (unit === 1) {
    return gap.months;
  }
  if (unit === 3) {
    return gap.days;
  }
  const from = tsw$dateSum(start, gap.years, gap.months, 0, 0, true);
  tsw$dateSum(from, 0, 0, 0, gap.days, true);
  return gap.weeks + idiv(gap.days, 7);
}

function tsw$divided(count: i64, part: i64, whole: i64): number {
  let [bits, rest, scale] = [count, part, 1.0];
  while (rest !== 0 && bits < 18014398509481984) {
    rest *= 2;
    bits *= 2;
    scale *= 2.0;
    if (rest >= whole) {
      rest -= whole;
      bits += 1;
    }
  }
  return toF64(rest === 0 || bits % 2 !== 0 ? bits : bits + 1) / scale;
}

function tsw$portion(sign: i64, count: i64, a: tsw$Instant, b: tsw$Instant): number {
  const size = tsw$divided(count * sign, a.days * tsw$DAY + a.ns, b.days * tsw$DAY + b.ns);
  return sign < 0 ? -size : size;
}

function tsw$nudgedDate(sign: i64, gap: tsw$Gap, to: tsw$Instant, from: tsw$Place, how: tsw$How): tsw$Nudge {
  const step = how.by * sign;
  let low = tsw$multiple(tsw$unitCount(gap, from.start.date, how.smallest), how.by);
  let first = tsw$window(gap, how.smallest, low);
  let last = tsw$window(gap, how.smallest, low + step);
  let start = tsw$placed(tsw$moved(from.start.date, first), from);
  let end = tsw$placed(tsw$moved(from.start.date, last), from);
  const outside = tsw$orderOf(to, start) === -sign || tsw$orderOf(to, end) === sign;
  if (outside) {
    low += step;
    first = last;
    last = tsw$window(gap, how.smallest, low + step);
    start = end;
    end = tsw$placed(tsw$moved(from.start.date, last), from);
  }
  const past = tsw$length(tsw$minus(to, start));
  const whole = tsw$length(tsw$minus(end, start));
  const half = tsw$orderOf(tsw$sum(past, past), whole);
  const mode = tsw$modeOf(how.mode, sign < 0);
  const odd = idiv(low, how.by) % 2 !== 0;
  const full = tsw$orderOf(past, whole) === 0;
  const grows = full || (tsw$signOf(past) !== 0 && tsw$up(mode, half, odd));
  const total = how.by === 1 ? tsw$portion(sign, low, past, whole) : 0.0;
  return { gap: grows ? last : first, to: grows ? end : start, grew: outside || grows, total };
}

function tsw$nudgedZone(sign: i64, gap: tsw$Gap, from: tsw$Place, how: tsw$How): tsw$Nudge {
  const date = tsw$moved(from.start.date, gap);
  const start = tsw$placed(date, from);
  const end = tsw$placed(tsw$dateSum(date, 0, 0, 0, sign, true), from);
  const day = tsw$minus(end, start);
  const time = tsw$roundedSpan(gap.time, how.smallest, how.by, how.mode);
  const beyond = tsw$minus(time, day);
  if (tsw$signOf(beyond) === -sign) {
    return { gap: { ...gap, time }, to: tsw$sum(start, time), grew: false, total: 0.0 };
  }
  const rest = tsw$roundedSpan(beyond, how.smallest, how.by, how.mode);
  const more = { ...gap, days: gap.days + sign, time: rest };
  return { gap: more, to: tsw$sum(end, rest), grew: true, total: 0.0 };
}

function tsw$truncated(a: tsw$Instant): i64 {
  return a.days < 0 && a.ns > 0 ? a.days + 1 : a.days;
}

function tsw$nudgedTime(gap: tsw$Gap, to: tsw$Instant, how: tsw$How): tsw$Nudge {
  const time = tsw$sum(gap.time, { days: gap.days, ns: 0 });
  const made = tsw$roundedSpan(time, how.smallest, how.by, how.mode);
  const [before, after] = [tsw$truncated(time), tsw$truncated(made)];
  const grew = tsw$order(after, before) === tsw$signOf(time);
  const end = tsw$sum(to, tsw$minus(made, time));
  const next =
    how.largest < 4
      ? { ...gap, days: after, time: tsw$minus(made, { days: after, ns: 0 }) }
      : { ...gap, days: 0, time: made };
  return { gap: next, to: end, grew, total: 0.0 };
}

function tsw$bubbled(sign: i64, nudge: tsw$Nudge, from: tsw$Place, largest: i64, smallest: i64): tsw$Gap {
  let gap = nudge.gap;
  for (let unit = smallest - 1; unit >= largest; unit--) {
    if (unit === 2 && largest !== 2) {
      continue;
    }
    const count = unit === 0 ? gap.years : unit === 1 ? gap.months : gap.weeks;
    const next = tsw$window(gap, unit, count + sign);
    const end = tsw$placed(tsw$moved(from.start.date, next), from);
    if (tsw$orderOf(nudge.to, end) === -sign) {
      break;
    }
    gap = next;
  }
  return gap;
}

function tsw$nudged(gap: tsw$Gap, to: tsw$Instant, from: tsw$Place, how: tsw$How): tsw$Nudge {
  const sign = tsw$gapSign(gap) < 0 ? -1 : 1;
  if (how.smallest < 3 || (how.smallest === 3 && from.zone != null)) {
    return tsw$nudgedDate(sign, gap, to, from, how);
  }
  return from.zone == null ? tsw$nudgedTime(gap, to, how) : tsw$nudgedZone(sign, gap, from, how);
}

function tsw$settled(gap: tsw$Gap, to: tsw$Instant, from: tsw$Place, how: tsw$How): tsw$Gap {
  if (how.smallest === 9 && how.by === 1) {
    return gap;
  }
  const sign = tsw$gapSign(gap) < 0 ? -1 : 1;
  const nudge = tsw$nudged(gap, to, from, how);
  if (!nudge.grew || how.smallest === 2) {
    return nudge.gap;
  }
  return tsw$bubbled(sign, nudge, from, how.largest, how.smallest < 3 ? how.smallest : 3);
}

function tsw$plainGap(a: tsw$PlainDateTime, b: tsw$PlainDateTime, how: tsw$How): tsw$Gap {
  if (a.ns === b.ns && tsw$datesOrder(a.date, b.date) === 0) {
    return { ...tsw$NONE };
  }
  const gap = tsw$timesGap(a, b, how.largest);
  return tsw$settled(gap, tsw$epoch(b), { start: a, zone: null }, how);
}

function tsw$spanLeft(n: i64, size: i64): [i64, i64] {
  return [idiv(n, size), n % size];
}

function tsw$tall(count: i64, most: i64): i64 {
  return count > most ? tsw$wrong("the duration is too long for its largest unit") : count;
}

function tsw$lasting(gap: tsw$Gap, largest: i64): tsw$Duration {
  const time = tsw$length(gap.time);
  const sign = gap.time.days < 0 ? -1 : 1;
  const parts = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  const top = largest < 3 ? 3 : largest;
  const size = tsw$unitSize(top);
  const day = top === 3 ? 1 : idiv(tsw$DAY, size);
  let rest = time.ns;
  for (let unit = top; unit < 10; unit++) {
    const [count, left] = tsw$spanLeft(rest, tsw$unitSize(unit));
    const all = unit === top ? tsw$tall(time.days, idiv(9000000000000000000, day)) * day + count : count;
    parts[unit] = all * sign;
    rest = left;
  }
  return tsw$lengthOk({
    years: gap.years,
    months: gap.months,
    weeks: gap.weeks,
    days: gap.days + parts[3]!,
    hours: parts[4]!,
    minutes: parts[5]!,
    seconds: parts[6]!,
    milliseconds: parts[7]!,
    microseconds: parts[8]!,
    nanoseconds: parts[9]!,
  });
}

function tsw$reversed(d: tsw$Duration): tsw$Duration {
  return {
    years: -d.years,
    months: -d.months,
    weeks: -d.weeks,
    days: -d.days,
    hours: -d.hours,
    minutes: -d.minutes,
    seconds: -d.seconds,
    milliseconds: -d.milliseconds,
    microseconds: -d.microseconds,
    nanoseconds: -d.nanoseconds,
  };
}

function tsw$listed(d: tsw$Duration): i64[] {
  return [
    d.years,
    d.months,
    d.weeks,
    d.days,
    d.hours,
    d.minutes,
    d.seconds,
    d.milliseconds,
    d.microseconds,
    d.nanoseconds,
  ];
}

function tsw$signIn(d: tsw$Duration): i64 {
  const up =
    d.years > 0 || d.months > 0 || d.weeks > 0 || d.days > 0 || d.hours > 0 ||
    d.minutes > 0 || d.seconds > 0 || d.milliseconds > 0 || d.microseconds > 0 || d.nanoseconds > 0;
  return up ? 1 : tsw$below(d) ? -1 : 0;
}

function tsw$below(d: tsw$Duration): boolean {
  return (
    d.years < 0 || d.months < 0 || d.weeks < 0 || d.days < 0 || d.hours < 0 ||
    d.minutes < 0 || d.seconds < 0 || d.milliseconds < 0 || d.microseconds < 0 || d.nanoseconds < 0
  );
}

const tsw$STILL: tsw$Duration = {
  years: 0,
  months: 0,
  weeks: 0,
  days: 0,
  hours: 0,
  minutes: 0,
  seconds: 0,
  milliseconds: 0,
  microseconds: 0,
  nanoseconds: 0,
};

function tsw$timeIn(d: tsw$Duration): tsw$Instant {
  const small = d.milliseconds !== 0 || d.microseconds !== 0 || d.nanoseconds !== 0;
  if (!small && d.hours === 0 && d.minutes === 0 && d.seconds === 0) {
    return tsw$NONE.time;
  }
  const seconds = (d.hours % 24) * 3600 + (d.minutes % 1440) * 60 + (d.seconds % 86400);
  const ns =
    (seconds % 86400) * 1000000000 +
    (d.milliseconds % 86400000) * 1000000 +
    (d.microseconds % 86400000000) * 1000 +
    (d.nanoseconds % tsw$DAY);
  const days =
    idiv(d.hours, 24) +
    idiv(d.minutes, 1440) +
    idiv(d.seconds, 86400) +
    idiv(seconds, 86400) +
    idiv(d.milliseconds, 86400000) +
    idiv(d.microseconds, 86400000000) +
    idiv(d.nanoseconds, tsw$DAY);
  return tsw$span(days, ns);
}

function tsw$most(count: i64, most: i64, unit: i64): void {
  if (count > most || count < -most) {
    tsw$wrong(String(count) + " " + tsw$unitName(unit) + "s is out of range");
  }
}

function tsw$lengthOk(d: tsw$Duration): tsw$Duration {
  if (tsw$signIn(d) > 0 && tsw$below(d)) {
    tsw$wrong("the parts of a duration all go the same way, forward or back");
  }
  tsw$most(d.years, 4294967295, 0);
  tsw$most(d.months, 4294967295, 1);
  tsw$most(d.weeks, 4294967295, 2);
  tsw$most(d.days, 104249991374, 3);
  tsw$most(d.hours, 2501999792983, 4);
  tsw$most(d.minutes, 150119987579016, 5);
  tsw$most(d.seconds, 9007199254740991, 6);
  tsw$most(d.milliseconds, 9007199254740991999, 7);
  const time = tsw$timeIn(d);
  tsw$spanOk(tsw$span(time.days + d.days, time.ns));
  return d;
}

function tsw$spanOk(a: tsw$Instant): tsw$Instant {
  const all = tsw$length(a);
  if (all.days > 104249991374 || (all.days === 104249991374 && all.ns >= 27392000000000)) {
    tsw$wrong("the duration is out of range");
  }
  return a;
}

function tsw$gapOf(d: tsw$Duration): tsw$Gap {
  return {
    years: d.years,
    months: d.months,
    weeks: d.weeks,
    days: d.days,
    time: tsw$timeIn(d),
  };
}
