type tsw$Reader = { readonly text: string; readonly size: i64; at: i64 };

function tsw$reader(text: string): tsw$Reader {
  return { text, size: tsw$bytes(text), at: 0 };
}

function tsw$seen(r: tsw$Reader): i64 {
  return r.at < r.size ? tsw$code(r.text, r.at) : -1;
}

function tsw$takes(r: tsw$Reader, code: i64): boolean {
  if (tsw$seen(r) !== code) {
    return false;
  }
  r.at++;
  return true;
}

function tsw$figures(r: tsw$Reader, count: i64): i64 {
  if (r.at + count > r.size) {
    return -1;
  }
  let value = 0;
  for (let i = 0; i < count; i++) {
    const code = tsw$code(r.text, r.at + i);
    if (code < 48 || code > 57) {
      return -1;
    }
    value = value * 10 + code - 48;
  }
  r.at += count;
  return value;
}

function tsw$fractionIn(r: tsw$Reader): i64 {
  if (!tsw$takes(r, 46) && !tsw$takes(r, 44)) {
    return 0;
  }
  const from = r.at;
  let value = 0;
  let code = tsw$seen(r);
  while (code >= 48 && code <= 57 && r.at - from < 9) {
    value = value * 10 + code - 48;
    r.at++;
    code = tsw$seen(r);
  }
  const count = r.at - from;
  if (count === 0) {
    return -1;
  }
  for (let i = count; i < 9; i++) {
    value *= 10;
  }
  return value;
}

type tsw$Clock = { readonly hour: i64; readonly ns: i64; readonly dashed: boolean };

function tsw$clockIn(r: tsw$Reader): tsw$Clock | null {
  const from = r.at;
  const hour = tsw$figures(r, 2);
  if (hour < 0 || hour > 23) {
    r.at = from;
    return null;
  }
  const none = { hour, ns: hour * 3600000000000, dashed: false };
  const after = r.at;
  const dashed = tsw$takes(r, 58);
  const minute = tsw$figures(r, 2);
  if (minute < 0 || minute > 59) {
    r.at = after;
    return dashed ? null : none;
  }
  const minutes = { hour, ns: none.ns + minute * 60000000000, dashed };
  const more = r.at;
  if (dashed && !tsw$takes(r, 58)) {
    return minutes;
  }
  const second = tsw$figures(r, 2);
  if (second < 0 || second > 60) {
    r.at = more;
    return dashed ? null : minutes;
  }
  const part = tsw$fractionIn(r);
  if (part < 0) {
    return null;
  }
  return { hour, ns: minutes.ns + (second > 59 ? 59 : second) * 1000000000 + part, dashed };
}

function tsw$dateIn(r: tsw$Reader): tsw$PlainDate | null {
  const below = tsw$takes(r, 45);
  const long = below || tsw$takes(r, 43);
  const year = tsw$figures(r, long ? 6 : 4);
  if (year < 0 || (below && year === 0)) {
    return null;
  }
  const dashed = tsw$takes(r, 45);
  const month = tsw$figures(r, 2);
  if (month < 1 || month > 12 || (dashed && !tsw$takes(r, 45))) {
    return null;
  }
  const day = tsw$figures(r, 2);
  const signed = below ? -year : year;
  return day < 1 || day > tsw$monthDays(signed, month) ? null : { year: signed, month, day };
}

type tsw$Offset = { readonly ns: i64; readonly exact: boolean };

function tsw$offsetIn(r: tsw$Reader): tsw$Offset | null {
  const below = tsw$takes(r, 45);
  if (!below && !tsw$takes(r, 43)) {
    return null;
  }
  const from = r.at;
  const clock = tsw$clockIn(r);
  if (clock == null) {
    return null;
  }
  return { ns: below ? -clock.ns : clock.ns, exact: r.at - from > 5 || (r.at - from > 4 && !clock.dashed) };
}

type tsw$Read = {
  readonly date: tsw$PlainDate;
  readonly ns: i64 | null;
  readonly utc: boolean;
  readonly offset: tsw$Offset | null;
  readonly zone: string | null;
};

function tsw$annotated(r: tsw$Reader): string | null {
  const from = r.at;
  let code = tsw$seen(r);
  while (code !== 93 && code >= 0) {
    r.at++;
    code = tsw$seen(r);
  }
  const text = tsw$cut(r.text, from, r.at);
  return tsw$takes(r, 93) ? text : null;
}

function tsw$isZone(text: string): boolean {
  const r = tsw$reader(text);
  let code = tsw$seen(r);
  let fresh = true;
  while (code >= 0) {
    const letter = (code >= 65 && code <= 90) || (code >= 97 && code <= 122) || code === 95 || code === 46;
    const later = (code >= 48 && code <= 57) || code === 43 || code === 45;
    if (code === 47 ? fresh : !letter && (fresh || !later)) {
      return false;
    }
    fresh = code === 47;
    r.at++;
    code = tsw$seen(r);
  }
  return !fresh;
}

function tsw$isZoneText(text: string): boolean {
  const r = tsw$reader(text);
  const code = tsw$seen(r);
  if (code !== 43 && code !== 45) {
    return tsw$isZone(text);
  }
  const offset = tsw$offsetIn(r);
  return offset != null && !offset.exact && r.at === r.size;
}

function tsw$tail(r: tsw$Reader, any: boolean): string | null {
  let zone: string | null = null;
  let first = true;
  let calendars = 0;
  let strict = false;
  while (tsw$takes(r, 91)) {
    const must = tsw$takes(r, 33);
    const text = tsw$annotated(r);
    if (text == null) {
      tsw$unread(r.text);
    }
    const at = tsw$find(text, "=", 0);
    if (at < 0) {
      if (!first || !tsw$isZoneText(text)) {
        tsw$unread(r.text);
      }
      zone = text;
    } else {
      const known = tsw$holds(text, "u-ca=", 0);
      calendars += known ? 1 : 0;
      strict = strict || (known && must);
      const iso = any || text.toLowerCase() === "u-ca=iso8601";
      if ((must && !known) || (known && calendars === 1 && !iso) || (strict && calendars > 1)) {
        tsw$unread(r.text);
      }
    }
    first = false;
  }
  if (r.at < r.size) {
    tsw$unread(r.text);
  }
  return zone;
}

function tsw$unread(text: string): never {
  tsw$wrong("cannot read " + text + " as a date or time");
}

function tsw$read(text: string, any: boolean): tsw$Read {
  const r = tsw$reader(text);
  const date = tsw$dateIn(r);
  if (date == null) {
    tsw$unread(text);
  }
  const timed = tsw$takes(r, 84) || tsw$takes(r, 116) || tsw$takes(r, 32);
  if (!timed) {
    return { date, ns: null, utc: false, offset: null, zone: tsw$tail(r, any) };
  }
  const clock = tsw$clockIn(r);
  if (clock == null) {
    tsw$unread(text);
  }
  const utc = tsw$takes(r, 90) || tsw$takes(r, 122);
  const offset = utc ? null : tsw$offsetIn(r);
  return { date, ns: clock.ns, utc, offset, zone: tsw$tail(r, any) };
}

function tsw$readPlain(text: string): tsw$Read {
  const read = tsw$read(text, false);
  if (read.utc) {
    tsw$wrong(text + " is an instant: read it with Temporal.Instant.from");
  }
  return read;
}

function tsw$looksDated(text: string): boolean {
  const r = tsw$reader(text);
  const year = tsw$figures(r, 4);
  if (year >= 0) {
    tsw$takes(r, 45);
    const month = tsw$figures(r, 2);
    const next = tsw$seen(r);
    if (month >= 1 && month <= 12 && (next < 0 || next === 91)) {
      return true;
    }
  }
  r.at = 0;
  const month = tsw$figures(r, 2);
  tsw$takes(r, 45);
  const day = tsw$figures(r, 2);
  const next = tsw$seen(r);
  const right = month >= 1 && month <= 12 && day >= 1 && day <= tsw$monthDays(4, month);
  return right && (next < 0 || next === 91);
}

function tsw$readClock(text: string): i64 {
  const r = tsw$reader(text);
  const marked = tsw$takes(r, 84) || tsw$takes(r, 116);
  const clock = tsw$clockIn(r);
  const next = tsw$seen(r);
  if (clock != null && (next < 0 || next === 91 || next === 43 || next === 45) && (marked || !tsw$looksDated(text))) {
    if (next === 43 || next === 45) {
      if (tsw$offsetIn(r) == null) {
        return tsw$readLong(text);
      }
    }
    const after = tsw$seen(r);
    if (after < 0 || after === 91) {
      tsw$tail(r, false);
      return clock.ns;
    }
  }
  return marked ? tsw$unread(text) : tsw$readLong(text);
}

function tsw$readLong(text: string): i64 {
  return tsw$readPlain(text).ns ?? tsw$unread(text);
}

function tsw$durationIn(text: string): tsw$Duration {
  const r = tsw$reader(text);
  const below = tsw$takes(r, 45);
  if (!below) {
    tsw$takes(r, 43);
  }
  const counts = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  if (!tsw$takes(r, 80) && !tsw$takes(r, 112)) {
    tsw$unread(text);
  }
  let timed = false;
  let last = -1;
  let split = false;
  while (r.at < r.size) {
    if (!timed && (tsw$takes(r, 84) || tsw$takes(r, 116))) {
      timed = true;
      last = 3;
    }
    const from = r.at;
    let value = 0;
    let digit = tsw$figures(r, 1);
    while (digit >= 0) {
      if (value > 900000000000000000) {
        tsw$wrong("the duration " + text + " is out of range");
      }
      value = value * 10 + digit;
      digit = tsw$figures(r, 1);
    }
    const some = r.at > from;
    const point = tsw$seen(r);
    const part = tsw$fractionIn(r);
    const parted = point === 46 || point === 44;
    const mark = tsw$seen(r) % 32;
    r.at++;
    const unit = tsw$marked(mark, timed);
    if (!some || split || part < 0 || unit <= last || (parted && !timed) || tsw$code(text, r.at - 1) < 65) {
      tsw$unread(text);
    }
    counts[unit] = value;
    last = unit;
    split = parted;
    if (parted) {
      tsw$spread(counts, unit, part);
    }
  }
  if (last < 0 || (timed && last === 3)) {
    tsw$unread(text);
  }
  return tsw$lasted(counts, below ? -1 : 1);
}

function tsw$marked(mark: i64, timed: boolean): i64 {
  if (timed) {
    return mark === 8 ? 4 : mark === 13 ? 5 : mark === 19 ? 6 : -1;
  }
  return mark === 25 ? 0 : mark === 13 ? 1 : mark === 23 ? 2 : mark === 4 ? 3 : -1;
}

function tsw$spread(counts: i64[], unit: i64, part: i64): void {
  let rest = part * (unit === 4 ? 3600 : unit === 5 ? 60 : 1);
  for (let next = unit + 1; next < 10; next++) {
    const size = tsw$unitSize(next);
    counts[next] = idiv(rest, size);
    rest = rest % size;
  }
}

function tsw$lasted(counts: readonly i64[], sign: i64): tsw$Duration {
  return tsw$lengthOk({
    years: (counts[0] ?? 0) * sign,
    months: (counts[1] ?? 0) * sign,
    weeks: (counts[2] ?? 0) * sign,
    days: (counts[3] ?? 0) * sign,
    hours: (counts[4] ?? 0) * sign,
    minutes: (counts[5] ?? 0) * sign,
    seconds: (counts[6] ?? 0) * sign,
    milliseconds: (counts[7] ?? 0) * sign,
    microseconds: (counts[8] ?? 0) * sign,
    nanoseconds: (counts[9] ?? 0) * sign,
  });
}

function tsw$padded(value: i64, size: i64): string {
  return String(value).padStart(size, "0");
}

function tsw$dateText(d: tsw$PlainDate): string {
  const { year } = d;
  const long = year < 0 || year > 9999;
  const sign = !long ? "" : year < 0 ? "-" : "+";
  const digits = tsw$padded(year < 0 ? -year : year, long ? 6 : 4);
  return sign + digits + "-" + tsw$padded(d.month, 2) + "-" + tsw$padded(d.day, 2);
}

function tsw$fractionText(part: i64, digits: i64): string {
  if (digits === 0 || (digits < 0 && part === 0)) {
    return "";
  }
  const all = tsw$padded(part, 9);
  let size = digits < 0 ? 9 : digits;
  while (digits < 0 && tsw$code(all, size - 1) === 48) {
    size--;
  }
  return "." + tsw$cut(all, 0, size);
}

function tsw$clockText(ns: i64, digits: i64): string {
  const minutes = idiv(ns, 60000000000);
  const text = tsw$padded(idiv(minutes, 60), 2) + ":" + tsw$padded(minutes % 60, 2);
  if (digits === -2) {
    return text;
  }
  const seconds = idiv(ns, 1000000000) % 60;
  return text + ":" + tsw$padded(seconds, 2) + tsw$fractionText(ns % 1000000000, digits);
}

type tsw$TextOptions = {
  readonly fractionalSecondDigits?: i64;
  readonly smallestUnit?: tsw$TextUnit;
  readonly roundingMode?: tsw$RoundingMode;
};

type tsw$Shown = { readonly size: i64; readonly digits: i64; readonly mode: tsw$RoundingMode };

function tsw$shownBy(o: Readonly<tsw$TextOptions> | null): tsw$Shown {
  const mode = o?.roundingMode ?? "trunc";
  const unit = o?.smallestUnit;
  if (unit != null) {
    const at = tsw$unitOf(unit);
    return { size: tsw$unitSize(at), digits: (at - 6) * 3 + (at === 5 ? 1 : 0), mode };
  }
  const digits = o?.fractionalSecondDigits;
  if (digits == null) {
    return { size: 1, digits: -1, mode };
  }
  if (digits < 0 || digits > 9) {
    tsw$wrong("fractionalSecondDigits is from 0 to 9, not " + String(digits));
  }
  let size = 1;
  for (let i = digits; i < 9; i++) {
    size *= 10;
  }
  return { size, digits, mode };
}

function tsw$onto(at: tsw$Instant, size: i64, mode: tsw$RoundingMode): tsw$Instant {
  return tsw$span(at.days, tsw$nearest(at.days, at.ns, size, tsw$modeOf(mode, false)));
}

function tsw$timeText(t: tsw$PlainDateTime, digits: i64): string {
  return tsw$dateText(t.date) + "T" + tsw$clockText(t.ns, digits);
}

function tsw$offsetText(ns: i64, whole: boolean): string {
  const size = ns < 0 ? -ns : ns;
  const sign = ns < 0 ? "-" : "+";
  if (whole) {
    return sign + tsw$clockText(idiv(size + 30000000000, 60000000000) * 60000000000, -2);
  }
  return sign + tsw$clockText(size, size % 60000000000 === 0 ? -2 : -1);
}

function tsw$durationText(d: tsw$Duration, o: Readonly<tsw$TextOptions> | null): string {
  const shown = tsw$shownBy(o);
  const list = tsw$listed(tsw$shortened(d, shown));
  const sign = tsw$signIn(d);
  const at = (unit: i64): i64 => (list[unit] ?? 0) * (sign < 0 ? -1 : 1);
  let dates = "";
  for (let unit = 0; unit < 4; unit++) {
    dates += at(unit) === 0 ? "" : String(at(unit)) + (["Y", "M", "W", "D"][unit] ?? "");
  }
  let times = "";
  times += at(4) === 0 ? "" : String(at(4)) + "H";
  times += at(5) === 0 ? "" : String(at(5)) + "M";
  const small = tsw$timeIn({
    ...tsw$STILL,
    seconds: at(6),
    milliseconds: at(7),
    microseconds: at(8),
    nanoseconds: at(9),
  });
  const zero = list.every((x, unit) => x === 0 || unit > 5);
  if (tsw$signOf(small) !== 0 || zero || shown.digits >= 0) {
    const seconds = small.days * 86400 + idiv(small.ns, 1000000000);
    times += String(seconds) + tsw$fractionText(small.ns % 1000000000, shown.digits) + "S";
  }
  const all = tsw$signIn(tsw$shortened(d, shown));
  return (all < 0 ? "-P" : "P") + dates + (times === "" ? "" : "T" + times);
}

function tsw$shortened(d: tsw$Duration, shown: tsw$Shown): tsw$Duration {
  if (shown.size === 1) {
    return d;
  }
  const time = tsw$timeIn(d);
  const size = tsw$length(time);
  const mode = tsw$modeOf(shown.mode, time.days < 0);
  const made = tsw$span(size.days, tsw$nearest(size.days, size.ns, shown.size, mode));
  const largest = tsw$mainUnit(d);
  const gap = { ...tsw$gapOf(d), time: time.days < 0 ? tsw$turned(made) : made };
  return tsw$lasting(gap, largest < 6 ? largest : 6);
}

function tsw$mainUnit(d: tsw$Duration): i64 {
  const at = tsw$listed(d).findIndex((x) => x !== 0);
  return at < 0 ? 9 : at;
}

function tsw$zoneNamed(name: string): string {
  const r = tsw$reader(name);
  const code = tsw$seen(r);
  if (code === 43 || code === 45) {
    const offset = tsw$offsetIn(r);
    if (offset == null || offset.exact || r.at < r.size) {
      tsw$wrong(name + " is not a time zone");
    }
    return tsw$offsetText(offset.ns, false);
  }
  if (name.toUpperCase() === "UTC") {
    return "UTC";
  }
  const known = tsw$isZone(name) ? tsw$zoneName(name) : null;
  return known ?? tsw$wrong(name + " is not a time zone the host knows");
}

function tsw$zoneGiven(name: string): string {
  const code = tsw$code(name, 0);
  const signed = code === 43 || code === 45;
  if (signed ? name.length < 11 : code < 48 || code > 57) {
    return tsw$zoneNamed(name);
  }
  const read = tsw$read(name, false);
  if (read.zone != null) {
    return tsw$zoneNamed(read.zone);
  }
  if (read.utc) {
    return "UTC";
  }
  if (read.offset == null || read.offset.exact) {
    tsw$wrong(name + " is not a time zone");
  }
  return tsw$offsetText(read.offset.ns, false);
}

function tsw$offsetAt(zone: string, at: tsw$Instant): i64 {
  if (zone === "UTC") {
    return 0;
  }
  const code = tsw$code(zone, 0);
  if (code === 43 || code === 45) {
    const read = tsw$offsetIn(tsw$reader(zone));
    return read == null ? 0 : idiv(read.ns, 1000000000);
  }
  const seconds = at.days * 86400 + idiv(at.ns, 1000000000);
  return tsw$offset(zone, seconds);
}

function tsw$later(at: tsw$Instant, seconds: i64): tsw$Instant {
  return tsw$span(at.days, at.ns + seconds * 1000000000);
}

function tsw$sides(zone: string, at: tsw$PlainDateTime): [i64, i64] {
  const flat = tsw$epoch(at);
  return [
    tsw$offsetAt(zone, { days: flat.days - 1, ns: flat.ns }),
    tsw$offsetAt(zone, { days: flat.days + 1, ns: flat.ns }),
  ];
}

function tsw$possible(zone: string, at: tsw$PlainDateTime): tsw$Instant[] {
  const flat = tsw$epoch(at);
  const [before, after] = tsw$sides(zone, at);
  const first = tsw$later(flat, -before);
  if (before === after) {
    return [first];
  }
  const out: tsw$Instant[] = [];
  if (tsw$offsetAt(zone, first) === before) {
    out.push(first);
  }
  const second = tsw$later(flat, -after);
  if (tsw$offsetAt(zone, second) === after) {
    out.push(second);
  }
  return out;
}

function tsw$placeOf(zone: string, at: tsw$PlainDateTime, how: tsw$Disambiguation): tsw$Instant {
  return tsw$oneOf(zone, at, tsw$possible(zone, at), how);
}

function tsw$oneOf(
  zone: string,
  at: tsw$PlainDateTime,
  all: tsw$Instant[],
  how: tsw$Disambiguation,
): tsw$Instant {
  const [first, second] = [all[0], all[1]];
  if (first != null && (second == null || how === "compatible" || how === "earlier")) {
    return tsw$instantAt(first.days, first.ns);
  }
  if (how === "reject") {
    tsw$wrong(tsw$timeText(at, -1) + (first == null ? " does not happen in " : " happens twice in ") + zone);
  }
  if (second != null) {
    return tsw$instantAt(second.days, second.ns);
  }
  const [before, after] = tsw$sides(zone, at);
  const made = tsw$later(tsw$epoch(at), how === "earlier" ? -after : -before);
  return tsw$instantAt(made.days, made.ns);
}

function tsw$dayStart(zone: string, date: tsw$PlainDate): tsw$Instant {
  const at = tsw$datedTime(date, 0);
  const first = tsw$possible(zone, at)[0];
  if (first != null) {
    return tsw$instantAt(first.days, first.ns);
  }
  const [before, after] = tsw$sides(zone, at);
  let low = -after;
  let high = -before;
  while (high - low > 1) {
    const middle = low + idiv(high - low, 2);
    if (tsw$offsetAt(zone, tsw$later(tsw$epoch(at), middle)) === before) {
      low = middle;
    } else {
      high = middle;
    }
  }
  const made = tsw$later(tsw$epoch(at), high);
  return tsw$instantAt(made.days, made.ns);
}

function tsw$local(at: tsw$Instant, offset: i64): tsw$PlainDateTime {
  const moved = tsw$later(at, offset);
  return tsw$datedTime(tsw$dateAt(moved.days), moved.ns);
}

function tsw$zoned(at: tsw$Instant, zone: string): tsw$ZonedDateTime {
  const offset = tsw$offsetAt(zone, at);
  return { timeZoneId: zone, at, there: tsw$local(at, offset), offset };
}

function tsw$zonedAt(zone: string, there: tsw$PlainDateTime, how: tsw$Disambiguation): tsw$ZonedDateTime {
  const [offset, after] = tsw$sides(zone, there);
  if (offset !== after) {
    return tsw$zoned(tsw$placeOf(zone, there, how), zone);
  }
  const made = tsw$later(tsw$epoch(there), -offset);
  return { timeZoneId: zone, at: tsw$instantAt(made.days, made.ns), there, offset };
}

function tsw$atOffset(
  zone: string,
  at: tsw$PlainDateTime,
  offset: tsw$Offset,
  use: tsw$OffsetUse,
  how: tsw$Disambiguation,
): tsw$Instant {
  const flat = tsw$epoch(at);
  if (use === "use") {
    const made = tsw$span(flat.days, flat.ns - offset.ns);
    return tsw$instantAt(made.days, made.ns);
  }
  const all = tsw$possible(zone, at);
  if (use !== "ignore") {
    if (flat.days < -tsw$LAST) {
      tsw$wrong("a date with an offset starts at -271821-04-20");
    }
    for (const one of all) {
      const gap = tsw$minus(flat, one);
      const own = gap.days * tsw$DAY + gap.ns;
      const near = idiv((own < 0 ? -own : own) + 30000000000, 60000000000) * 60000000000;
      if (own === offset.ns || (!offset.exact && (own < 0 ? -near : near) === offset.ns)) {
        return tsw$instantAt(one.days, one.ns);
      }
    }
    if (use === "reject") {
      tsw$wrong("the offset " + tsw$offsetText(offset.ns, false) + " is not one of " + zone + " then");
    }
  }
  return tsw$oneOf(zone, at, all, how);
}
