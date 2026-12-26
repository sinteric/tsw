function tsw$PlainDate$_out(d: tsw$PlainDate): i64 {
  return tsw$dayOf(d);
}

function tsw$PlainDate$_in(days: i64): tsw$PlainDate | null {
  try {
    return tsw$dateAt(days);
  } catch {
    return null;
  }
}

function tsw$PlainTime$_out(t: tsw$PlainTime): i64 {
  return t.ns;
}

function tsw$PlainTime$_in(ns: i64): tsw$PlainTime | null {
  return ns >= 0 && ns < tsw$DAY ? { ns } : null;
}

function tsw$PlainDateTime$_out(t: tsw$PlainDateTime): [i64, i64] {
  return [tsw$dayOf(t.date), t.ns];
}

function tsw$PlainDateTime$_in([days, ns]: [i64, i64]): tsw$PlainDateTime | null {
  try {
    return ns >= 0 && ns < tsw$DAY ? tsw$datedTime(tsw$dateAt(days), ns) : null;
  } catch {
    return null;
  }
}

function tsw$Instant$_out(at: tsw$Instant): [i64, i64] {
  return [at.days, at.ns];
}

function tsw$Instant$_in([days, ns]: [i64, i64]): tsw$Instant | null {
  try {
    return ns >= 0 && ns < tsw$DAY ? tsw$instantAt(days, ns) : null;
  } catch {
    return null;
  }
}

function tsw$ZonedDateTime$_out(z: tsw$ZonedDateTime): [string, i64, i64, i64] {
  return [z.timeZoneId, z.at.days, z.at.ns, z.offset];
}

function tsw$ZonedDateTime$_in([zone, days, ns, offset]: [string, i64, i64, i64]): tsw$ZonedDateTime | null {
  const at = tsw$Instant$_in([days, ns]);
  if (at === null || !tsw$isOffsetOf(zone, offset)) {
    return null;
  }
  try {
    return { timeZoneId: zone, at, there: tsw$local(at, offset), offset };
  } catch {
    return null;
  }
}

function tsw$isOffsetOf(zone: string, offset: i64): boolean {
  const code = tsw$code(zone, 0);
  if (code === 43 || code === 45) {
    return tsw$isZoneText(zone) && tsw$offsetText(offset * 1000000000, false) === zone;
  }
  return zone === "UTC" ? offset === 0 : tsw$isZone(zone) && offset > -86400 && offset < 86400;
}

function tsw$Duration$_out(d: tsw$Duration): [i64, i64, i64, i64, i64, i64, i64, i64, i64, i64] {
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

function tsw$Duration$_in(d: [i64, i64, i64, i64, i64, i64, i64, i64, i64, i64]): tsw$Duration | null {
  try {
    return tsw$lengthOk({
      years: d[0],
      months: d[1],
      weeks: d[2],
      days: d[3],
      hours: d[4],
      minutes: d[5],
      seconds: d[6],
      milliseconds: d[7],
      microseconds: d[8],
      nanoseconds: d[9],
    });
  } catch {
    return null;
  }
}

function tsw$PlainDateLike$_text(text: string): tsw$PlainDateLike {
  const { date } = tsw$readPlain(text);
  return { is: tsw$dated(date.year, date.month, date.day) };
}

function tsw$PlainDateLike$_fields(f: tsw$DateFields): tsw$PlainDateLike {
  return { is: tsw$dateFrom(f.year, f.month, f.day, true) };
}

function tsw$PlainDateLike$_PlainDate(is: tsw$PlainDate): tsw$PlainDateLike {
  return { is };
}

function tsw$PlainDateLike$_PlainDateTime(at: tsw$PlainDateTime): tsw$PlainDateLike {
  return { is: at.date };
}

function tsw$PlainDateLike$_ZonedDateTime(at: tsw$ZonedDateTime): tsw$PlainDateLike {
  return { is: at.there.date };
}

function tsw$PlainTimeLike$_text(text: string): tsw$PlainTimeLike {
  return { is: { ns: tsw$readClock(text) } };
}

function tsw$PlainTimeLike$_fields(f: tsw$TimeParts): tsw$PlainTimeLike {
  tsw$given(tsw$clockGiven(f), "{ hour: 9 }");
  return { is: { ns: tsw$clockWith(0, f, true) } };
}

function tsw$PlainTimeLike$_PlainTime(is: tsw$PlainTime): tsw$PlainTimeLike {
  return { is };
}

function tsw$PlainTimeLike$_PlainDateTime(at: tsw$PlainDateTime): tsw$PlainTimeLike {
  return { is: { ns: at.ns } };
}

function tsw$PlainTimeLike$_ZonedDateTime(at: tsw$ZonedDateTime): tsw$PlainTimeLike {
  return { is: { ns: at.there.ns } };
}

function tsw$PlainDateTimeLike$_text(text: string): tsw$PlainDateTimeLike {
  const { date, ns } = tsw$readPlain(text);
  return { is: tsw$datedTime(tsw$dated(date.year, date.month, date.day), ns ?? 0) };
}

function tsw$PlainDateTimeLike$_fields(f: tsw$DateTimeFields): tsw$PlainDateTimeLike {
  return { is: tsw$datedTime(tsw$dateFrom(f.year, f.month, f.day, true), tsw$clockWith(0, f, true)) };
}

function tsw$PlainDateTimeLike$_PlainDateTime(is: tsw$PlainDateTime): tsw$PlainDateTimeLike {
  return { is };
}

function tsw$PlainDateTimeLike$_PlainDate(date: tsw$PlainDate): tsw$PlainDateTimeLike {
  return { is: tsw$datedTime(date, 0) };
}

function tsw$PlainDateTimeLike$_ZonedDateTime(at: tsw$ZonedDateTime): tsw$PlainDateTimeLike {
  return { is: at.there };
}

function tsw$InstantLike$_text(text: string): tsw$InstantLike {
  const { date, ns, utc, offset } = tsw$read(text, true);
  if (ns == null || (offset == null && !utc)) {
    tsw$wrong(text + " is not an instant: end it with Z or an offset such as +09:00");
  }
  const at = tsw$span(tsw$dayOf(date), ns - (offset?.ns ?? 0));
  return { is: tsw$instantAt(at.days, at.ns) };
}

function tsw$InstantLike$_Instant(is: tsw$Instant): tsw$InstantLike {
  return { is };
}

function tsw$InstantLike$_ZonedDateTime(at: tsw$ZonedDateTime): tsw$InstantLike {
  return { is: at.at };
}

function tsw$zonedText(text: string, o: tsw$ZonedOptions | null): tsw$ZonedDateTime {
  const { date, ns, utc, offset, zone } = tsw$read(text, false);
  if (zone == null) {
    tsw$wrong(text + " names no time zone: end it with one such as [Asia/Seoul]");
  }
  const named = tsw$zoneNamed(zone);
  if (ns == null) {
    return tsw$zoned(tsw$dayStart(named, date), named);
  }
  const at = tsw$datedTime(tsw$dated(date.year, date.month, date.day), ns);
  if (utc) {
    const flat = tsw$epoch(at);
    return tsw$zoned(tsw$instantAt(flat.days, flat.ns), named);
  }
  const how = o?.disambiguation ?? "compatible";
  const made = offset == null
    ? tsw$placeOf(named, at, how)
    : tsw$atOffset(named, at, offset, o?.offset ?? "reject", how);
  return tsw$zoned(made, named);
}

function tsw$offsetNamed(text: string): tsw$Offset {
  const r = tsw$reader(text);
  const offset = tsw$offsetIn(r);
  if (offset == null || r.at < r.size) {
    tsw$wrong(text + " is not an offset such as +09:00");
  }
  return { ns: offset.ns, exact: true };
}

function tsw$zonedFields(f: tsw$ZonedFields, o: tsw$ZonedOptions | null): tsw$ZonedDateTime {
  const keep = o?.overflow !== "reject";
  const named = tsw$zoneGiven(f.timeZone);
  const at = tsw$datedTime(tsw$dateFrom(f.year, f.month, f.day, keep), tsw$clockWith(0, f, keep));
  const how = o?.disambiguation ?? "compatible";
  const made = f.offset == null
    ? tsw$placeOf(named, at, how)
    : tsw$atOffset(named, at, tsw$offsetNamed(f.offset), o?.offset ?? "reject", how);
  return tsw$zoned(made, named);
}

function tsw$ZonedDateTimeLike$_text(text: string): tsw$ZonedDateTimeLike {
  return { is: tsw$zonedText(text, null) };
}

function tsw$ZonedDateTimeLike$_fields(f: tsw$ZonedFields): tsw$ZonedDateTimeLike {
  return { is: tsw$zonedFields(f, null) };
}

function tsw$ZonedDateTimeLike$_ZonedDateTime(is: tsw$ZonedDateTime): tsw$ZonedDateTimeLike {
  return { is };
}

function tsw$DurationLike$_text(text: string): tsw$DurationLike {
  return { is: tsw$durationIn(text) };
}

function tsw$DurationLike$_fields(f: tsw$DurationParts): tsw$DurationLike {
  tsw$given(tsw$partsGiven(f), "{ days: 1 }");
  return { is: tsw$lastingWith(tsw$STILL, f) };
}

function tsw$DurationLike$_Duration(is: tsw$Duration): tsw$DurationLike {
  return { is };
}

function tsw$partsGiven(f: tsw$DurationParts): boolean {
  return (
    f.years != null ||
    f.months != null ||
    f.weeks != null ||
    f.days != null ||
    f.hours != null ||
    f.minutes != null ||
    f.seconds != null ||
    f.milliseconds != null ||
    f.microseconds != null ||
    f.nanoseconds != null
  );
}

function tsw$lastingWith(d: tsw$Duration, f: tsw$DurationParts): tsw$Duration {
  return tsw$lengthOk({
    years: f.years ?? d.years,
    months: f.months ?? d.months,
    weeks: f.weeks ?? d.weeks,
    days: f.days ?? d.days,
    hours: f.hours ?? d.hours,
    minutes: f.minutes ?? d.minutes,
    seconds: f.seconds ?? d.seconds,
    milliseconds: f.milliseconds ?? d.milliseconds,
    microseconds: f.microseconds ?? d.microseconds,
    nanoseconds: f.nanoseconds ?? d.nanoseconds,
  });
}

function tsw$RelativeLike$_text(text: string): tsw$RelativeLike {
  if (tsw$find(text, "[", 0) >= 0) {
    const { date, zone } = tsw$read(text, false);
    if (zone != null) {
      return { date, zoned: tsw$zonedText(text, null) };
    }
  }
  return { date: tsw$PlainDateLike$_text(text).is, zoned: null };
}

function tsw$RelativeLike$_fields(f: tsw$RelativeFields): tsw$RelativeLike {
  return { date: tsw$dateFrom(f.year, f.month, f.day, true), zoned: null };
}

function tsw$RelativeLike$_PlainDate(date: tsw$PlainDate): tsw$RelativeLike {
  return { date, zoned: null };
}

function tsw$RelativeLike$_PlainDateTime(at: tsw$PlainDateTime): tsw$RelativeLike {
  return { date: at.date, zoned: null };
}

function tsw$RelativeLike$_ZonedDateTime(zoned: tsw$ZonedDateTime): tsw$RelativeLike {
  return { date: zoned.there.date, zoned };
}

function tsw$weekday(d: tsw$PlainDate): i64 {
  const n = (tsw$dayOf(d) + 3) % 7;
  return n < 0 ? n + 8 : n + 1;
}

function tsw$week(d: tsw$PlainDate): [i64, i64] {
  const day = tsw$dayOf(d) - tsw$weekday(d) + 4;
  const { year } = tsw$numbered(day);
  return [year, idiv(day - tsw$dayNumber(year, 1, 1), 7) + 1];
}

function tsw$PlainDate$monthCode$of(at: tsw$PlainDate): string {
  return "M" + tsw$padded(at.month, 2);
}

function tsw$PlainDate$dayOfWeek$of(at: tsw$PlainDate): i64 {
  return tsw$weekday(at);
}

function tsw$PlainDate$dayOfYear$of(at: tsw$PlainDate): i64 {
  return tsw$dayOf(at) - tsw$dayNumber(at.year, 1, 1) + 1;
}

function tsw$PlainDate$weekOfYear$of(at: tsw$PlainDate): i64 {
  return tsw$week(at)[1];
}

function tsw$PlainDate$yearOfWeek$of(at: tsw$PlainDate): i64 {
  return tsw$week(at)[0];
}

function tsw$PlainDate$daysInWeek$of(at: tsw$PlainDate): i64 {
  return 7;
}

function tsw$PlainDate$monthsInYear$of(at: tsw$PlainDate): i64 {
  return 12;
}

function tsw$PlainDate$daysInMonth$of(at: tsw$PlainDate): i64 {
  return tsw$monthDays(at.year, at.month);
}

function tsw$PlainDate$daysInYear$of(at: tsw$PlainDate): i64 {
  return tsw$leap(at.year) ? 366 : 365;
}

function tsw$PlainDate$inLeapYear$of(at: tsw$PlainDate): boolean {
  return tsw$leap(at.year);
}

function tsw$PlainDateTime$year$of(at: tsw$PlainDateTime): i64 {
  return at.date.year;
}

function tsw$PlainDateTime$month$of(at: tsw$PlainDateTime): i64 {
  return at.date.month;
}

function tsw$PlainDateTime$day$of(at: tsw$PlainDateTime): i64 {
  return at.date.day;
}

function tsw$PlainDateTime$monthCode$of(at: tsw$PlainDateTime): string {
  return "M" + tsw$padded(at.date.month, 2);
}

function tsw$PlainDateTime$dayOfWeek$of(at: tsw$PlainDateTime): i64 {
  return tsw$weekday(at.date);
}

function tsw$PlainDateTime$dayOfYear$of(at: tsw$PlainDateTime): i64 {
  return tsw$dayOf(at.date) - tsw$dayNumber(at.date.year, 1, 1) + 1;
}

function tsw$PlainDateTime$weekOfYear$of(at: tsw$PlainDateTime): i64 {
  return tsw$week(at.date)[1];
}

function tsw$PlainDateTime$yearOfWeek$of(at: tsw$PlainDateTime): i64 {
  return tsw$week(at.date)[0];
}

function tsw$PlainDateTime$daysInWeek$of(at: tsw$PlainDateTime): i64 {
  return 7;
}

function tsw$PlainDateTime$monthsInYear$of(at: tsw$PlainDateTime): i64 {
  return 12;
}

function tsw$PlainDateTime$daysInMonth$of(at: tsw$PlainDateTime): i64 {
  return tsw$monthDays(at.date.year, at.date.month);
}

function tsw$PlainDateTime$daysInYear$of(at: tsw$PlainDateTime): i64 {
  return tsw$leap(at.date.year) ? 366 : 365;
}

function tsw$PlainDateTime$inLeapYear$of(at: tsw$PlainDateTime): boolean {
  return tsw$leap(at.date.year);
}

function tsw$ZonedDateTime$year$of(at: tsw$ZonedDateTime): i64 {
  return at.there.date.year;
}

function tsw$ZonedDateTime$month$of(at: tsw$ZonedDateTime): i64 {
  return at.there.date.month;
}

function tsw$ZonedDateTime$day$of(at: tsw$ZonedDateTime): i64 {
  return at.there.date.day;
}

function tsw$ZonedDateTime$monthCode$of(at: tsw$ZonedDateTime): string {
  return "M" + tsw$padded(at.there.date.month, 2);
}

function tsw$ZonedDateTime$dayOfWeek$of(at: tsw$ZonedDateTime): i64 {
  return tsw$weekday(at.there.date);
}

function tsw$ZonedDateTime$dayOfYear$of(at: tsw$ZonedDateTime): i64 {
  return tsw$dayOf(at.there.date) - tsw$dayNumber(at.there.date.year, 1, 1) + 1;
}

function tsw$ZonedDateTime$weekOfYear$of(at: tsw$ZonedDateTime): i64 {
  return tsw$week(at.there.date)[1];
}

function tsw$ZonedDateTime$yearOfWeek$of(at: tsw$ZonedDateTime): i64 {
  return tsw$week(at.there.date)[0];
}

function tsw$ZonedDateTime$daysInWeek$of(at: tsw$ZonedDateTime): i64 {
  return 7;
}

function tsw$ZonedDateTime$monthsInYear$of(at: tsw$ZonedDateTime): i64 {
  return 12;
}

function tsw$ZonedDateTime$daysInMonth$of(at: tsw$ZonedDateTime): i64 {
  return tsw$monthDays(at.there.date.year, at.there.date.month);
}

function tsw$ZonedDateTime$daysInYear$of(at: tsw$ZonedDateTime): i64 {
  return tsw$leap(at.there.date.year) ? 366 : 365;
}

function tsw$ZonedDateTime$inLeapYear$of(at: tsw$ZonedDateTime): boolean {
  return tsw$leap(at.there.date.year);
}

function tsw$PlainTime$hour$of(at: tsw$PlainTime): i64 {
  return tsw$clockPart(at.ns, 4);
}

function tsw$PlainTime$minute$of(at: tsw$PlainTime): i64 {
  return tsw$clockPart(at.ns, 5);
}

function tsw$PlainTime$second$of(at: tsw$PlainTime): i64 {
  return tsw$clockPart(at.ns, 6);
}

function tsw$PlainTime$millisecond$of(at: tsw$PlainTime): i64 {
  return tsw$clockPart(at.ns, 7);
}

function tsw$PlainTime$microsecond$of(at: tsw$PlainTime): i64 {
  return tsw$clockPart(at.ns, 8);
}

function tsw$PlainTime$nanosecond$of(at: tsw$PlainTime): i64 {
  return tsw$clockPart(at.ns, 9);
}

function tsw$PlainDateTime$hour$of(at: tsw$PlainDateTime): i64 {
  return tsw$clockPart(at.ns, 4);
}

function tsw$PlainDateTime$minute$of(at: tsw$PlainDateTime): i64 {
  return tsw$clockPart(at.ns, 5);
}

function tsw$PlainDateTime$second$of(at: tsw$PlainDateTime): i64 {
  return tsw$clockPart(at.ns, 6);
}

function tsw$PlainDateTime$millisecond$of(at: tsw$PlainDateTime): i64 {
  return tsw$clockPart(at.ns, 7);
}

function tsw$PlainDateTime$microsecond$of(at: tsw$PlainDateTime): i64 {
  return tsw$clockPart(at.ns, 8);
}

function tsw$PlainDateTime$nanosecond$of(at: tsw$PlainDateTime): i64 {
  return tsw$clockPart(at.ns, 9);
}

function tsw$ZonedDateTime$hour$of(at: tsw$ZonedDateTime): i64 {
  return tsw$clockPart(at.there.ns, 4);
}

function tsw$ZonedDateTime$minute$of(at: tsw$ZonedDateTime): i64 {
  return tsw$clockPart(at.there.ns, 5);
}

function tsw$ZonedDateTime$second$of(at: tsw$ZonedDateTime): i64 {
  return tsw$clockPart(at.there.ns, 6);
}

function tsw$ZonedDateTime$millisecond$of(at: tsw$ZonedDateTime): i64 {
  return tsw$clockPart(at.there.ns, 7);
}

function tsw$ZonedDateTime$microsecond$of(at: tsw$ZonedDateTime): i64 {
  return tsw$clockPart(at.there.ns, 8);
}

function tsw$ZonedDateTime$nanosecond$of(at: tsw$ZonedDateTime): i64 {
  return tsw$clockPart(at.there.ns, 9);
}

function tsw$PlainDate$_new(year: i64, month: i64, day: i64): tsw$PlainDate {
  return tsw$dateFrom(year, month, day, false);
}

function tsw$PlainDate$from$static(x: tsw$PlainDateLike, _options?: tsw$OverflowOptions): tsw$PlainDate {
  return x.is;
}

function tsw$PlainTime$from$static(x: tsw$PlainTimeLike, _options?: tsw$OverflowOptions): tsw$PlainTime {
  return x.is;
}

function tsw$PlainDateTime$from$static(x: tsw$PlainDateTimeLike, _options?: tsw$OverflowOptions): tsw$PlainDateTime {
  return x.is;
}

function tsw$Instant$from$static(x: tsw$InstantLike): tsw$Instant {
  return x.is;
}

function tsw$Duration$from$static(x: tsw$DurationLike): tsw$Duration {
  return x.is;
}

function tsw$PlainDate$from$fields(f: tsw$DateFields, options?: tsw$OverflowOptions): tsw$PlainDate {
  return tsw$dateFrom(f.year, f.month, f.day, options?.overflow !== "reject");
}

function tsw$PlainTime$from$fields(f: tsw$TimeParts, options?: tsw$OverflowOptions): tsw$PlainTime {
  tsw$given(tsw$clockGiven(f), "{ hour: 9 }");
  return { ns: tsw$clockWith(0, f, options?.overflow !== "reject") };
}

function tsw$PlainDateTime$from$fields(f: tsw$DateTimeFields, options?: tsw$OverflowOptions): tsw$PlainDateTime {
  const keep = options?.overflow !== "reject";
  return tsw$datedTime(tsw$dateFrom(f.year, f.month, f.day, keep), tsw$clockWith(0, f, keep));
}

function tsw$ZonedDateTime$from$fields(f: tsw$ZonedFields, options?: tsw$ZonedOptions): tsw$ZonedDateTime {
  return tsw$zonedFields(f, options ?? null);
}

function tsw$ZonedDateTime$from$word(text: string, options?: tsw$ZonedOptions): tsw$ZonedDateTime {
  return tsw$zonedText(text, options ?? null);
}

function tsw$ZonedDateTime$from$static(x: tsw$ZonedDateTimeLike, _options?: tsw$ZonedOptions): tsw$ZonedDateTime {
  return x.is;
}

function tsw$PlainDate$compare$static(a: tsw$PlainDateLike, b: tsw$PlainDateLike): i64 {
  return tsw$datesOrder(a.is, b.is);
}

function tsw$PlainDate$equals(at: tsw$PlainDate, other: tsw$PlainDateLike): boolean {
  return tsw$datesOrder(at, other.is) === 0;
}

function tsw$PlainTime$compare$static(a: tsw$PlainTimeLike, b: tsw$PlainTimeLike): i64 {
  return tsw$order(a.is.ns, b.is.ns);
}

function tsw$PlainTime$equals(at: tsw$PlainTime, other: tsw$PlainTimeLike): boolean {
  return tsw$order(at.ns, other.is.ns) === 0;
}

function tsw$PlainDateTime$compare$static(a: tsw$PlainDateTimeLike, b: tsw$PlainDateTimeLike): i64 {
  return tsw$orderOf(tsw$epoch(a.is), tsw$epoch(b.is));
}

function tsw$PlainDateTime$equals(at: tsw$PlainDateTime, other: tsw$PlainDateTimeLike): boolean {
  return tsw$orderOf(tsw$epoch(at), tsw$epoch(other.is)) === 0;
}

function tsw$Instant$compare$static(a: tsw$InstantLike, b: tsw$InstantLike): i64 {
  return tsw$orderOf(a.is, b.is);
}

function tsw$Instant$equals(at: tsw$Instant, other: tsw$InstantLike): boolean {
  return tsw$orderOf(at, other.is) === 0;
}

function tsw$ZonedDateTime$compare$static(a: tsw$ZonedDateTimeLike, b: tsw$ZonedDateTimeLike): i64 {
  return tsw$orderOf(a.is.at, b.is.at);
}

function tsw$ZonedDateTime$equals(at: tsw$ZonedDateTime, other: tsw$ZonedDateTimeLike): boolean {
  return tsw$orderOf(at.at, other.is.at) === 0 && at.timeZoneId === other.is.timeZoneId;
}

function tsw$PlainDate$with(at: tsw$PlainDate, f: tsw$DateParts, options?: tsw$OverflowOptions): tsw$PlainDate {
  tsw$given(f.year != null || f.month != null || f.day != null, "{ day: 1 }");
  const keep = options?.overflow !== "reject";
  return tsw$dateFrom(f.year ?? at.year, f.month ?? at.month, f.day ?? at.day, keep);
}

function tsw$PlainTime$with(at: tsw$PlainTime, f: tsw$TimeParts, options?: tsw$OverflowOptions): tsw$PlainTime {
  tsw$given(tsw$clockGiven(f), "{ hour: 9 }");
  return { ns: tsw$clockWith(at.ns, f, options?.overflow !== "reject") };
}

function tsw$timesGiven(f: tsw$DateTimeParts): boolean {
  return f.year != null || f.month != null || f.day != null || tsw$clockGiven(f);
}

function tsw$timesWith(at: tsw$PlainDateTime, f: tsw$DateTimeParts, keep: boolean): tsw$PlainDateTime {
  const { date, ns } = at;
  const day = tsw$dateFrom(f.year ?? date.year, f.month ?? date.month, f.day ?? date.day, keep);
  return tsw$datedTime(day, tsw$clockWith(ns, f, keep));
}

function tsw$PlainDateTime$with(at: tsw$PlainDateTime, f: tsw$DateTimeParts, options?: tsw$OverflowOptions): tsw$PlainDateTime {
  tsw$given(tsw$timesGiven(f), "{ hour: 9 }");
  return tsw$timesWith(at, f, options?.overflow !== "reject");
}

function tsw$ZonedDateTime$with(at: tsw$ZonedDateTime, f: tsw$ZonedParts, options?: tsw$ZonedOptions): tsw$ZonedDateTime {
  tsw$given(f.offset != null || tsw$timesGiven(f), "{ hour: 9 }");
  const there = tsw$timesWith(at.there, f, options?.overflow !== "reject");
  const offset = f.offset == null ? { ns: at.offset * 1000000000, exact: true } : tsw$offsetNamed(f.offset);
  const how = options?.disambiguation ?? "compatible";
  return tsw$zoned(tsw$atOffset(at.timeZoneId, there, offset, options?.offset ?? "prefer", how), at.timeZoneId);
}

function tsw$Duration$with(d: tsw$Duration, f: tsw$DurationParts): tsw$Duration {
  tsw$given(tsw$partsGiven(f), "{ days: 1 }");
  return tsw$lastingWith(d, f);
}

function tsw$addedDate(at: tsw$PlainDate, d: tsw$Duration, o: tsw$OverflowOptions | null): tsw$PlainDate {
  const days = d.days + tsw$truncated(tsw$timeIn(d));
  return tsw$dateSum(at, d.years, d.months, d.weeks, days, o?.overflow !== "reject");
}

function tsw$addedTime(at: tsw$PlainDateTime, d: tsw$Duration, o: tsw$OverflowOptions | null): tsw$PlainDateTime {
  const time = tsw$sum({ days: 0, ns: at.ns }, tsw$timeIn(d));
  const days = d.days + time.days;
  return tsw$datedTime(tsw$dateSum(at.date, d.years, d.months, d.weeks, days, o?.overflow !== "reject"), time.ns);
}

function tsw$addedInstant(at: tsw$Instant, time: tsw$Instant): tsw$Instant {
  const made = tsw$sum(at, time);
  return tsw$instantAt(made.days, made.ns);
}

function tsw$onlyTime(d: tsw$Duration): tsw$Instant {
  if (tsw$mainUnit(d) < 4) {
    tsw$wrong("an instant takes hours and smaller units: the length of a day depends on the time zone, so use a ZonedDateTime");
  }
  return tsw$timeIn(d);
}

function tsw$addedZoned(at: tsw$ZonedDateTime, d: tsw$Gap, keep: boolean): tsw$ZonedDateTime {
  if (d.years === 0 && d.months === 0 && d.weeks === 0 && d.days === 0) {
    return tsw$zoned(tsw$addedInstant(at.at, d.time), at.timeZoneId);
  }
  const date = tsw$dateSum(at.there.date, d.years, d.months, d.weeks, d.days, keep);
  const from = tsw$zonedAt(at.timeZoneId, tsw$datedTime(date, at.there.ns), "compatible");
  const still = d.time.days === 0 && d.time.ns === 0;
  return still ? from : tsw$zoned(tsw$addedInstant(from.at, d.time), at.timeZoneId);
}

function tsw$PlainDate$add(at: tsw$PlainDate, by: tsw$DurationLike, options?: tsw$OverflowOptions): tsw$PlainDate {
  return tsw$addedDate(at, by.is, options ?? null);
}

function tsw$PlainTime$add(at: tsw$PlainTime, by: tsw$DurationLike): tsw$PlainTime {
  return { ns: tsw$sum({ days: 0, ns: at.ns }, tsw$timeIn(by.is)).ns };
}

function tsw$PlainDateTime$add(at: tsw$PlainDateTime, by: tsw$DurationLike, options?: tsw$OverflowOptions): tsw$PlainDateTime {
  return tsw$addedTime(at, by.is, options ?? null);
}

function tsw$Instant$add(at: tsw$Instant, by: tsw$DurationLike): tsw$Instant {
  return tsw$addedInstant(at, tsw$onlyTime(by.is));
}

function tsw$ZonedDateTime$add(at: tsw$ZonedDateTime, by: tsw$DurationLike, options?: tsw$OverflowOptions): tsw$ZonedDateTime {
  return tsw$addedZoned(at, tsw$gapOf(by.is), options?.overflow !== "reject");
}

function tsw$Duration$add(d: tsw$Duration, by: tsw$DurationLike): tsw$Duration {
  return tsw$lengthened(d, by.is);
}

function tsw$PlainDate$subtract(at: tsw$PlainDate, by: tsw$DurationLike, options?: tsw$OverflowOptions): tsw$PlainDate {
  return tsw$addedDate(at, tsw$reversed(by.is), options ?? null);
}

function tsw$PlainTime$subtract(at: tsw$PlainTime, by: tsw$DurationLike): tsw$PlainTime {
  return { ns: tsw$sum({ days: 0, ns: at.ns }, tsw$timeIn(tsw$reversed(by.is))).ns };
}

function tsw$PlainDateTime$subtract(at: tsw$PlainDateTime, by: tsw$DurationLike, options?: tsw$OverflowOptions): tsw$PlainDateTime {
  return tsw$addedTime(at, tsw$reversed(by.is), options ?? null);
}

function tsw$Instant$subtract(at: tsw$Instant, by: tsw$DurationLike): tsw$Instant {
  return tsw$addedInstant(at, tsw$onlyTime(tsw$reversed(by.is)));
}

function tsw$ZonedDateTime$subtract(at: tsw$ZonedDateTime, by: tsw$DurationLike, options?: tsw$OverflowOptions): tsw$ZonedDateTime {
  return tsw$addedZoned(at, tsw$gapOf(tsw$reversed(by.is)), options?.overflow !== "reject");
}

function tsw$Duration$subtract(d: tsw$Duration, by: tsw$DurationLike): tsw$Duration {
  return tsw$lengthened(d, tsw$reversed(by.is));
}

function tsw$lengthened(a: tsw$Duration, b: tsw$Duration): tsw$Duration {
  const [first, second] = [tsw$mainUnit(a), tsw$mainUnit(b)];
  const largest = first < second ? first : second;
  if (largest < 3) {
    tsw$wrong("years, months and weeks have no fixed length: add them to a date instead");
  }
  const days: tsw$Instant = { days: a.days + b.days, ns: 0 };
  const time = tsw$sum(tsw$sum(tsw$timeIn(a), tsw$timeIn(b)), days);
  return tsw$lasting({ ...tsw$NONE, time }, largest);
}

function tsw$PlainDate$until(at: tsw$PlainDate, other: tsw$PlainDateLike, options?: tsw$DateSteps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 3 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, options?.roundingMode ?? "trunc", 3);
  return tsw$datesApart(at, other.is, how);
}

function tsw$PlainDate$since(at: tsw$PlainDate, other: tsw$PlainDateLike, options?: tsw$DateSteps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 3 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, tsw$opposite(options?.roundingMode ?? "trunc"), 3);
  return tsw$reversed(tsw$datesApart(at, other.is, how));
}

function tsw$PlainTime$until(at: tsw$PlainTime, other: tsw$PlainTimeLike, options?: tsw$TimeSteps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 9 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, options?.roundingMode ?? "trunc", 4);
  return tsw$timesApart(at, other.is, how);
}

function tsw$PlainTime$since(at: tsw$PlainTime, other: tsw$PlainTimeLike, options?: tsw$TimeSteps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 9 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, tsw$opposite(options?.roundingMode ?? "trunc"), 4);
  return tsw$reversed(tsw$timesApart(at, other.is, how));
}

function tsw$PlainDateTime$until(at: tsw$PlainDateTime, other: tsw$PlainDateTimeLike, options?: tsw$Steps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 9 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, options?.roundingMode ?? "trunc", 3);
  return tsw$plainApart(at, other.is, how);
}

function tsw$PlainDateTime$since(at: tsw$PlainDateTime, other: tsw$PlainDateTimeLike, options?: tsw$Steps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 9 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, tsw$opposite(options?.roundingMode ?? "trunc"), 3);
  return tsw$reversed(tsw$plainApart(at, other.is, how));
}

function tsw$Instant$until(at: tsw$Instant, other: tsw$InstantLike, options?: tsw$TimeSteps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 9 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, options?.roundingMode ?? "trunc", 6);
  return tsw$instantsApart(at, other.is, how);
}

function tsw$Instant$since(at: tsw$Instant, other: tsw$InstantLike, options?: tsw$TimeSteps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 9 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, tsw$opposite(options?.roundingMode ?? "trunc"), 6);
  return tsw$reversed(tsw$instantsApart(at, other.is, how));
}

function tsw$ZonedDateTime$until(at: tsw$ZonedDateTime, other: tsw$ZonedDateTimeLike, options?: tsw$Steps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 9 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, options?.roundingMode ?? "trunc", 4);
  return tsw$zonedApart(at, other.is, how);
}

function tsw$ZonedDateTime$since(at: tsw$ZonedDateTime, other: tsw$ZonedDateTimeLike, options?: tsw$Steps): tsw$Duration {
  const smallest = options?.smallestUnit;
  const least = smallest == null ? 9 : tsw$unitOf(smallest);
  const largest = tsw$largest(options?.largestUnit ?? null);
  const how = tsw$howFor(largest, least, options?.roundingIncrement ?? 1, tsw$opposite(options?.roundingMode ?? "trunc"), 4);
  return tsw$reversed(tsw$zonedApart(at, other.is, how));
}

function tsw$datesApart(a: tsw$PlainDate, b: tsw$PlainDate, how: tsw$How): tsw$Duration {
  if (tsw$datesOrder(a, b) === 0) {
    return tsw$STILL;
  }
  const gap = tsw$datesGap(a, b, how.largest);
  if (how.smallest === 3 && how.by === 1) {
    return tsw$lasting(gap, 3);
  }
  const from: tsw$Place = { start: { date: a, ns: 0 }, zone: null };
  return tsw$lasting(tsw$settled(gap, { days: tsw$dayOf(b), ns: 0 }, from, how), 3);
}

function tsw$timesApart(a: tsw$PlainTime, b: tsw$PlainTime, how: tsw$How): tsw$Duration {
  const time = tsw$roundedSpan(tsw$span(0, b.ns - a.ns), how.smallest, how.by, how.mode);
  return tsw$lasting({ ...tsw$NONE, time }, how.largest);
}

function tsw$plainApart(a: tsw$PlainDateTime, b: tsw$PlainDateTime, how: tsw$How): tsw$Duration {
  return tsw$lasting(tsw$plainGap(a, b, how), how.largest);
}

function tsw$instantsApart(a: tsw$Instant, b: tsw$Instant, how: tsw$How): tsw$Duration {
  const time = tsw$roundedSpan(tsw$minus(b, a), how.smallest, how.by, how.mode);
  return tsw$lasting({ ...tsw$NONE, time }, how.largest);
}

function tsw$zonesGap(a: tsw$ZonedDateTime, b: tsw$Instant, largest: i64): tsw$Gap {
  const zone = a.timeZoneId;
  const whole = tsw$minus(b, a.at);
  const from = a.there;
  const to = tsw$local(b, tsw$offsetAt(zone, b));
  if (tsw$datesOrder(from.date, to.date) === 0) {
    return { ...tsw$NONE, time: whole };
  }
  const sign = tsw$signOf(whole) < 0 ? -1 : 1;
  const end = tsw$dayOf(to.date);
  let back = tsw$order(to.ns, from.ns) === -sign ? 1 : 0;
  let date = tsw$numbered(end - back * sign);
  let time = tsw$minus(b, tsw$placeOf(zone, tsw$datedTime(date, from.ns), "compatible"));
  while (tsw$signOf(time) === -sign && back < 3) {
    back++;
    date = tsw$numbered(end - back * sign);
    time = tsw$minus(b, tsw$placeOf(zone, tsw$datedTime(date, from.ns), "compatible"));
  }
  return { ...tsw$datesGap(from.date, date, largest < 3 ? largest : 3), time };
}

function tsw$zonedGap(a: tsw$ZonedDateTime, b: tsw$Instant, how: tsw$How): tsw$Gap {
  if (how.largest > 3) {
    const time = tsw$roundedSpan(tsw$minus(b, a.at), how.smallest, how.by, how.mode);
    return { ...tsw$NONE, time };
  }
  if (tsw$orderOf(a.at, b) === 0) {
    return { ...tsw$NONE };
  }
  const gap = tsw$zonesGap(a, b, how.largest);
  return tsw$settled(gap, b, { start: a.there, zone: a.timeZoneId }, how);
}

function tsw$zonedApart(a: tsw$ZonedDateTime, b: tsw$ZonedDateTime, how: tsw$How): tsw$Duration {
  if (how.largest < 4 && a.timeZoneId !== b.timeZoneId) {
    tsw$wrong("days have different lengths in " + a.timeZoneId + " and " + b.timeZoneId + ": use one time zone, or hours");
  }
  return tsw$lasting(tsw$zonedGap(a, b.at, how), how.largest < 4 ? 4 : how.largest);
}

type tsw$RoundOptions = {
  readonly smallestUnit: tsw$TimeUnit;
  readonly roundingIncrement?: i64;
  readonly roundingMode?: tsw$RoundingMode;
};

type tsw$RoundDayOptions = {
  readonly smallestUnit: tsw$DayUnit;
  readonly roundingIncrement?: i64;
  readonly roundingMode?: tsw$RoundingMode;
};

function tsw$roundTime(ns: i64, o: tsw$RoundOptions): i64 {
  const unit = tsw$unitOf(o.smallestUnit);
  const by = tsw$stepOk(o.roundingIncrement ?? 1, unit, false);
  return tsw$nearest(0, ns, tsw$unitSize(unit) * by, tsw$modeOf(o.roundingMode ?? "halfExpand", false));
}

function tsw$PlainTime$round(at: tsw$PlainTime, o: tsw$RoundOptions): tsw$PlainTime {
  return { ns: tsw$roundTime(at.ns, o) % tsw$DAY };
}

function tsw$PlainTime$round$word(at: tsw$PlainTime, unit: tsw$TimeUnit): tsw$PlainTime {
  return tsw$PlainTime$round(at, { smallestUnit: unit });
}

function tsw$roundPlain(at: tsw$PlainDateTime, o: tsw$RoundDayOptions): tsw$PlainDateTime {
  const unit = tsw$unitOf(o.smallestUnit);
  const by = o.roundingIncrement ?? 1;
  const mode = tsw$modeOf(o.roundingMode ?? "halfExpand", false);
  if (unit === 3 ? by !== 1 : tsw$stepOk(by, unit, false) !== by) {
    tsw$wrong("days are rounded one by one");
  }
  const ns = tsw$nearest(0, at.ns, tsw$unitSize(unit) * by, mode);
  return ns < tsw$DAY
    ? tsw$datedTime(at.date, ns)
    : tsw$datedTime(tsw$dateAt(tsw$dayOf(at.date) + 1), 0);
}

function tsw$PlainDateTime$round(at: tsw$PlainDateTime, o: tsw$RoundDayOptions): tsw$PlainDateTime {
  return tsw$roundPlain(at, o);
}

function tsw$PlainDateTime$round$word(at: tsw$PlainDateTime, unit: tsw$DayUnit): tsw$PlainDateTime {
  return tsw$roundPlain(at, { smallestUnit: unit });
}

function tsw$Instant$round(at: tsw$Instant, o: tsw$RoundOptions): tsw$Instant {
  const unit = tsw$unitOf(o.smallestUnit);
  const size = tsw$unitSize(unit) * tsw$stepOk(o.roundingIncrement ?? 1, unit, true);
  const made = tsw$onto(at, size, o.roundingMode ?? "halfExpand");
  return tsw$instantAt(made.days, made.ns);
}

function tsw$Instant$round$word(at: tsw$Instant, unit: tsw$TimeUnit): tsw$Instant {
  return tsw$Instant$round(at, { smallestUnit: unit });
}

function tsw$ZonedDateTime$round(at: tsw$ZonedDateTime, o: tsw$RoundDayOptions): tsw$ZonedDateTime {
  const zone = at.timeZoneId;
  if (tsw$unitOf(o.smallestUnit) === 3) {
    if ((o.roundingIncrement ?? 1) !== 1) {
      tsw$wrong("days are rounded one by one");
    }
    const start = tsw$dayStart(zone, at.there.date);
    const end = tsw$dayStart(zone, tsw$dateAt(tsw$dayOf(at.there.date) + 1));
    const [past, day] = [tsw$minus(at.at, start), tsw$minus(end, start)];
    const mode = tsw$modeOf(o.roundingMode ?? "halfExpand", false);
    const up = tsw$signOf(past) !== 0 && tsw$up(mode, tsw$orderOf(tsw$sum(past, past), day), false);
    return tsw$zoned(up ? end : start, zone);
  }
  const offset = { ns: at.offset * 1000000000, exact: true };
  return tsw$zoned(tsw$atOffset(zone, tsw$roundPlain(at.there, o), offset, "prefer", "compatible"), zone);
}

function tsw$ZonedDateTime$round$word(at: tsw$ZonedDateTime, unit: tsw$DayUnit): tsw$ZonedDateTime {
  return tsw$ZonedDateTime$round(at, { smallestUnit: unit });
}

function tsw$PlainDate$toString(at: tsw$PlainDate): string {
  return tsw$dateText(at);
}

function tsw$PlainTime$toString(at: tsw$PlainTime, options?: tsw$TextOptions): string {
  const shown = tsw$shownBy(options ?? null);
  return tsw$clockText(tsw$onto({ days: 0, ns: at.ns }, shown.size, shown.mode).ns, shown.digits);
}

function tsw$PlainDateTime$toString(at: tsw$PlainDateTime, options?: tsw$TextOptions): string {
  const shown = tsw$shownBy(options ?? null);
  const made = tsw$onto(tsw$epoch(at), shown.size, shown.mode);
  return tsw$timeText(tsw$datedTime(tsw$dateAt(made.days), made.ns), shown.digits);
}

type tsw$InstantText = {
  readonly fractionalSecondDigits?: i64;
  readonly smallestUnit?: tsw$TextUnit;
  readonly roundingMode?: tsw$RoundingMode;
  readonly timeZone?: string;
};

function tsw$Instant$toString(at: tsw$Instant, options?: tsw$InstantText): string {
  const zone = options?.timeZone;
  const shown = tsw$shownBy(options ?? null);
  const moved = tsw$onto(at, shown.size, shown.mode);
  const made = tsw$instantAt(moved.days, moved.ns);
  if (zone == null) {
    return tsw$timeText(tsw$local(made, 0), shown.digits) + "Z";
  }
  const offset = tsw$offsetAt(tsw$zoneGiven(zone), made);
  return tsw$timeText(tsw$local(made, offset), shown.digits) + tsw$offsetText(offset * 1000000000, true);
}

type tsw$ZonedText = {
  readonly fractionalSecondDigits?: i64;
  readonly smallestUnit?: tsw$TextUnit;
  readonly roundingMode?: tsw$RoundingMode;
  readonly timeZoneName?: "auto" | "never" | "critical";
  readonly offset?: "auto" | "never";
};

function tsw$ZonedDateTime$toString(at: tsw$ZonedDateTime, options?: tsw$ZonedText): string {
  const shown = tsw$shownBy(options ?? null);
  const moved = tsw$onto(at.at, shown.size, shown.mode);
  const made = tsw$zoned(tsw$instantAt(moved.days, moved.ns), at.timeZoneId);
  const offset = options?.offset === "never" ? "" : tsw$offsetText(made.offset * 1000000000, true);
  const name = options?.timeZoneName ?? "auto";
  const zone = name === "never" ? "" : (name === "auto" ? "[" : "[!") + at.timeZoneId + "]";
  return tsw$timeText(made.there, shown.digits) + offset + zone;
}

type tsw$DurationText = {
  readonly fractionalSecondDigits?: i64;
  readonly smallestUnit?: tsw$SecondUnit;
  readonly roundingMode?: tsw$RoundingMode;
};

function tsw$Duration$toString(d: tsw$Duration, options?: tsw$DurationText): string {
  return tsw$durationText(d, options ?? null);
}

function tsw$PlainDate$toJSON(at: tsw$PlainDate): string {
  return tsw$PlainDate$toString(at);
}

function tsw$PlainTime$toJSON(at: tsw$PlainTime): string {
  return tsw$PlainTime$toString(at);
}

function tsw$PlainDateTime$toJSON(at: tsw$PlainDateTime): string {
  return tsw$PlainDateTime$toString(at);
}

function tsw$Instant$toJSON(at: tsw$Instant): string {
  return tsw$timeText(tsw$local(at, 0), -1) + "Z";
}

function tsw$ZonedDateTime$toJSON(at: tsw$ZonedDateTime): string {
  return `${tsw$timeText(at.there, -1)}${tsw$offsetText(at.offset * 1000000000, true)}[${at.timeZoneId}]`;
}

function tsw$Duration$toJSON(at: tsw$Duration): string {
  return tsw$Duration$toString(at);
}

function tsw$PlainDate$toPlainDateTime(at: tsw$PlainDate, time?: tsw$PlainTimeLike): tsw$PlainDateTime {
  return tsw$datedTime(at, time?.is.ns ?? 0);
}

type tsw$ZoneAndTime = { readonly timeZone: string; readonly plainTime?: tsw$PlainTimeLike };

function tsw$PlainDate$toZonedDateTime(at: tsw$PlainDate, o: tsw$ZoneAndTime): tsw$ZonedDateTime {
  const zone = tsw$zoneGiven(o.timeZone);
  const time = o.plainTime;
  if (time == null) {
    return tsw$zoned(tsw$dayStart(zone, at), zone);
  }
  return tsw$zonedAt(zone, tsw$datedTime(at, time.is.ns), "compatible");
}

function tsw$PlainDate$toZonedDateTime$word(at: tsw$PlainDate, zone: string): tsw$ZonedDateTime {
  const named = tsw$zoneGiven(zone);
  return tsw$zoned(tsw$dayStart(named, at), named);
}

function tsw$PlainTime$_new(
  hour: i64 = 0,
  minute: i64 = 0,
  second: i64 = 0,
  millisecond: i64 = 0,
  microsecond: i64 = 0,
  nanosecond: i64 = 0,
): tsw$PlainTime {
  return { ns: tsw$clock(hour, minute, second, millisecond, microsecond, nanosecond, false) };
}

function tsw$PlainDateTime$_new(
  year: i64,
  month: i64,
  day: i64,
  hour: i64 = 0,
  minute: i64 = 0,
  second: i64 = 0,
  millisecond: i64 = 0,
  microsecond: i64 = 0,
  nanosecond: i64 = 0,
): tsw$PlainDateTime {
  const ns = tsw$clock(hour, minute, second, millisecond, microsecond, nanosecond, false);
  return tsw$datedTime(tsw$dateFrom(year, month, day, false), ns);
}

function tsw$PlainDateTime$withPlainTime(at: tsw$PlainDateTime, time?: tsw$PlainTimeLike): tsw$PlainDateTime {
  return tsw$datedTime(at.date, time?.is.ns ?? 0);
}

function tsw$PlainDateTime$toPlainDate(at: tsw$PlainDateTime): tsw$PlainDate {
  return at.date;
}

function tsw$PlainDateTime$toPlainTime(at: tsw$PlainDateTime): tsw$PlainTime {
  return { ns: at.ns };
}

function tsw$PlainDateTime$toZonedDateTime(at: tsw$PlainDateTime, zone: string, options?: tsw$ZoneOptions): tsw$ZonedDateTime {
  const named = tsw$zoneGiven(zone);
  return tsw$zonedAt(named, at, options?.disambiguation ?? "compatible");
}

function tsw$atNs(ns: i64): tsw$Instant {
  return tsw$span(0, ns);
}

function tsw$Instant$_new(epochNanoseconds: i64): tsw$Instant {
  return tsw$atNs(epochNanoseconds);
}

function tsw$Instant$fromEpochNanoseconds$static(ns: i64): tsw$Instant {
  return tsw$atNs(ns);
}

function tsw$Instant$fromEpochMilliseconds$static(ms: i64): tsw$Instant {
  const days = tsw$floor(ms, 86400000);
  return tsw$instantAt(days, (ms - days * 86400000) * 1000000);
}

function tsw$epochNs(at: tsw$Instant): i64 {
  if (at.days > 106750 || at.days < -106750) {
    tsw$wrong("epochNanoseconds holds the years 1678 to 2262: use epochMilliseconds");
  }
  return at.days * tsw$DAY + at.ns;
}

function tsw$Instant$epochMilliseconds$of(at: tsw$Instant): i64 {
  return at.days * 86400000 + idiv(at.ns, 1000000);
}

function tsw$Instant$epochNanoseconds$of(at: tsw$Instant): i64 {
  return tsw$epochNs(at);
}

function tsw$ZonedDateTime$epochMilliseconds$of(at: tsw$ZonedDateTime): i64 {
  return at.at.days * 86400000 + idiv(at.at.ns, 1000000);
}

function tsw$ZonedDateTime$epochNanoseconds$of(at: tsw$ZonedDateTime): i64 {
  return tsw$epochNs(at.at);
}

function tsw$Instant$toZonedDateTimeISO(at: tsw$Instant, zone: string): tsw$ZonedDateTime {
  return tsw$zoned(at, tsw$zoneGiven(zone));
}

function tsw$ZonedDateTime$_new(epochNanoseconds: i64, zone: string): tsw$ZonedDateTime {
  return tsw$zoned(tsw$atNs(epochNanoseconds), tsw$zoneNamed(zone));
}

function tsw$ZonedDateTime$offset$of(at: tsw$ZonedDateTime): string {
  return tsw$offsetText(at.offset * 1000000000, false);
}

function tsw$ZonedDateTime$offsetNanoseconds$of(at: tsw$ZonedDateTime): i64 {
  return at.offset * 1000000000;
}

function tsw$ZonedDateTime$hoursInDay$of(at: tsw$ZonedDateTime): number {
  const { date } = at.there;
  const start = tsw$dayStart(at.timeZoneId, date);
  const day = tsw$minus(tsw$dayStart(at.timeZoneId, tsw$dateAt(tsw$dayOf(date) + 1)), start);
  return toF64(day.days * 86400 + idiv(day.ns, 1000000000)) / 3600;
}

function tsw$ZonedDateTime$startOfDay(at: tsw$ZonedDateTime): tsw$ZonedDateTime {
  return tsw$zoned(tsw$dayStart(at.timeZoneId, at.there.date), at.timeZoneId);
}

function tsw$ZonedDateTime$withTimeZone(at: tsw$ZonedDateTime, zone: string): tsw$ZonedDateTime {
  return tsw$zoned(at.at, tsw$zoneGiven(zone));
}

function tsw$ZonedDateTime$withPlainTime(at: tsw$ZonedDateTime, time?: tsw$PlainTimeLike): tsw$ZonedDateTime {
  const zone = at.timeZoneId;
  if (time == null) {
    return tsw$ZonedDateTime$startOfDay(at);
  }
  return tsw$zonedAt(zone, tsw$datedTime(at.there.date, time.is.ns), "compatible");
}

function tsw$ZonedDateTime$toInstant(at: tsw$ZonedDateTime): tsw$Instant {
  return at.at;
}

function tsw$ZonedDateTime$toPlainDate(at: tsw$ZonedDateTime): tsw$PlainDate {
  return at.there.date;
}

function tsw$ZonedDateTime$toPlainTime(at: tsw$ZonedDateTime): tsw$PlainTime {
  return { ns: at.there.ns };
}

function tsw$ZonedDateTime$toPlainDateTime(at: tsw$ZonedDateTime): tsw$PlainDateTime {
  return at.there;
}

function tsw$transition(at: tsw$ZonedDateTime, forward: boolean): tsw$ZonedDateTime | null {
  const zone = at.timeZoneId;
  const code = tsw$code(zone, 0);
  if (zone === "UTC" || code === 43 || code === 45) {
    return null;
  }
  const seconds = at.at.days * 86400 + idiv(at.at.ns, 1000000000);
  const found = tsw$shift(zone, forward || at.at.ns % 1000000000 === 0 ? seconds : seconds + 1, forward);
  if (found == null) {
    return null;
  }
  const days = tsw$floor(found, 86400);
  return tsw$zoned(tsw$instantAt(days, (found - days * 86400) * 1000000000), zone);
}

function tsw$ZonedDateTime$getTimeZoneTransition$word(at: tsw$ZonedDateTime, direction: "next" | "previous"): tsw$ZonedDateTime | null {
  return tsw$transition(at, direction === "next");
}

function tsw$ZonedDateTime$getTimeZoneTransition(at: tsw$ZonedDateTime, o: { readonly direction: "next" | "previous" }): tsw$ZonedDateTime | null {
  return tsw$transition(at, o.direction === "next");
}

function tsw$Now$timeZoneId$static(): string {
  return tsw$zoneGiven(tsw$zone());
}

function tsw$present(zone: string | null): tsw$ZonedDateTime {
  return tsw$zoned(tsw$atNs(tsw$now()), tsw$zoneGiven(zone ?? tsw$zone()));
}

function tsw$Now$instant$static(): tsw$Instant {
  return tsw$atNs(tsw$now());
}

function tsw$Now$zonedDateTimeISO$static(zone?: string): tsw$ZonedDateTime {
  return tsw$present(zone ?? null);
}

function tsw$Now$plainDateTimeISO$static(zone?: string): tsw$PlainDateTime {
  return tsw$present(zone ?? null).there;
}

function tsw$Now$plainDateISO$static(zone?: string): tsw$PlainDate {
  return tsw$present(zone ?? null).there.date;
}

function tsw$Now$plainTimeISO$static(zone?: string): tsw$PlainTime {
  return { ns: tsw$present(zone ?? null).there.ns };
}

function tsw$Duration$_new(
  years: i64 = 0,
  months: i64 = 0,
  weeks: i64 = 0,
  days: i64 = 0,
  hours: i64 = 0,
  minutes: i64 = 0,
  seconds: i64 = 0,
  milliseconds: i64 = 0,
  microseconds: i64 = 0,
  nanoseconds: i64 = 0,
): tsw$Duration {
  return tsw$lengthOk({
    years,
    months,
    weeks,
    days,
    hours,
    minutes,
    seconds,
    milliseconds,
    microseconds,
    nanoseconds,
  });
}

function tsw$Duration$sign$of(d: tsw$Duration): i64 {
  return tsw$signIn(d);
}

function tsw$Duration$blank$of(d: tsw$Duration): boolean {
  return tsw$signIn(d) === 0;
}

function tsw$Duration$negated(d: tsw$Duration): tsw$Duration {
  return tsw$reversed(d);
}

function tsw$Duration$abs(d: tsw$Duration): tsw$Duration {
  return tsw$signIn(d) < 0 ? tsw$reversed(d) : d;
}

type tsw$RelativeOptions = { readonly relativeTo?: tsw$RelativeLike };

function tsw$unfixed(): never {
  tsw$wrong("years, months and weeks have no fixed length: say from which date with relativeTo");
}

function tsw$inDays(d: tsw$Duration, from: tsw$RelativeLike | null): tsw$Instant {
  let days = d.days;
  if (tsw$mainUnit(d) < 3) {
    if (from == null) {
      tsw$unfixed();
    }
    days += tsw$dayOf(tsw$dateSum(from.date, d.years, d.months, d.weeks, 0, true)) - tsw$dayOf(from.date);
  }
  return tsw$spanOk(tsw$sum(tsw$timeIn(d), { days, ns: 0 }));
}

function tsw$Duration$compare$static(a: tsw$DurationLike, b: tsw$DurationLike, options?: tsw$RelativeOptions): i64 {
  const from = options?.relativeTo ?? null;
  const zoned = from?.zoned;
  const [one, two] = [tsw$listed(a.is), tsw$listed(b.is)];
  if (one.every((x, i) => x === two[i])) {
    return 0;
  }
  if (zoned != null && (tsw$mainUnit(a.is) < 4 || tsw$mainUnit(b.is) < 4)) {
    const first = tsw$addedZoned(zoned, tsw$gapOf(a.is), true);
    return tsw$orderOf(first.at, tsw$addedZoned(zoned, tsw$gapOf(b.is), true).at);
  }
  return tsw$orderOf(tsw$inDays(a.is, from), tsw$inDays(b.is, from));
}

type tsw$DurationRound = {
  readonly largestUnit?: "auto" | tsw$Unit;
  readonly smallestUnit?: tsw$Unit;
  readonly roundingIncrement?: i64;
  readonly roundingMode?: tsw$RoundingMode;
  readonly relativeTo?: tsw$RelativeLike;
};

function tsw$plainEnd(d: tsw$Duration, date: tsw$PlainDate): tsw$PlainDateTime {
  const time = tsw$timeIn(d);
  const to = tsw$dateSum(date, d.years, d.months, d.weeks, d.days + time.days, true);
  return { date: to, ns: time.ns };
}

function tsw$differ(a: tsw$PlainDateTime, b: tsw$PlainDateTime): boolean {
  if (a.ns === b.ns && tsw$datesOrder(a.date, b.date) === 0) {
    return false;
  }
  tsw$datedTime(a.date, a.ns);
  tsw$datedTime(b.date, b.ns);
  return true;
}

function tsw$roundLasting(d: tsw$Duration, o: tsw$DurationRound): tsw$Duration {
  const main = tsw$mainUnit(d);
  const [small, large] = [o.smallestUnit, tsw$largest(o.largestUnit ?? null)];
  if (small == null && o.largestUnit == null) {
    tsw$wrong("round takes a smallestUnit or a largestUnit");
  }
  const mode = o.roundingMode ?? "halfExpand";
  const how = tsw$howFor(large, small == null ? 9 : tsw$unitOf(small), o.roundingIncrement ?? 1, mode, main);
  if (how.by > 1 && how.largest !== how.smallest && how.smallest < 4) {
    tsw$wrong("a roundingIncrement of days or longer needs the same largestUnit");
  }
  const from = o.relativeTo;
  const zoned = from?.zoned;
  if (zoned != null) {
    const to = tsw$addedZoned(zoned, tsw$gapOf(d), true);
    return tsw$lasting(tsw$zonedGap(zoned, to.at, how), how.largest < 4 ? 4 : how.largest);
  }
  if (from != null) {
    const start: tsw$PlainDateTime = { date: from.date, ns: 0 };
    const end = tsw$plainEnd(d, from.date);
    const gap = tsw$differ(start, end) ? tsw$plainGap(start, end, how) : { ...tsw$NONE };
    return tsw$lasting(gap, how.largest);
  }
  if (main < 3 || how.largest < 3) {
    tsw$unfixed();
  }
  const time = tsw$roundedSpan(tsw$inDays(d, null), how.smallest, how.by, mode);
  return tsw$lasting({ ...tsw$NONE, time }, how.largest);
}

function tsw$Duration$round(d: tsw$Duration, o: tsw$DurationRound): tsw$Duration {
  return tsw$roundLasting(d, o);
}

function tsw$Duration$round$word(d: tsw$Duration, unit: tsw$Unit): tsw$Duration {
  return tsw$roundLasting(d, { smallestUnit: unit });
}

type tsw$TotalOptions = { readonly unit: tsw$Unit; readonly relativeTo?: tsw$RelativeLike };

function tsw$totalOf(a: tsw$Instant, unit: i64): number {
  const [size, all] = [tsw$unitSize(unit), tsw$length(a)];
  const count = all.days * idiv(tsw$DAY, size) + idiv(all.ns, size);
  const total = tsw$divided(count, all.ns % size, size);
  return a.days < 0 ? -total : total;
}

function tsw$allOf(d: tsw$Duration, unit: i64, from: tsw$RelativeLike | null): number {
  const how: tsw$How = { largest: unit, smallest: unit, by: 1, mode: "trunc" };
  const zoned = from?.zoned;
  if (zoned != null) {
    const to = tsw$addedZoned(zoned, tsw$gapOf(d), true).at;
    if (unit > 3) {
      return tsw$totalOf(tsw$minus(to, zoned.at), unit);
    }
    const gap = tsw$zonesGap(zoned, to, unit);
    return tsw$nudged(gap, to, { start: zoned.there, zone: zoned.timeZoneId }, how).total;
  }
  if (from != null) {
    const start: tsw$PlainDateTime = { date: from.date, ns: 0 };
    const end = tsw$plainEnd(d, from.date);
    const to = tsw$epoch(end);
    if (!tsw$differ(start, end) || unit > 2) {
      return tsw$totalOf(tsw$minus(to, tsw$epoch(start)), unit);
    }
    return tsw$nudged(tsw$timesGap(start, end, unit), to, { start, zone: null }, how).total;
  }
  if (unit < 3) {
    tsw$unfixed();
  }
  return tsw$totalOf(tsw$inDays(d, null), unit);
}

function tsw$Duration$total(d: tsw$Duration, o: tsw$TotalOptions): number {
  return tsw$allOf(d, tsw$unitOf(o.unit), o.relativeTo ?? null);
}

function tsw$Duration$total$word(d: tsw$Duration, unit: tsw$Unit): number {
  return tsw$allOf(d, tsw$unitOf(unit), null);
}
