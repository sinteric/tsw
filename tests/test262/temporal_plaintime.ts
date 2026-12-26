export function Temporal_PlainTime_compare_argument_cast_1() {
  const t2 = Temporal.PlainTime.from("14:23:30.123");
  return Temporal.PlainTime.compare({ hour: 16, minute: 34 }, t2);
}

export function Temporal_PlainTime_compare_argument_cast_2() {
  const t2 = Temporal.PlainTime.from("14:23:30.123");
  return Temporal.PlainTime.compare("16:34", t2);
}

export function Temporal_PlainTime_compare_argument_cast_4() {
  const t1 = Temporal.PlainTime.from("08:44:15.321");
  return Temporal.PlainTime.compare(t1, { hour: 16, minute: 34 });
}

export function Temporal_PlainTime_compare_argument_cast_5() {
  const t1 = Temporal.PlainTime.from("08:44:15.321");
  return Temporal.PlainTime.compare(t1, "16:34");
}

export function Temporal_PlainTime_compare_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[!foo=bar]",
  "T00:00[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.compare(arg, new Temporal.PlainTime(12, 34, 56, 987, 654, 321)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainTime.compare(new Temporal.PlainTime(12, 34, 56, 987, 654, 321), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_compare_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const validStrings = [
  "12:34:56.987654321+00",
  "12:34:56.987654321+00:00",
  "12:34:56.987654321+00:00:00,0",
  "12:34:56.987654321+00:00:00.000000000",
  "12:34:56.987654321+0000",
  "12:34:56.987654321+000000,0",
  "12:34:56.987654321+000000.000000000",
  "12:34:56.987654321+00:00[UTC]",
  "12:34:56.987654321+00:00[!UTC]",
  "12:34:56.987654321+01[Europe/Vienna]",
  "12:34:56.987654321-02:30[America/St_Johns]",
  "12:34:56.987654321-02:30:00,0[America/St_Johns]",
  "12:34:56.987654321-02:30:00.000000000[America/St_Johns]",
  "12:34:56.987654321-0230[America/St_Johns]",
  "12:34:56.987654321-023000,0[America/St_Johns]",
  "12:34:56.987654321-023000.000000000[America/St_Johns]",
  "1976-11-18T12:34:56.987654321+00:00",
  "1976-11-18T12:34:56.987654321+00:00[UTC]",
  "1976-11-18T12:34:56.987654321+00:00[!UTC]",
  "1976-11-18T12:34:56.987654321-02:30[America/St_Johns]",
];
  for (const arg of validStrings) {
  const result = Temporal.PlainTime.compare(arg, arg);

  out.push(`${result}`);
}
  const invalidStrings = [
  "2022-09-15Z",
  "2022-09-15Z[UTC]",
  "2022-09-15Z[Europe/Vienna]",
  "2022-09-15+00:00",
  "2022-09-15+00:00[UTC]",
  "2022-09-15-02:30",
  "2022-09-15-02:30[America/St_Johns]",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.PlainTime.compare(arg, new Temporal.PlainTime(12, 34, 56, 987, 654, 321)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainTime.compare(new Temporal.PlainTime(12, 34, 56, 987, 654, 321), arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainTime_compare_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.compare(arg, new Temporal.PlainTime(12, 34, 56, 987, 654, 321)); out.push("no"); } catch (e) { out.push("thrown"); }

  try { const got = Temporal.PlainTime.compare(new Temporal.PlainTime(12, 34, 56, 987, 654, 321), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_compare_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[u-ca=iso8601][!u-ca=iso8601]",
  "00:00[!u-ca=iso8601][u-ca=iso8601]",
  "00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.compare(arg, new Temporal.PlainTime(12, 34, 56, 987, 654, 321)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainTime.compare(new Temporal.PlainTime(12, 34, 56, 987, 654, 321), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_compare_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[UTC][UTC]",
  "T00:00[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.compare(arg, new Temporal.PlainTime(12, 34, 56, 987, 654, 321)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainTime.compare(new Temporal.PlainTime(12, 34, 56, 987, 654, 321), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_compare_argument_string_no_implicit_midnight(): string {
  const out: string[] = [];
  const arg = "2019-10-01";
  const midnight = new Temporal.PlainTime();
  try { const got = Temporal.PlainTime.compare(arg, midnight); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainTime.compare(midnight, arg); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_compare_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
  "00:00:00.1234567891",
  "00:00:00.1234567890",
  "00+00:00:00.1234567891",
  "00+00:00:00.1234567890",
];
  invalidStrings.forEach((arg) => {
  try { Temporal.PlainTime.compare(arg, new Temporal.PlainTime(12, 34, 56, 987, 654, 321)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { Temporal.PlainTime.compare(new Temporal.PlainTime(12, 34, 56, 987, 654, 321), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_compare_argument_string_with_time_designator(): string {
  const out: string[] = [];
  const halfPast = new Temporal.PlainTime(0, 30);
  const validStrings = [
  "T00:30",
  "t00:30",
  "T0030",
  "t0030",
  "T00:30:00",
  "t00:30:00",
  "T003000",
  "t003000",
  "T00:30:00.000000000",
  "t00:30:00.000000000",
  "T003000.000000000",
  "t003000.000000000",
];
  validStrings.forEach((arg) => {
  out.push(`${Temporal.PlainTime.compare(arg, halfPast)}`);
  out.push(`${Temporal.PlainTime.compare(halfPast, arg)}`);
});
  return out.join("\n");
}

export function Temporal_PlainTime_compare_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
  "09:00:00Z[UTC]",
  "09:00:00Z",
];
  const plainTime = new Temporal.PlainTime();
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.compare(arg, plainTime); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainTime.compare(plainTime, arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_compare_basic(): string {
  const out: string[] = [];
  const t1 = Temporal.PlainTime.from("08:44:15.321");
  const t1bis = Temporal.PlainTime.from("08:44:15.321");
  const t2 = Temporal.PlainTime.from("14:23:30.123");
  out.push(`${Temporal.PlainTime.compare(t1, t1)}`);
  out.push(`${Temporal.PlainTime.compare(t1, t1bis)}`);
  out.push(`${Temporal.PlainTime.compare(t1, t2)}`);
  out.push(`${Temporal.PlainTime.compare(t2, t1)}`);
  return out.join("\n");
}

export function Temporal_PlainTime_compare_exhaustive(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(12, 15, 45, 333, 777, 111),
    new Temporal.PlainTime(6, 15, 45, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(6, 30, 15, 222, 444, 6),
    new Temporal.PlainTime(22, 30, 15, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(12, 45, 15, 333, 777, 111),
    new Temporal.PlainTime(12, 15, 22, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(6, 30, 15, 222, 444, 6),
    new Temporal.PlainTime(6, 57, 15, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(12, 15, 6, 333, 777, 111),
    new Temporal.PlainTime(12, 15, 5, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(6, 30, 3, 222, 444, 6),
    new Temporal.PlainTime(6, 30, 4, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(12, 15, 45, 6, 777, 111),
    new Temporal.PlainTime(12, 15, 45, 5, 777, 111)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(6, 30, 15, 3, 444, 6),
    new Temporal.PlainTime(6, 30, 15, 4, 444, 6)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(12, 15, 45, 333, 6, 111),
    new Temporal.PlainTime(12, 15, 45, 333, 5, 111)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(6, 30, 15, 222, 3, 6),
    new Temporal.PlainTime(6, 30, 15, 222, 4, 6)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(12, 15, 45, 333, 777, 999),
    new Temporal.PlainTime(12, 15, 45, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(6, 30, 15, 222, 444, 0),
    new Temporal.PlainTime(6, 30, 15, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainTime.compare(
    new Temporal.PlainTime(12, 15, 45, 333, 777, 111),
    new Temporal.PlainTime(12, 15, 45, 333, 777, 111)
  )}`);
  return out.join("\n");
}

export function Temporal_PlainTime_compare_leap_second_1() {
  let arg = "2016-12-31T23:59:60";
  const result1 = Temporal.PlainTime.compare(arg, new Temporal.PlainTime(23, 59, 59));
  return result1;
}

export function Temporal_PlainTime_compare_leap_second_2() {
  let arg = "2016-12-31T23:59:60";
  const result2 = Temporal.PlainTime.compare(new Temporal.PlainTime(23, 59, 59), arg);
  return result2;
}

export function Temporal_PlainTime_compare_year_zero(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const invalidStrings = [
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.compare(arg, time); out.push("no"); } catch (e) { out.push("thrown"); }

  try { const got = Temporal.PlainTime.compare(time, arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_constructor(): string {
  const out: string[] = [];
  try { const got = new Temporal.PlainTime(12, 0, 0); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_object_1(): string {
  return `${Temporal.PlainTime.from({ hour: 15, minute: 23 })}`;
}

export function Temporal_PlainTime_from_argument_object_2(): string {
  return `${Temporal.PlainTime.from({ minute: 30, microsecond: 555 })}`;
}

export function Temporal_PlainTime_from_argument_object_5(): void {
  const got = Temporal.PlainTime.from({});
}

export function Temporal_PlainTime_from_argument_plaintime(): string {
  const out: string[] = [];
  const orig = new Temporal.PlainTime(11, 42, 0, 0, 0, 0);
  const result = Temporal.PlainTime.from(orig);
  out.push(`${result}`);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[!foo=bar]",
  "T00:00[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const validStrings = [
  "12:34:56.987654321+00",
  "12:34:56.987654321+00:00",
  "12:34:56.987654321+00:00:00,0",
  "12:34:56.987654321+00:00:00.000000000",
  "12:34:56.987654321+0000",
  "12:34:56.987654321+000000,0",
  "12:34:56.987654321+000000.000000000",
  "12:34:56.987654321+00:00[UTC]",
  "12:34:56.987654321+00:00[!UTC]",
  "12:34:56.987654321+01[Europe/Vienna]",
  "12:34:56.987654321-02:30[America/St_Johns]",
  "12:34:56.987654321-02:30:00,0[America/St_Johns]",
  "12:34:56.987654321-02:30:00.000000000[America/St_Johns]",
  "12:34:56.987654321-0230[America/St_Johns]",
  "12:34:56.987654321-023000,0[America/St_Johns]",
  "12:34:56.987654321-023000.000000000[America/St_Johns]",
  "1976-11-18T12:34:56.987654321+00:00",
  "1976-11-18T12:34:56.987654321+00:00[UTC]",
  "1976-11-18T12:34:56.987654321+00:00[!UTC]",
  "1976-11-18T12:34:56.987654321-02:30[America/St_Johns]",
];
  for (const arg of validStrings) {
  const result = Temporal.PlainTime.from(arg);

  out.push(`${result}`);
}
  const invalidStrings = [
  "2022-09-15Z",
  "2022-09-15Z[UTC]",
  "2022-09-15Z[Europe/Vienna]",
  "2022-09-15+00:00",
  "2022-09-15+00:00[UTC]",
  "2022-09-15-02:30",
  "2022-09-15-02:30[America/St_Johns]",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_invalid(): string {
  const out: string[] = [];
  const invalidStrings = [
  "",
  "invalid iso8601",
  "00:00Z",
  "Z",
  "25:00:00Z",
  "01:60:00Z",
  "01:60:61Z",
  "00:00Zjunk",
  "00:00:00Zjunk",
  "00:00:00.000000000Zjunk",
  "00:00:00+00:00junk",
  "00:00:00+00:00[UTC]junk",
  "00:00:00+00:00[UTC][u-ca=iso8601]junk",
  "001Z",
  "01:001Z",
  "01:01:001Z",
  "00:00-24:00",
  "00:00+24:00",
  "00:00:00+00:0000",
  "0000:00",
  "00:0000",
  "00:00:00+0000:00",
  "2025-01-01T00:00:00[?]",
  "2025-01-01T00:00:00[Bad/IANA/00]",
  "T00:00:00[Bad/IANA/00]",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[u-ca=iso8601][!u-ca=iso8601]",
  "00:00[!u-ca=iso8601][u-ca=iso8601]",
  "00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[UTC][UTC]",
  "T00:00[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_no_implicit_midnight(): string {
  const out: string[] = [];
  const arg = "2019-10-01";
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
  "00:00:00.1234567891",
  "00:00:00.1234567890",
  "00+00:00:00.1234567891",
  "00+00:00:00.1234567890",
];
  invalidStrings.forEach((arg) => {
  try { Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_trailing_junk(): string {
  const out: string[] = [];
  const arg = "15:23:30.100junk";
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_with_time_designator(): string {
  const out: string[] = [];
  const validStrings = [
  "T00:30",
  "t00:30",
  "T0030",
  "t0030",
  "T00:30:00",
  "t00:30:00",
  "T003000",
  "t003000",
  "T00:30:00.000000000",
  "t00:30:00.000000000",
  "T003000.000000000",
  "t003000.000000000",
];
  validStrings.forEach((arg) => {
  const result = Temporal.PlainTime.from(arg);
  out.push(`${result}`);
});
  return out.join("\n");
}

export function Temporal_PlainTime_from_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
  "09:00:00Z[UTC]",
  "09:00:00Z",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_from_leap_second_1(): string {
  let arg = "2016-12-31T23:59:60";
  const result1 = Temporal.PlainTime.from(arg);
  return `${result1}`;
}

export function Temporal_PlainTime_from_leap_second_2(): string {
  let arg = "2016-12-31T23:59:60";
  const result2 = Temporal.PlainTime.from(arg, { overflow: "reject" });
  return `${result2}`;
}

export function Temporal_PlainTime_from_options_object_1(): string {
  return `${Temporal.PlainTime.from({ hour: 12, minute: 34 }, {})}`;
}

export function Temporal_PlainTime_from_overflow_constrain(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainTime.from({ hour: 26 }, { overflow: "constrain" })}`);
  out.push(`${Temporal.PlainTime.from({ hour: 22 }, { overflow: "constrain" })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_from_overflow_reject(): string {
  const out: string[] = [];
  try { const got = Temporal.PlainTime.from({ hour: 26 }, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${Temporal.PlainTime.from({ hour: 22 }, { overflow: "reject" })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_from_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_hour_undefined_2(): string {
  const implicit = new Temporal.PlainTime();
  return `${implicit}`;
}

export function Temporal_PlainTime_infinity_throws_rangeerror_1(): void {
  const got = new Temporal.PlainTime(toI64(Infinity));
}

export function Temporal_PlainTime_infinity_throws_rangeerror_2(): void {
  const got = new Temporal.PlainTime(0, toI64(Infinity));
}

export function Temporal_PlainTime_infinity_throws_rangeerror_3(): void {
  const got = new Temporal.PlainTime(0, 0, toI64(Infinity));
}

export function Temporal_PlainTime_infinity_throws_rangeerror_4(): void {
  const got = new Temporal.PlainTime(0, 0, 0, toI64(Infinity));
}

export function Temporal_PlainTime_infinity_throws_rangeerror_5(): void {
  const got = new Temporal.PlainTime(0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_PlainTime_infinity_throws_rangeerror_6(): void {
  const got = new Temporal.PlainTime(0, 0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_PlainTime_minute_undefined_2(): string {
  const hour = 12;
  const implicit = new Temporal.PlainTime(hour);
  return `${implicit}`;
}

export function Temporal_PlainTime_negative_infinity_throws_rangeerror_1(): void {
  const got = new Temporal.PlainTime(toI64(-Infinity));
}

export function Temporal_PlainTime_negative_infinity_throws_rangeerror_2(): void {
  const got = new Temporal.PlainTime(0, toI64(-Infinity));
}

export function Temporal_PlainTime_negative_infinity_throws_rangeerror_3(): void {
  const got = new Temporal.PlainTime(0, 0, toI64(-Infinity));
}

export function Temporal_PlainTime_negative_infinity_throws_rangeerror_4(): void {
  const got = new Temporal.PlainTime(0, 0, 0, toI64(-Infinity));
}

export function Temporal_PlainTime_negative_infinity_throws_rangeerror_5(): void {
  const got = new Temporal.PlainTime(0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_PlainTime_negative_infinity_throws_rangeerror_6(): void {
  const got = new Temporal.PlainTime(0, 0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_PlainTime_negative_zero(): string {
  const out: string[] = [];
  const plainTime = new Temporal.PlainTime(-0, -0, -0, -0, -0, -0);
  out.push(`${plainTime}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_add_large_subseconds(): string {
  const out: string[] = [];
  const t1 = new Temporal.PlainTime(0, 57, 27, 747, 612, 578);
  out.push(`${t1.add(Temporal.Duration.from({nanoseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${t1.add(Temporal.Duration.from({nanoseconds: Number.MIN_SAFE_INTEGER}))}`);
  out.push(`${t1.add(Temporal.Duration.from({microseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${t1.add(Temporal.Duration.from({microseconds: Number.MIN_SAFE_INTEGER}))}`);
  out.push(`${t1.add(Temporal.Duration.from({milliseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${t1.add(Temporal.Duration.from({milliseconds: Number.MIN_SAFE_INTEGER}))}`);
  out.push(`${t1.add(Temporal.Duration.from({seconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${t1.add(Temporal.Duration.from({seconds: Number.MIN_SAFE_INTEGER}))}`);
  const bigNumber = 9007199254740990976;
  out.push(`${t1.add(Temporal.Duration.from({nanoseconds: bigNumber}))}`);
  out.push(`${t1.add(Temporal.Duration.from({nanoseconds: -bigNumber}))}`);
  out.push(`${t1.add(Temporal.Duration.from({microseconds: bigNumber}))}`);
  out.push(`${t1.add(Temporal.Duration.from({microseconds: -bigNumber}))}`);
  out.push(`${t1.add(Temporal.Duration.from({milliseconds: bigNumber}))}`);
  out.push(`${t1.add(Temporal.Duration.from({milliseconds: -bigNumber}))}`);
  const t2 = new Temporal.PlainTime(0);
  out.push(`${t2.add(Temporal.Duration.from({nanoseconds: bigNumber}))}`);
  out.push(`${t2.add(Temporal.Duration.from({nanoseconds: -bigNumber}))}`);
  out.push(`${t2.add(Temporal.Duration.from({microseconds: bigNumber}))}`);
  out.push(`${t2.add(Temporal.Duration.from({microseconds: -bigNumber}))}`);
  out.push(`${t2.add(Temporal.Duration.from({milliseconds: bigNumber}))}`);
  out.push(`${t2.add(Temporal.Duration.from({milliseconds: -bigNumber}))}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_argument_duration(): string {
  const out: string[] = [];
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const duration = Temporal.Duration.from("PT16H");
  out.push(`${plainTime.add(duration)}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_argument_invalid_property_1(): void {
  const instance = new Temporal.PlainTime(15, 30, 45, 987, 654, 321);
  const got = instance.add({});
}

export function Temporal_PlainTime_prototype_add_argument_mixed_sign(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(15, 30, 45, 987, 654, 321);
  try { const got = instance.add({ hours: 1, minutes: -30 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_argument_not_object_4(): void {
  const instance = new Temporal.PlainTime(15, 30, 45, 987, 654, 321);
  const got = instance.add("");
}

export function Temporal_PlainTime_prototype_add_argument_object_1(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.add({ hours: 16 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_2(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.add({ minutes: 45 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_3(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.add({ seconds: 800 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_4(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.add({ milliseconds: 800 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_5(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.add({ microseconds: 800 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_6(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.add({ nanoseconds: 300 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_7(): string {
  return `${Temporal.PlainTime.from("07:23:30.123456789").add({ hours: -16 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_8(): string {
  return `${Temporal.PlainTime.from("16:08:30.123456789").add({ minutes: -45 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_9(): string {
  return `${Temporal.PlainTime.from("15:36:50.123456789").add({ seconds: -800 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_10(): string {
  return `${Temporal.PlainTime.from("15:23:30.923456789").add({ milliseconds: -800 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_11(): string {
  return `${Temporal.PlainTime.from("15:23:30.124256789").add({ microseconds: -800 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_object_12(): string {
  return `${Temporal.PlainTime.from("15:23:30.123457089").add({ nanoseconds: -300 })}`;
}

export function Temporal_PlainTime_prototype_add_argument_string_duration_too_large_2(): void {
  const ones = "1".repeat(1000);
  const time = new Temporal.PlainTime();
  const str = "PT" + ones + "S";
  const got = time.add(str);
}

export function Temporal_PlainTime_prototype_add_argument_string_fractional_units_rounding_mode(): string {
  const out: string[] = [];
  const midnight = new Temporal.PlainTime();
  out.push(`${midnight.add("PT1.03125H")}`);
  out.push(`${midnight.add("-PT1.03125H")}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime();
  const resultHours = instance.add("-PT24.567890123H");
  out.push(`${resultHours}`);
  const resultMinutes = instance.add("-PT1440.567890123M");
  out.push(`${resultMinutes}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_argument_string(): string {
  const out: string[] = [];
  const instance = Temporal.PlainTime.from({ hour: 12, minute: 34, second: 56, millisecond: 987, microsecond: 654, nanosecond: 321 });
  const result = instance.add("PT3M");
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_balance_negative_time_units(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(1, 1, 1, 1, 1, 1);
  const result1 = time.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -2));
  out.push(`${result1}`);
  const result2 = time.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -2));
  out.push(`${result2}`);
  const result3 = time.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -2));
  out.push(`${result3}`);
  const result4 = time.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, -2));
  out.push(`${result4}`);
  const result5 = time.add(new Temporal.Duration(0, 0, 0, 0, 0, -2));
  out.push(`${result5}`);
  const result6 = time.add(new Temporal.Duration(0, 0, 0, 0, -2));
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_blank_duration(): string {
  const out: string[] = [];
  const t = new Temporal.PlainTime(14, 1);
  const blank = new Temporal.Duration();
  const result = t.add(blank);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_precision_exact_mathematical_values_1(): string {
  const out: string[] = [];
  let duration = Temporal.Duration.from({
  microseconds: Number.MAX_SAFE_INTEGER,
  nanoseconds: 1000,
});
  let time = Temporal.PlainTime.from({
  microsecond: 1,
});
  let result = time.add(duration);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_add_precision_exact_mathematical_values_2(): string {
  const out: string[] = [];
  let duration = Temporal.Duration.from({
  seconds: Number.MAX_SAFE_INTEGER,
  nanoseconds: 999_999_999,
});
  let time = new Temporal.PlainTime(0, 0, 0, 0, 0, 0);
  let result = time.add(duration);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_argument_cast_1() {
  const t1 = Temporal.PlainTime.from("08:44:15.321");
  return t1.equals({ hour: 14, minute: 23, second: 30, millisecond: 123 });
}

export function Temporal_PlainTime_prototype_equals_argument_cast_2() {
  const t1 = Temporal.PlainTime.from("08:44:15.321");
  return t1.equals({ hour: 8, minute: 44, second: 15, millisecond: 321 });
}

export function Temporal_PlainTime_prototype_equals_argument_cast_3() {
  const t1 = Temporal.PlainTime.from("08:44:15.321");
  return t1.equals("14:23:30.123");
}

export function Temporal_PlainTime_prototype_equals_argument_cast_4() {
  const t1 = Temporal.PlainTime.from("08:44:15.321");
  return t1.equals("08:44:15.321");
}

export function Temporal_PlainTime_prototype_equals_argument_cast_5(): void {
  const t1 = Temporal.PlainTime.from("08:44:15.321");
  const got = t1.equals({});
}

export function Temporal_PlainTime_prototype_equals_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[!foo=bar]",
  "T00:00[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const validStrings = [
  "12:34:56.987654321+00",
  "12:34:56.987654321+00:00",
  "12:34:56.987654321+00:00:00,0",
  "12:34:56.987654321+00:00:00.000000000",
  "12:34:56.987654321+0000",
  "12:34:56.987654321+000000,0",
  "12:34:56.987654321+000000.000000000",
  "12:34:56.987654321+00:00[UTC]",
  "12:34:56.987654321+00:00[!UTC]",
  "12:34:56.987654321+01[Europe/Vienna]",
  "12:34:56.987654321-02:30[America/St_Johns]",
  "12:34:56.987654321-02:30:00,0[America/St_Johns]",
  "12:34:56.987654321-02:30:00.000000000[America/St_Johns]",
  "12:34:56.987654321-0230[America/St_Johns]",
  "12:34:56.987654321-023000,0[America/St_Johns]",
  "12:34:56.987654321-023000.000000000[America/St_Johns]",
  "1976-11-18T12:34:56.987654321+00:00",
  "1976-11-18T12:34:56.987654321+00:00[UTC]",
  "1976-11-18T12:34:56.987654321+00:00[!UTC]",
  "1976-11-18T12:34:56.987654321-02:30[America/St_Johns]",
];
  for (const arg of validStrings) {
  const result = instance.equals(arg);

  out.push(`${result}`);
}
  const invalidStrings = [
  "2022-09-15Z",
  "2022-09-15Z[UTC]",
  "2022-09-15Z[Europe/Vienna]",
  "2022-09-15+00:00",
  "2022-09-15+00:00[UTC]",
  "2022-09-15-02:30",
  "2022-09-15-02:30[America/St_Johns]",
];
  for (const arg of invalidStrings) {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[u-ca=iso8601][!u-ca=iso8601]",
  "00:00[!u-ca=iso8601][u-ca=iso8601]",
  "00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[UTC][UTC]",
  "T00:00[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_argument_string_no_implicit_midnight(): string {
  const out: string[] = [];
  const arg = "2019-10-01";
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
  "00:00:00.1234567891",
  "00:00:00.1234567890",
  "00+00:00:00.1234567891",
  "00+00:00:00.1234567890",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_argument_string_with_time_designator(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(0, 30, 0, 0, 0, 0);
  const validStrings = [
  "T00:30",
  "t00:30",
  "T0030",
  "t0030",
  "T00:30:00",
  "t00:30:00",
  "T003000",
  "t003000",
  "T00:30:00.000000000",
  "t00:30:00.000000000",
  "T003000.000000000",
  "t003000.000000000",
];
  validStrings.forEach((arg) => {
  const result = instance.equals(arg);
  out.push(`${result}`);
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
  "09:00:00Z[UTC]",
  "09:00:00Z",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_basic(): string {
  const out: string[] = [];
  const t1 = Temporal.PlainTime.from("08:44:15.321");
  const t1bis = Temporal.PlainTime.from("08:44:15.321");
  const t2 = Temporal.PlainTime.from("14:23:30.123");
  out.push(`${t1.equals(t1)}`);
  out.push(`${t1.equals(t1bis)}`);
  out.push(`${t1.equals(t2)}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_equals_leap_second_1() {
  const instance = new Temporal.PlainTime(23, 59, 59);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.equals(arg);
  return result1;
}

export function Temporal_PlainTime_prototype_equals_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_hour_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  out.push(`${instance.hour}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_microsecond_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  out.push(`${instance.microsecond}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_millisecond_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  out.push(`${instance.millisecond}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_minute_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  out.push(`${instance.minute}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_nanosecond_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  out.push(`${instance.nanosecond}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_round_roundingincrement_hours(): string {
  const out: string[] = [];
  const plainTime = new Temporal.PlainTime(3, 34, 56, 987, 654, 321);
  out.push(`${plainTime.round({ smallestUnit: "hours", roundingIncrement: 1 })}`);
  out.push(`${plainTime.round({ smallestUnit: "hours", roundingIncrement: 2 })}`);
  out.push(`${plainTime.round({ smallestUnit: "hours", roundingIncrement: 3 })}`);
  out.push(`${plainTime.round({ smallestUnit: "hours", roundingIncrement: 4 })}`);
  out.push(`${plainTime.round({ smallestUnit: "hours", roundingIncrement: 6 })}`);
  out.push(`${plainTime.round({ smallestUnit: "hours", roundingIncrement: 8 })}`);
  out.push(`${plainTime.round({ smallestUnit: "hours", roundingIncrement: 12 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_round_roundingincrement_invalid(): string {
  const out: string[] = [];
  const plainTime = Temporal.PlainTime.from("08:22:36.123456789");
  try { const got = plainTime.round({ smallestUnit: "hours", roundingIncrement: 11 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "minutes", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "seconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "hours", roundingIncrement: 24 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "minutes", roundingIncrement: 60 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "seconds", roundingIncrement: 60 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 1000 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 1000 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 1000 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_round_roundingincrement_microseconds(): string {
  const out: string[] = [];
  const plainTime = new Temporal.PlainTime(3, 34, 56, 987, 654, 321);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 1 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 2 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 4 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 5 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 8 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 10 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 20 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 25 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 40 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 50 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 100 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 125 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 200 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 250 })}`);
  out.push(`${plainTime.round({ smallestUnit: "microseconds", roundingIncrement: 500 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_round_roundingincrement_milliseconds(): string {
  const out: string[] = [];
  const plainTime = new Temporal.PlainTime(3, 34, 56, 987, 654, 321);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 1 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 2 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 4 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 5 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 8 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 10 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 20 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 25 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 40 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 50 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 100 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 125 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 200 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 250 })}`);
  out.push(`${plainTime.round({ smallestUnit: "milliseconds", roundingIncrement: 500 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_round_roundingincrement_minutes(): string {
  const out: string[] = [];
  const plainTime = new Temporal.PlainTime(3, 34, 56, 987, 654, 321);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 1 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 2 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 3 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 4 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 5 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 6 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 10 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 12 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 15 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 20 })}`);
  out.push(`${plainTime.round({ smallestUnit: "minutes", roundingIncrement: 30 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_round_roundingincrement_nanoseconds(): string {
  const out: string[] = [];
  const plainTime = new Temporal.PlainTime(3, 34, 56, 987, 654, 321);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 1 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 2 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 4 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 5 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 8 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 10 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 20 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 25 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 40 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 50 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 100 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 125 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 200 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 250 })}`);
  out.push(`${plainTime.round({ smallestUnit: "nanoseconds", roundingIncrement: 500 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_round_roundingincrement_out_of_range_2(): void {
  const time = new Temporal.PlainTime(12, 34, 56, 0, 0, 5);
  const got = time.round({ smallestUnit: "nanoseconds", roundingIncrement: -1 });
}

export function Temporal_PlainTime_prototype_round_roundingincrement_out_of_range_3(): void {
  const time = new Temporal.PlainTime(12, 34, 56, 0, 0, 5);
  const got = time.round({ smallestUnit: "nanoseconds", roundingIncrement: 0 });
}

export function Temporal_PlainTime_prototype_round_roundingincrement_seconds(): string {
  const out: string[] = [];
  const plainTime = new Temporal.PlainTime(3, 34, 56, 987, 654, 321);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 1 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 2 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 3 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 4 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 5 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 6 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 10 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 12 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 15 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 20 })}`);
  out.push(`${plainTime.round({ smallestUnit: "seconds", roundingIncrement: 30 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_round_roundingincrement_undefined_2(): string {
  const time = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const implicit = time.round({ smallestUnit: 'second' });
  return `${implicit}`;
}

export function Temporal_PlainTime_prototype_round_roundingmode_undefined_2(): string {
  const plainTime = Temporal.PlainTime.from("13:46:23.123456789");
  return `${plainTime.round({ smallestUnit: "hour" })}`;
}

export function Temporal_PlainTime_prototype_round_roundingmode_undefined_4(): string {
  const plainTime = Temporal.PlainTime.from("13:46:23.123456789");
  return `${plainTime.round({ smallestUnit: "minute" })}`;
}

export function Temporal_PlainTime_prototype_round_roundingmode_undefined_6(): string {
  const plainTime = Temporal.PlainTime.from("13:46:23.123456789");
  return `${plainTime.round({ smallestUnit: "second" })}`;
}

export function Temporal_PlainTime_prototype_round_roundingmode_undefined_8(): string {
  const plainTime = Temporal.PlainTime.from("13:46:23.123456789");
  return `${plainTime.round({ smallestUnit: "millisecond" })}`;
}

export function Temporal_PlainTime_prototype_round_roundingmode_undefined_10(): string {
  const plainTime = Temporal.PlainTime.from("13:46:23.123456789");
  return `${plainTime.round({ smallestUnit: "microsecond" })}`;
}

export function Temporal_PlainTime_prototype_round_roundingmode_undefined_12(): string {
  const plainTime = Temporal.PlainTime.from("13:46:23.123456789");
  return `${plainTime.round({ smallestUnit: "nanosecond" })}`;
}

export function Temporal_PlainTime_prototype_second_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  out.push(`${instance.second}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_argument_cast_1(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.since("16:34")}`;
}

export function Temporal_PlainTime_prototype_since_argument_cast_2(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.since({ hour: 16, minute: 34 })}`;
}

export function Temporal_PlainTime_prototype_since_argument_cast_3(): void {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const got = plainTime.since({});
}

export function Temporal_PlainTime_prototype_since_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[!foo=bar]",
  "T00:00[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const validStrings = [
  "12:34:56.987654321+00",
  "12:34:56.987654321+00:00",
  "12:34:56.987654321+00:00:00,0",
  "12:34:56.987654321+00:00:00.000000000",
  "12:34:56.987654321+0000",
  "12:34:56.987654321+000000,0",
  "12:34:56.987654321+000000.000000000",
  "12:34:56.987654321+00:00[UTC]",
  "12:34:56.987654321+00:00[!UTC]",
  "12:34:56.987654321+01[Europe/Vienna]",
  "12:34:56.987654321-02:30[America/St_Johns]",
  "12:34:56.987654321-02:30:00,0[America/St_Johns]",
  "12:34:56.987654321-02:30:00.000000000[America/St_Johns]",
  "12:34:56.987654321-0230[America/St_Johns]",
  "12:34:56.987654321-023000,0[America/St_Johns]",
  "12:34:56.987654321-023000.000000000[America/St_Johns]",
  "1976-11-18T12:34:56.987654321+00:00",
  "1976-11-18T12:34:56.987654321+00:00[UTC]",
  "1976-11-18T12:34:56.987654321+00:00[!UTC]",
  "1976-11-18T12:34:56.987654321-02:30[America/St_Johns]",
];
  for (const arg of validStrings) {
  const result = instance.since(arg);

  out.push(`${result}`);
}
  const invalidStrings = [
  "2022-09-15Z",
  "2022-09-15Z[UTC]",
  "2022-09-15Z[Europe/Vienna]",
  "2022-09-15+00:00",
  "2022-09-15+00:00[UTC]",
  "2022-09-15-02:30",
  "2022-09-15-02:30[America/St_Johns]",
];
  for (const arg of invalidStrings) {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[u-ca=iso8601][!u-ca=iso8601]",
  "00:00[!u-ca=iso8601][u-ca=iso8601]",
  "00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[UTC][UTC]",
  "T00:00[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_argument_string_no_implicit_midnight(): string {
  const out: string[] = [];
  const arg = "2019-10-01";
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
  "00:00:00.1234567891",
  "00:00:00.1234567890",
  "00+00:00:00.1234567891",
  "00+00:00:00.1234567890",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_argument_string_with_time_designator(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(1, 0, 0, 0, 0, 1);
  const validStrings = [
  "T00:30",
  "t00:30",
  "T0030",
  "t0030",
  "T00:30:00",
  "t00:30:00",
  "T003000",
  "t003000",
  "T00:30:00.000000000",
  "t00:30:00.000000000",
  "T003000.000000000",
  "t003000.000000000",
];
  validStrings.forEach((arg) => {
  const result = instance.since(arg);
  out.push(`${result}`);
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
  "09:00:00Z[UTC]",
  "09:00:00Z",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_balance_negative_time_units(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(1, 1, 1, 1, 1, 1);
  const result1 = time.since(new Temporal.PlainTime(0, 0, 0, 0, 0, 2));
  out.push(`${result1}`);
  const result2 = time.since(new Temporal.PlainTime(0, 0, 0, 0, 2));
  out.push(`${result2}`);
  const result3 = time.since(new Temporal.PlainTime(0, 0, 0, 2));
  out.push(`${result3}`);
  const result4 = time.since(new Temporal.PlainTime(0, 0, 2));
  out.push(`${result4}`);
  const result5 = time.since(new Temporal.PlainTime(0, 2));
  out.push(`${result5}`);
  const result6 = time.since(new Temporal.PlainTime(2));
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_basic(): string {
  const out: string[] = [];
  const one = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const two = new Temporal.PlainTime(14, 23, 30, 123, 456, 789);
  const three = new Temporal.PlainTime(13, 30, 30, 123, 456, 789);
  out.push(`${one.since(two)}`);
  out.push(`${two.since(one)}`);
  out.push(`${one.since(three)}`);
  out.push(`${three.since(one)}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_blank_result(): string {
  const out: string[] = [];
  const d1 = new Temporal.PlainTime(13, 52);
  const d2 = new Temporal.PlainTime(13, 52);
  const result = d1.since(d2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_largestunit_undefined_2(): string {
  const earlier = new Temporal.PlainTime(12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainTime(13, 35, 57, 987, 654, 321);
  const implicit = later.since(earlier, {});
  return `${implicit}`;
}

export function Temporal_PlainTime_prototype_since_largestunit(): string {
  const out: string[] = [];
  const fourFortyEight = new Temporal.PlainTime(4, 48, 55);
  const elevenFiftyNine = new Temporal.PlainTime(11, 59, 58);
  out.push(`${elevenFiftyNine.since(fourFortyEight)}`);
  out.push(`${elevenFiftyNine.since(fourFortyEight, { largestUnit: 'auto' })}`);
  out.push(`${elevenFiftyNine.since(fourFortyEight, { largestUnit: 'hours' })}`);
  out.push(`${elevenFiftyNine.since(fourFortyEight, { largestUnit: 'minutes' })}`);
  out.push(`${elevenFiftyNine.since(fourFortyEight, { largestUnit: 'seconds' })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_leap_second_1(): string {
  const instance = new Temporal.PlainTime(23, 59, 59);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.since(arg);
  return `${result1}`;
}

export function Temporal_PlainTime_prototype_since_options_object_1(): string {
  const instance = new Temporal.PlainTime();
  const result1 = instance.since(new Temporal.PlainTime(12, 34, 56), {});
  return `${result1}`;
}

export function Temporal_PlainTime_prototype_since_options_undefined_3() {
  const earlier = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainTime(18, 34, 56, 987, 654, 322);
  const implicit = later.since(earlier);
  return implicit.hours;
}

export function Temporal_PlainTime_prototype_since_options_undefined_4() {
  const earlier = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainTime(18, 34, 56, 987, 654, 322);
  const implicit = later.since(earlier);
  return implicit.nanoseconds;
}

export function Temporal_PlainTime_prototype_since_result_sub_second(): string {
  const out: string[] = [];
  const time1 = Temporal.PlainTime.from("10:23:15");
  const time2 = Temporal.PlainTime.from("17:15:57.250250250");
  out.push(`${time2.since(time1, { largestUnit: "milliseconds" })}`);
  out.push(`${time2.since(time1, { largestUnit: "microseconds" })}`);
  out.push(`${time2.since(time1, { largestUnit: "nanoseconds" })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_round_cross_unit_boundary(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime();
  const later = new Temporal.PlainTime(1, 59, 59);
  const duration = earlier.since(later, { largestUnit: "hours", smallestUnit: "minutes", roundingMode: "expand" });
  out.push(`${duration}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_roundingincrement_hours(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${later.since(earlier, { smallestUnit: "hours", roundingIncrement: 1 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "hours", roundingIncrement: 2 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "hours", roundingIncrement: 3 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "hours", roundingIncrement: 4 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "hours", roundingIncrement: 6 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "hours", roundingIncrement: 8 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "hours", roundingIncrement: 12 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_roundingincrement_invalid(): string {
  const out: string[] = [];
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  try { const got = later.since(earlier, { smallestUnit: "hours", roundingIncrement: 11 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "hours", roundingIncrement: 24 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 60 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 60 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 1000 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 1000 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 1000 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_roundingincrement_microseconds(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 1 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 2 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 4 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 5 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 8 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 10 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 20 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 25 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 40 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 50 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 100 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 125 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 200 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 250 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 500 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_roundingincrement_milliseconds(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 1 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 2 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 4 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 5 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 8 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 10 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 20 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 25 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 40 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 50 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 100 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 125 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 200 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 250 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 500 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_roundingincrement_minutes(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 1 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 2 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 3 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 4 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 5 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 6 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 10 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 12 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 15 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 20 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 30 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_roundingincrement_nanoseconds(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 1 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 2 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 4 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 5 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 8 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 10 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 20 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 25 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 40 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 50 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 100 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 125 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 200 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 250 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 500 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_roundingincrement_out_of_range_2(): void {
  const earlier = new Temporal.PlainTime(12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainTime(12, 34, 56, 0, 0, 5);
  const got = later.since(earlier, { roundingIncrement: -1 });
}

export function Temporal_PlainTime_prototype_since_roundingincrement_out_of_range_3(): void {
  const earlier = new Temporal.PlainTime(12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainTime(12, 34, 56, 0, 0, 5);
  const got = later.since(earlier, { roundingIncrement: 0 });
}

export function Temporal_PlainTime_prototype_since_roundingincrement_seconds(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 1 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 2 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 3 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 4 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 5 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 6 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 10 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 12 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 15 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 20 })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 30 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_since_roundingincrement_undefined_2(): string {
  const earlier = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainTime(13, 35, 57, 988, 655, 322);
  const implicit = later.since(earlier, {});
  return `${implicit}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_2(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.since(earlier, { smallestUnit: "hours" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_4(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.since(later, { smallestUnit: "hours" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_6(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.since(earlier, { smallestUnit: "minutes" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_8(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.since(later, { smallestUnit: "minutes" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_10(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.since(earlier, { smallestUnit: "seconds" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_12(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.since(later, { smallestUnit: "seconds" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_14(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.since(earlier, { smallestUnit: "milliseconds" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_16(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.since(later, { smallestUnit: "milliseconds" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_18(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.since(earlier, { smallestUnit: "microseconds" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_20(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.since(later, { smallestUnit: "microseconds" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_22(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.since(earlier, { smallestUnit: "nanoseconds" })}`;
}

export function Temporal_PlainTime_prototype_since_roundingmode_undefined_24(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.since(later, { smallestUnit: "nanoseconds" })}`;
}

export function Temporal_PlainTime_prototype_since_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_argument_duration(): string {
  const out: string[] = [];
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const duration = Temporal.Duration.from("PT16H");
  out.push(`${plainTime.subtract(duration)}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_argument_invalid_property_1(): void {
  const instance = new Temporal.PlainTime(15, 30, 45, 987, 654, 321);
  const got = instance.subtract({});
}

export function Temporal_PlainTime_prototype_subtract_argument_mixed_sign(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(15, 30, 45, 987, 654, 321);
  try { const got = instance.subtract({ hours: 1, minutes: -30 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_argument_not_object_4(): void {
  const instance = new Temporal.PlainTime(15, 30, 45, 987, 654, 321);
  const got = instance.subtract("");
}

export function Temporal_PlainTime_prototype_subtract_argument_object_1(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.subtract({ hours: 16 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_2(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.subtract({ minutes: 45 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_3(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.subtract({ seconds: 45 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_4(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.subtract({ milliseconds: 800 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_5(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.subtract({ microseconds: 800 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_6(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.subtract({ nanoseconds: 800 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_7(): string {
  return `${Temporal.PlainTime.from("23:23:30.123456789").subtract({ hours: -16 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_8(): string {
  return `${Temporal.PlainTime.from("14:38:30.123456789").subtract({ minutes: -45 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_9(): string {
  return `${Temporal.PlainTime.from("15:22:45.123456789").subtract({ seconds: -45 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_10(): string {
  return `${Temporal.PlainTime.from("15:23:29.323456789").subtract({ milliseconds: -800 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_11(): string {
  return `${Temporal.PlainTime.from("15:23:30.122656789").subtract({ microseconds: -800 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_object_12(): string {
  return `${Temporal.PlainTime.from("15:23:30.123455989").subtract({ nanoseconds: -800 })}`;
}

export function Temporal_PlainTime_prototype_subtract_argument_string_duration_too_large_2(): void {
  const ones = "1".repeat(1000);
  const time = new Temporal.PlainTime();
  const str = "PT" + ones + "S";
  const got = time.subtract(str);
}

export function Temporal_PlainTime_prototype_subtract_argument_string_fractional_units_rounding_mode(): string {
  const out: string[] = [];
  const midnight = new Temporal.PlainTime();
  out.push(`${midnight.subtract("PT1.03125H")}`);
  out.push(`${midnight.subtract("-PT1.03125H")}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime();
  const resultHours = instance.subtract("-PT24.567890123H");
  out.push(`${resultHours}`);
  const resultMinutes = instance.subtract("-PT1440.567890123M");
  out.push(`${resultMinutes}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_argument_string(): string {
  const out: string[] = [];
  const instance = Temporal.PlainTime.from({ hour: 12, minute: 34, second: 56, millisecond: 987, microsecond: 654, nanosecond: 321 });
  const result = instance.subtract("PT3M");
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_balance_negative_time_units(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(1, 1, 1, 1, 1, 1);
  const result1 = time.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 2));
  out.push(`${result1}`);
  const result2 = time.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 2));
  out.push(`${result2}`);
  const result3 = time.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 2));
  out.push(`${result3}`);
  const result4 = time.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 2));
  out.push(`${result4}`);
  const result5 = time.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 2));
  out.push(`${result5}`);
  const result6 = time.subtract(new Temporal.Duration(0, 0, 0, 0, 2));
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_blank_duration(): string {
  const out: string[] = [];
  const t = new Temporal.PlainTime(14, 1);
  const blank = new Temporal.Duration();
  const result = t.subtract(blank);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_precision_exact_mathematical_values_1(): string {
  const out: string[] = [];
  let duration = Temporal.Duration.from({
  microseconds: Number.MIN_SAFE_INTEGER,
  nanoseconds: -1000,
});
  let time = Temporal.PlainTime.from({
  microsecond: 1,
});
  let result = time.subtract(duration);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_precision_exact_mathematical_values_2(): string {
  const out: string[] = [];
  let duration = Temporal.Duration.from({
  seconds: -Number.MAX_SAFE_INTEGER,
  nanoseconds: -999_999_999,
});
  let time = new Temporal.PlainTime(0, 0, 0, 0, 0, 0);
  let result = time.subtract(duration);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_subtract_subtract_large_subseconds(): string {
  const out: string[] = [];
  const t1 = new Temporal.PlainTime(0, 57, 27, 747, 612, 578);
  out.push(`${t1.subtract(Temporal.Duration.from({nanoseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({nanoseconds: Number.MIN_SAFE_INTEGER}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({microseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({microseconds: Number.MIN_SAFE_INTEGER}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({milliseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({milliseconds: Number.MIN_SAFE_INTEGER}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({seconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({seconds: Number.MIN_SAFE_INTEGER}))}`);
  const bigNumber = 9007199254740990976;
  out.push(`${t1.subtract(Temporal.Duration.from({nanoseconds: bigNumber}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({nanoseconds: -bigNumber}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({microseconds: bigNumber}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({microseconds: -bigNumber}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({milliseconds: bigNumber}))}`);
  out.push(`${t1.subtract(Temporal.Duration.from({milliseconds: -bigNumber}))}`);
  const t2 = new Temporal.PlainTime(0);
  out.push(`${t2.subtract(Temporal.Duration.from({nanoseconds: bigNumber}))}`);
  out.push(`${t2.subtract(Temporal.Duration.from({nanoseconds: -bigNumber}))}`);
  out.push(`${t2.subtract(Temporal.Duration.from({microseconds: bigNumber}))}`);
  out.push(`${t2.subtract(Temporal.Duration.from({microseconds: -bigNumber}))}`);
  out.push(`${t2.subtract(Temporal.Duration.from({milliseconds: bigNumber}))}`);
  out.push(`${t2.subtract(Temporal.Duration.from({milliseconds: -bigNumber}))}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_basic(): string {
  const out: string[] = [];
  out.push(`${new Temporal.PlainTime(15, 23).toString()}`);
  out.push(`${new Temporal.PlainTime(15, 23, 30).toString()}`);
  out.push(`${new Temporal.PlainTime(15, 23, 30, 123).toString()}`);
  out.push(`${new Temporal.PlainTime(15, 23, 30, 123, 400).toString()}`);
  out.push(`${new Temporal.PlainTime(15, 23, 30, 123, 456).toString()}`);
  out.push(`${new Temporal.PlainTime(15, 23, 30, 123, 456, 789).toString()}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_fractionalseconddigits_number(): string {
  const out: string[] = [];
  const fewSeconds = new Temporal.PlainTime(5, 3, 1);
  const zeroSeconds = new Temporal.PlainTime(15, 23);
  const wholeSeconds = new Temporal.PlainTime(15, 23, 30);
  const subSeconds = new Temporal.PlainTime(15, 23, 30, 123, 400);
  out.push(`${fewSeconds.toString({ fractionalSecondDigits: 0 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 0 })}`);
  out.push(`${zeroSeconds.toString({ fractionalSecondDigits: 2 })}`);
  out.push(`${wholeSeconds.toString({ fractionalSecondDigits: 2 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 2 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 3 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 6 })}`);
  out.push(`${zeroSeconds.toString({ fractionalSecondDigits: 7 })}`);
  out.push(`${wholeSeconds.toString({ fractionalSecondDigits: 7 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 7 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 9 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_fractionalseconddigits_out_of_range_2(): void {
  const time = new Temporal.PlainTime(12, 34, 56, 987, 650, 0);
  const got = time.toString({ fractionalSecondDigits: -1 });
}

export function Temporal_PlainTime_prototype_toString_fractionalseconddigits_out_of_range_3(): void {
  const time = new Temporal.PlainTime(12, 34, 56, 987, 650, 0);
  const got = time.toString({ fractionalSecondDigits: 10 });
}

export function Temporal_PlainTime_prototype_toString_options_object_1() {
  const instance = new Temporal.PlainTime();
  const result1 = instance.toString({});
  return result1;
}

export function Temporal_PlainTime_prototype_toString_roundingmode_ceil(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const result1 = time.toString({ smallestUnit: "microsecond", roundingMode: "ceil" });
  out.push(`${result1}`);
  const result2 = time.toString({ fractionalSecondDigits: 6, roundingMode: "ceil" });
  out.push(`${result2}`);
  const result3 = time.toString({ smallestUnit: "millisecond", roundingMode: "ceil" });
  out.push(`${result3}`);
  const result4 = time.toString({ fractionalSecondDigits: 3, roundingMode: "ceil" });
  out.push(`${result4}`);
  const result5 = time.toString({ smallestUnit: "second", roundingMode: "ceil" });
  out.push(`${result5}`);
  const result6 = time.toString({ fractionalSecondDigits: 0, roundingMode: "ceil" });
  out.push(`${result6}`);
  const result7 = time.toString({ smallestUnit: "minute", roundingMode: "ceil" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_roundingmode_expand(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const result1 = time.toString({ smallestUnit: "microsecond", roundingMode: "expand" });
  out.push(`${result1}`);
  const result2 = time.toString({ fractionalSecondDigits: 6, roundingMode: "expand" });
  out.push(`${result2}`);
  const result3 = time.toString({ smallestUnit: "millisecond", roundingMode: "expand" });
  out.push(`${result3}`);
  const result4 = time.toString({ fractionalSecondDigits: 3, roundingMode: "expand" });
  out.push(`${result4}`);
  const result5 = time.toString({ smallestUnit: "second", roundingMode: "expand" });
  out.push(`${result5}`);
  const result6 = time.toString({ fractionalSecondDigits: 0, roundingMode: "expand" });
  out.push(`${result6}`);
  const result7 = time.toString({ smallestUnit: "minute", roundingMode: "expand" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_roundingmode_floor(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const result1 = time.toString({ smallestUnit: "microsecond", roundingMode: "floor" });
  out.push(`${result1}`);
  const result2 = time.toString({ fractionalSecondDigits: 6, roundingMode: "floor" });
  out.push(`${result2}`);
  const result3 = time.toString({ smallestUnit: "millisecond", roundingMode: "floor" });
  out.push(`${result3}`);
  const result4 = time.toString({ fractionalSecondDigits: 3, roundingMode: "floor" });
  out.push(`${result4}`);
  const result5 = time.toString({ smallestUnit: "second", roundingMode: "floor" });
  out.push(`${result5}`);
  const result6 = time.toString({ fractionalSecondDigits: 0, roundingMode: "floor" });
  out.push(`${result6}`);
  const result7 = time.toString({ smallestUnit: "minute", roundingMode: "floor" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_roundingmode_halfCeil(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const result1 = time.toString({ smallestUnit: "microsecond", roundingMode: "halfCeil" });
  out.push(`${result1}`);
  const result2 = time.toString({ fractionalSecondDigits: 6, roundingMode: "halfCeil" });
  out.push(`${result2}`);
  const result3 = time.toString({ smallestUnit: "millisecond", roundingMode: "halfCeil" });
  out.push(`${result3}`);
  const result4 = time.toString({ fractionalSecondDigits: 3, roundingMode: "halfCeil" });
  out.push(`${result4}`);
  const result5 = time.toString({ smallestUnit: "second", roundingMode: "halfCeil" });
  out.push(`${result5}`);
  const result6 = time.toString({ fractionalSecondDigits: 0, roundingMode: "halfCeil" });
  out.push(`${result6}`);
  const result7 = time.toString({ smallestUnit: "minute", roundingMode: "halfCeil" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_roundingmode_halfEven(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const result1 = time.toString({ smallestUnit: "microsecond", roundingMode: "halfEven" });
  out.push(`${result1}`);
  const result2 = time.toString({ fractionalSecondDigits: 6, roundingMode: "halfEven" });
  out.push(`${result2}`);
  const result3 = time.toString({ smallestUnit: "millisecond", roundingMode: "halfEven" });
  out.push(`${result3}`);
  const result4 = time.toString({ fractionalSecondDigits: 3, roundingMode: "halfEven" });
  out.push(`${result4}`);
  const result5 = time.toString({ smallestUnit: "second", roundingMode: "halfEven" });
  out.push(`${result5}`);
  const result6 = time.toString({ fractionalSecondDigits: 0, roundingMode: "halfEven" });
  out.push(`${result6}`);
  const result7 = time.toString({ smallestUnit: "minute", roundingMode: "halfEven" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_roundingmode_halfExpand(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const result1 = time.toString({ smallestUnit: "microsecond", roundingMode: "halfExpand" });
  out.push(`${result1}`);
  const result2 = time.toString({ fractionalSecondDigits: 6, roundingMode: "halfExpand" });
  out.push(`${result2}`);
  const result3 = time.toString({ smallestUnit: "millisecond", roundingMode: "halfExpand" });
  out.push(`${result3}`);
  const result4 = time.toString({ fractionalSecondDigits: 3, roundingMode: "halfExpand" });
  out.push(`${result4}`);
  const result5 = time.toString({ smallestUnit: "second", roundingMode: "halfExpand" });
  out.push(`${result5}`);
  const result6 = time.toString({ fractionalSecondDigits: 0, roundingMode: "halfExpand" });
  out.push(`${result6}`);
  const result7 = time.toString({ smallestUnit: "minute", roundingMode: "halfExpand" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_roundingmode_halfFloor(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const result1 = time.toString({ smallestUnit: "microsecond", roundingMode: "halfFloor" });
  out.push(`${result1}`);
  const result2 = time.toString({ fractionalSecondDigits: 6, roundingMode: "halfFloor" });
  out.push(`${result2}`);
  const result3 = time.toString({ smallestUnit: "millisecond", roundingMode: "halfFloor" });
  out.push(`${result3}`);
  const result4 = time.toString({ fractionalSecondDigits: 3, roundingMode: "halfFloor" });
  out.push(`${result4}`);
  const result5 = time.toString({ smallestUnit: "second", roundingMode: "halfFloor" });
  out.push(`${result5}`);
  const result6 = time.toString({ fractionalSecondDigits: 0, roundingMode: "halfFloor" });
  out.push(`${result6}`);
  const result7 = time.toString({ smallestUnit: "minute", roundingMode: "halfFloor" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_roundingmode_halfTrunc(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const result1 = time.toString({ smallestUnit: "microsecond", roundingMode: "halfTrunc" });
  out.push(`${result1}`);
  const result2 = time.toString({ fractionalSecondDigits: 6, roundingMode: "halfTrunc" });
  out.push(`${result2}`);
  const result3 = time.toString({ smallestUnit: "millisecond", roundingMode: "halfTrunc" });
  out.push(`${result3}`);
  const result4 = time.toString({ fractionalSecondDigits: 3, roundingMode: "halfTrunc" });
  out.push(`${result4}`);
  const result5 = time.toString({ smallestUnit: "second", roundingMode: "halfTrunc" });
  out.push(`${result5}`);
  const result6 = time.toString({ fractionalSecondDigits: 0, roundingMode: "halfTrunc" });
  out.push(`${result6}`);
  const result7 = time.toString({ smallestUnit: "minute", roundingMode: "halfTrunc" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_roundingmode_trunc(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const result1 = time.toString({ smallestUnit: "microsecond", roundingMode: "trunc" });
  out.push(`${result1}`);
  const result2 = time.toString({ fractionalSecondDigits: 6, roundingMode: "trunc" });
  out.push(`${result2}`);
  const result3 = time.toString({ smallestUnit: "millisecond", roundingMode: "trunc" });
  out.push(`${result3}`);
  const result4 = time.toString({ fractionalSecondDigits: 3, roundingMode: "trunc" });
  out.push(`${result4}`);
  const result5 = time.toString({ smallestUnit: "second", roundingMode: "trunc" });
  out.push(`${result5}`);
  const result6 = time.toString({ fractionalSecondDigits: 0, roundingMode: "trunc" });
  out.push(`${result6}`);
  const result7 = time.toString({ smallestUnit: "minute", roundingMode: "trunc" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_toString_roundingmode_undefined_2() {
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const implicit1 = time.toString({ smallestUnit: "microsecond" });
  return implicit1;
}

export function Temporal_PlainTime_prototype_toString_roundingmode_undefined_4() {
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const implicit2 = time.toString({ smallestUnit: "millisecond" });
  return implicit2;
}

export function Temporal_PlainTime_prototype_toString_roundingmode_undefined_6() {
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const implicit3 = time.toString({ smallestUnit: "second" });
  return implicit3;
}

export function Temporal_PlainTime_prototype_toString_smallestunit_undefined_2() {
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const implicit1 = time.toString({ fractionalSecondDigits: 6 });
  return implicit1;
}

export function Temporal_PlainTime_prototype_toString_smallestunit_undefined_4() {
  const time = new Temporal.PlainTime(12, 34, 56, 123, 987, 500);
  const implicit2 = time.toString({ fractionalSecondDigits: 3 });
  return implicit2;
}

export function Temporal_PlainTime_prototype_until_argument_cast_1(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.until("16:34")}`;
}

export function Temporal_PlainTime_prototype_until_argument_cast_2(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime.until({ hour: 16, minute: 34 })}`;
}

export function Temporal_PlainTime_prototype_until_argument_cast_3(): void {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const got = plainTime.until({});
}

export function Temporal_PlainTime_prototype_until_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[!foo=bar]",
  "T00:00[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const validStrings = [
  "12:34:56.987654321+00",
  "12:34:56.987654321+00:00",
  "12:34:56.987654321+00:00:00,0",
  "12:34:56.987654321+00:00:00.000000000",
  "12:34:56.987654321+0000",
  "12:34:56.987654321+000000,0",
  "12:34:56.987654321+000000.000000000",
  "12:34:56.987654321+00:00[UTC]",
  "12:34:56.987654321+00:00[!UTC]",
  "12:34:56.987654321+01[Europe/Vienna]",
  "12:34:56.987654321-02:30[America/St_Johns]",
  "12:34:56.987654321-02:30:00,0[America/St_Johns]",
  "12:34:56.987654321-02:30:00.000000000[America/St_Johns]",
  "12:34:56.987654321-0230[America/St_Johns]",
  "12:34:56.987654321-023000,0[America/St_Johns]",
  "12:34:56.987654321-023000.000000000[America/St_Johns]",
  "1976-11-18T12:34:56.987654321+00:00",
  "1976-11-18T12:34:56.987654321+00:00[UTC]",
  "1976-11-18T12:34:56.987654321+00:00[!UTC]",
  "1976-11-18T12:34:56.987654321-02:30[America/St_Johns]",
];
  for (const arg of validStrings) {
  const result = instance.until(arg);

  out.push(`${result}`);
}
  const invalidStrings = [
  "2022-09-15Z",
  "2022-09-15Z[UTC]",
  "2022-09-15Z[Europe/Vienna]",
  "2022-09-15+00:00",
  "2022-09-15+00:00[UTC]",
  "2022-09-15-02:30",
  "2022-09-15-02:30[America/St_Johns]",
];
  for (const arg of invalidStrings) {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[u-ca=iso8601][!u-ca=iso8601]",
  "00:00[!u-ca=iso8601][u-ca=iso8601]",
  "00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "00:00[UTC][UTC]",
  "T00:00[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_argument_string_no_implicit_midnight(): string {
  const out: string[] = [];
  const arg = "2019-10-01";
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
  "00:00:00.1234567891",
  "00:00:00.1234567890",
  "00+00:00:00.1234567891",
  "00+00:00:00.1234567890",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_argument_string_with_time_designator(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainTime(1, 0, 0, 0, 0, 1);
  const validStrings = [
  "T00:30",
  "t00:30",
  "T0030",
  "t0030",
  "T00:30:00",
  "t00:30:00",
  "T003000",
  "t003000",
  "T00:30:00.000000000",
  "t00:30:00.000000000",
  "T003000.000000000",
  "t003000.000000000",
];
  validStrings.forEach((arg) => {
  const result = instance.until(arg);
  out.push(`${result}`);
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
  "09:00:00Z[UTC]",
  "09:00:00Z",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_balance_negative_time_units(): string {
  const out: string[] = [];
  const time = new Temporal.PlainTime(1, 1, 1, 1, 1, 1);
  const result1 = new Temporal.PlainTime(0, 0, 0, 0, 0, 2).until(time);
  out.push(`${result1}`);
  const result2 = new Temporal.PlainTime(0, 0, 0, 0, 2).until(time);
  out.push(`${result2}`);
  const result3 = new Temporal.PlainTime(0, 0, 0, 2).until(time);
  out.push(`${result3}`);
  const result4 = new Temporal.PlainTime(0, 0, 2).until(time);
  out.push(`${result4}`);
  const result5 = new Temporal.PlainTime(0, 2).until(time);
  out.push(`${result5}`);
  const result6 = new Temporal.PlainTime(2).until(time);
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_basic(): string {
  const out: string[] = [];
  const one = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const two = new Temporal.PlainTime(16, 23, 30, 123, 456, 789);
  const three = new Temporal.PlainTime(17, 0, 30, 123, 456, 789);
  out.push(`${one.until(two)}`);
  out.push(`${two.until(one)}`);
  out.push(`${one.until(three)}`);
  out.push(`${three.until(one)}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_blank_result(): string {
  const out: string[] = [];
  const d1 = new Temporal.PlainTime(13, 52);
  const d2 = new Temporal.PlainTime(13, 52);
  const result = d1.until(d2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_largestunit_undefined_2(): string {
  const earlier = new Temporal.PlainTime(12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainTime(13, 35, 57, 987, 654, 321);
  const implicit = earlier.until(later, {});
  return `${implicit}`;
}

export function Temporal_PlainTime_prototype_until_largestunit(): string {
  const out: string[] = [];
  const fourFortyEight = new Temporal.PlainTime(4, 48, 55);
  const elevenFiftyNine = new Temporal.PlainTime(11, 59, 58);
  out.push(`${fourFortyEight.until(elevenFiftyNine)}`);
  out.push(`${fourFortyEight.until(elevenFiftyNine, { largestUnit: "auto" })}`);
  out.push(`${fourFortyEight.until(elevenFiftyNine, { largestUnit: "hours" })}`);
  out.push(`${fourFortyEight.until(elevenFiftyNine, { largestUnit: "minutes" })}`);
  out.push(`${fourFortyEight.until(elevenFiftyNine, { largestUnit: "seconds" })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_leap_second_1(): string {
  const instance = new Temporal.PlainTime(23, 59, 59);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.until(arg);
  return `${result1}`;
}

export function Temporal_PlainTime_prototype_until_options_object_1(): string {
  const instance = new Temporal.PlainTime();
  const result1 = instance.until(new Temporal.PlainTime(12, 34, 56), {});
  return `${result1}`;
}

export function Temporal_PlainTime_prototype_until_options_undefined_3() {
  const earlier = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainTime(18, 34, 56, 987, 654, 322);
  const implicit = earlier.until(later);
  return implicit.hours;
}

export function Temporal_PlainTime_prototype_until_options_undefined_4() {
  const earlier = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainTime(18, 34, 56, 987, 654, 322);
  const implicit = earlier.until(later);
  return implicit.nanoseconds;
}

export function Temporal_PlainTime_prototype_until_result_sub_second(): string {
  const out: string[] = [];
  const time1 = Temporal.PlainTime.from("10:23:15");
  const time2 = Temporal.PlainTime.from("17:15:57.250250250");
  out.push(`${time1.until(time2, { largestUnit: "milliseconds" })}`);
  out.push(`${time1.until(time2, { largestUnit: "microseconds" })}`);
  out.push(`${time1.until(time2, { largestUnit: "nanoseconds" })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_round_cross_unit_boundary(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime();
  const later = new Temporal.PlainTime(1, 59, 59);
  const duration = earlier.until(later, { largestUnit: "hours", smallestUnit: "minutes", roundingMode: "expand" });
  out.push(`${duration}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_roundingincrement_hours(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${earlier.until(later, { smallestUnit: "hours", roundingIncrement: 1 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "hours", roundingIncrement: 2 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "hours", roundingIncrement: 3 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "hours", roundingIncrement: 4 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "hours", roundingIncrement: 6 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "hours", roundingIncrement: 8 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "hours", roundingIncrement: 12 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_roundingincrement_invalid(): string {
  const out: string[] = [];
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  try { const got = earlier.until(later, { smallestUnit: "hours", roundingIncrement: 11 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 29 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "hours", roundingIncrement: 24 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 60 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 60 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 1000 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 1000 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 1000 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_roundingincrement_microseconds(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 1 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 2 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 4 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 5 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 8 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 10 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 20 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 25 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 40 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 50 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 100 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 125 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 200 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 250 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "microseconds", roundingIncrement: 500 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_roundingincrement_milliseconds(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 1 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 2 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 4 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 5 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 8 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 10 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 20 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 25 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 40 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 50 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 100 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 125 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 200 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 250 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "milliseconds", roundingIncrement: 500 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_roundingincrement_minutes(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 1 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 2 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 3 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 4 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 5 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 6 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 10 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 12 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 15 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 20 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "minutes", roundingIncrement: 30 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_roundingincrement_nanoseconds(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 1 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 2 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 4 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 5 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 8 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 10 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 20 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 25 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 40 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 50 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 100 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 125 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 200 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 250 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "nanoseconds", roundingIncrement: 500 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_roundingincrement_out_of_range_2(): void {
  const earlier = new Temporal.PlainTime(12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainTime(12, 34, 56, 0, 0, 5);
  const got = earlier.until(later, { roundingIncrement: -1 });
}

export function Temporal_PlainTime_prototype_until_roundingincrement_out_of_range_3(): void {
  const earlier = new Temporal.PlainTime(12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainTime(12, 34, 56, 0, 0, 5);
  const got = earlier.until(later, { roundingIncrement: 0 });
}

export function Temporal_PlainTime_prototype_until_roundingincrement_seconds(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainTime(3, 12, 34, 123, 456, 789);
  const later = new Temporal.PlainTime(13, 47, 57, 988, 655, 322);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 1 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 2 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 3 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 4 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 5 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 6 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 10 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 12 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 15 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 20 })}`);
  out.push(`${earlier.until(later, { smallestUnit: "seconds", roundingIncrement: 30 })}`);
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_until_roundingincrement_undefined_2(): string {
  const earlier = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainTime(13, 35, 57, 988, 655, 322);
  const implicit = earlier.until(later, {});
  return `${implicit}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_2(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.until(later, { smallestUnit: "hours" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_4(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.until(earlier, { smallestUnit: "hours" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_6(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.until(later, { smallestUnit: "minutes" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_8(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.until(earlier, { smallestUnit: "minutes" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_10(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.until(later, { smallestUnit: "seconds" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_12(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.until(earlier, { smallestUnit: "seconds" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_14(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.until(later, { smallestUnit: "milliseconds" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_16(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.until(earlier, { smallestUnit: "milliseconds" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_18(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.until(later, { smallestUnit: "microseconds" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_20(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.until(earlier, { smallestUnit: "microseconds" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_22(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${earlier.until(later, { smallestUnit: "nanoseconds" })}`;
}

export function Temporal_PlainTime_prototype_until_roundingmode_undefined_24(): string {
  const earlier = Temporal.PlainTime.from("08:22:36.123456789");
  const later = Temporal.PlainTime.from("12:39:40.987654321");
  return `${later.until(earlier, { smallestUnit: "nanoseconds" })}`;
}

export function Temporal_PlainTime_prototype_until_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  const instance = new Temporal.PlainTime(12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainTime_prototype_valueOf_basic_2(): void {
  const plainTime = Temporal.PlainTime.from("09:36:29.123456789");
  const got = Temporal.PlainTime.compare(plainTime, plainTime) < 0;
}

export function Temporal_PlainTime_prototype_valueOf_basic_3(): void {
  const plainTime = Temporal.PlainTime.from("09:36:29.123456789");
  const got = Temporal.PlainTime.compare(plainTime, plainTime) <= 0;
}

export function Temporal_PlainTime_prototype_valueOf_basic_4(): void {
  const plainTime = Temporal.PlainTime.from("09:36:29.123456789");
  const got = Temporal.PlainTime.compare(plainTime, plainTime) > 0;
}

export function Temporal_PlainTime_prototype_valueOf_basic_5(): void {
  const plainTime = Temporal.PlainTime.from("09:36:29.123456789");
  const got = Temporal.PlainTime.compare(plainTime, plainTime) >= 0;
}

export function Temporal_PlainTime_prototype_valueOf_basic_6() {
  const plainTime = Temporal.PlainTime.from("09:36:29.123456789");
  return plainTime.equals(plainTime);
}

export function Temporal_PlainTime_prototype_valueOf_basic_7() {
  const plainTime = Temporal.PlainTime.from("09:36:29.123456789");
  const plainTime2 = Temporal.PlainTime.from("09:36:29.123456789");
  return plainTime.equals(plainTime2);
}

export function Temporal_PlainTime_prototype_valueOf_basic_8() {
  const plainTime = Temporal.PlainTime.from("09:36:29.123456789");
  return !plainTime.equals(plainTime);
}

export function Temporal_PlainTime_prototype_valueOf_basic_9() {
  const plainTime = Temporal.PlainTime.from("09:36:29.123456789");
  const plainTime2 = Temporal.PlainTime.from("09:36:29.123456789");
  return !plainTime.equals(plainTime2);
}

export function Temporal_PlainTime_prototype_with_basic_1(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  return `${plainTime}`;
}

export function Temporal_PlainTime_prototype_with_basic_2(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const hour = plainTime.with({ hour: 3 });
  return `${hour}`;
}

export function Temporal_PlainTime_prototype_with_basic_3(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const minute = plainTime.with({ minute: 3 });
  return `${minute}`;
}

export function Temporal_PlainTime_prototype_with_basic_4(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const second = plainTime.with({ second: 3 });
  return `${second}`;
}

export function Temporal_PlainTime_prototype_with_basic_5(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const millisecond = plainTime.with({ millisecond: 3 });
  return `${millisecond}`;
}

export function Temporal_PlainTime_prototype_with_basic_6(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const microsecond = plainTime.with({ microsecond: 3 });
  return `${microsecond}`;
}

export function Temporal_PlainTime_prototype_with_basic_7(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const nanosecond = plainTime.with({ nanosecond: 3 });
  return `${nanosecond}`;
}

export function Temporal_PlainTime_prototype_with_basic_8(): string {
  const plainTime = new Temporal.PlainTime(15, 23, 30, 123, 456, 789);
  const minute = plainTime.with({ minute: 3 });
  const nanosecond = plainTime.with({ nanosecond: 3 });
  const combined = plainTime.with({ minute: 8, nanosecond: 3 });
  return `${combined}`;
}

export function Temporal_PlainTime_prototype_with_options_object_1(): string {
  const instance = new Temporal.PlainTime();
  const result1 = instance.with({ minute: 45 }, {});
  return `${result1}`;
}

export function Temporal_PlainTime_prototype_with_overflow_undefined_2(): string {
  const time = new Temporal.PlainTime(12);
  const implicit = time.with({ minute: 67 }, {});
  return `${implicit}`;
}
