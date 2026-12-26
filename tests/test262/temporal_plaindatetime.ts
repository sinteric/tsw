export function Temporal_PlainDateTime_basic(): string {
  const out: string[] = [];
  out.push(`${new Temporal.PlainDateTime(1, 2, 3, 4, 5, 6, 7, 8, 9)}`);
  out.push(`${new Temporal.PlainDateTime(1, 2, 3, 4, 5, 6, 7, 8)}`);
  out.push(`${new Temporal.PlainDateTime(1, 2, 3, 4, 5, 6, 7)}`);
  out.push(`${new Temporal.PlainDateTime(1, 2, 3, 4, 5, 6)}`);
  out.push(`${new Temporal.PlainDateTime(1, 2, 3, 4, 5)}`);
  out.push(`${new Temporal.PlainDateTime(1, 2, 3, 4)}`);
  out.push(`${new Temporal.PlainDateTime(1, 2, 3)}`);
  out.push(`${new Temporal.PlainDateTime(-25406, 1, 1)}`);
  out.push(`${new Temporal.PlainDateTime(29345, 12, 31, 23, 59, 59, 999, 999, 999)}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_propertybag_calendar_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31",
  "-000000-10-31T17:45",
  "-000000-10-31T17:45Z",
  "-000000-10-31T17:45+01:00",
  "-000000-10-31T17:45+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.compare(arg, new Temporal.PlainDateTime(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDateTime.compare(new Temporal.PlainDateTime(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.compare(arg, new Temporal.PlainDateTime(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDateTime.compare(new Temporal.PlainDateTime(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const validStrings = [
  "1976-11-18T15:23+00",
  "1976-11-18T15:23+00:00",
  "1976-11-18T15:23+00:00:00,0",
  "1976-11-18T15:23+00:00:00.000000000",
  "1976-11-18T15:23+0000",
  "1976-11-18T15:23+000000,0",
  "1976-11-18T15:23+000000.000000000",
  "1976-11-18T15:23+00:00[UTC]",
  "1976-11-18T15:23+00:00[!UTC]",
  "1976-11-18T15:23+01[Europe/Vienna]",
  "1976-11-18T15:23-02:30[America/St_Johns]",
  "1976-11-18T15:23-02:30:00,0[America/St_Johns]",
  "1976-11-18T15:23-02:30:00.000000000[America/St_Johns]",
  "1976-11-18T15:23-0230[America/St_Johns]",
  "1976-11-18T15:23-023000,0[America/St_Johns]",
  "1976-11-18T15:23-023000.000000000[America/St_Johns]",
];
  for (const arg of validStrings) {
  const result = Temporal.PlainDateTime.compare(arg, arg);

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
  try { const got = Temporal.PlainDateTime.compare(arg, new Temporal.PlainDateTime(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDateTime.compare(new Temporal.PlainDateTime(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_string_invalid(): string {
  const out: string[] = [];
  let t1 = new Temporal.PlainDateTime(2021, 3, 14, 1, 2, 3, 4, 5, 6);
  try { const got = Temporal.PlainDateTime.compare(t1, 'invalid iso8601 string'); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDateTime.compare('invalid iso8601 string', t1); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1976, 11, 18);
  const validStrings = [
  "-271821-04-19T00:00:00.000000001",
  "-271821-04-20",
  "+275760-09-13",
  "+275760-09-13T23:59:59.999999999",
];
  for (const arg of validStrings) {
  Temporal.PlainDateTime.compare(arg, instance);
  Temporal.PlainDateTime.compare(instance, arg);
}
  const invalidStrings = [
  "-271821-04-19",
  "-271821-04-19T00:00",
  "+275760-09-14",
  "+275760-09-14T00:00",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.PlainDateTime.compare(arg, instance); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDateTime.compare(instance, arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.compare(arg, new Temporal.PlainDateTime(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }

  try { const got = Temporal.PlainDateTime.compare(new Temporal.PlainDateTime(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.compare(arg, new Temporal.PlainDateTime(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDateTime.compare(new Temporal.PlainDateTime(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.compare(arg, new Temporal.PlainDateTime(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDateTime.compare(new Temporal.PlainDateTime(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  invalidStrings.forEach((arg) => {
  try { Temporal.PlainDateTime.compare(arg, new Temporal.PlainDateTime(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { Temporal.PlainDateTime.compare(new Temporal.PlainDateTime(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  const dateTime = new Temporal.PlainDateTime(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.compare(arg, dateTime); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDateTime.compare(arg, dateTime); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_basic(): string {
  const out: string[] = [];
  const dt1 = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const dt2 = new Temporal.PlainDateTime(2019, 10, 29, 10, 46, 38, 271, 986, 102);
  const dt3 = new Temporal.PlainDateTime(2019, 10, 29, 10, 46, 38, 271, 986, 102);
  const dt4 = new Temporal.PlainDateTime(2019, 10, 29, 15, 23, 30, 123, 456, 789);
  const dt5 = new Temporal.PlainDateTime(1976, 11, 18, 10, 46, 38, 271, 986, 102);
  out.push(`${Temporal.PlainDateTime.compare(dt1, dt1)}`);
  out.push(`${Temporal.PlainDateTime.compare(dt1, dt2)}`);
  out.push(`${Temporal.PlainDateTime.compare(dt2, dt1)}`);
  out.push(`${Temporal.PlainDateTime.compare(dt2, dt3)}`);
  out.push(`${Temporal.PlainDateTime.compare(dt3, dt4)}`);
  out.push(`${Temporal.PlainDateTime.compare(dt3, dt5)}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_cast(): string {
  const out: string[] = [];
  const dt1 = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const dt2 = new Temporal.PlainDateTime(2019, 10, 29, 10, 46, 38, 271, 986, 102);
  out.push(`${Temporal.PlainDateTime.compare({ year: 1976, month: 11, day: 18, hour: 15 }, dt2)}`);
  out.push(`${Temporal.PlainDateTime.compare("1976-11-18T15:23:30.123456789", dt2)}`);
  out.push(`${Temporal.PlainDateTime.compare(dt1, { year: 2019, month: 10, day: 29, hour: 10 })}`);
  out.push(`${Temporal.PlainDateTime.compare(dt1, "2019-10-29T10:46:38.271986102")}`);
  out.push(`${Temporal.PlainDateTime.compare({
    year: 2019,
    month: 10,
    day: 29,
    hour: 10,
    minute: 46,
    second: 38,
    millisecond: 271,
    microsecond: 986,
    nanosecond: 102
  }, dt2)}`);
  out.push(`${Temporal.PlainDateTime.compare("2019-10-29T10:46:38,271986102", dt2)}`);
  out.push(`${Temporal.PlainDateTime.compare(dt2,
    {
      year: 2019,
      month: 10,
      day: 29,
      hour: 10,
      minute: 46,
      second: 38,
      millisecond: 271,
      microsecond: 986,
      nanosecond: 102
    })}`);
  out.push(`${Temporal.PlainDateTime.compare(dt2, "2019-10-29T10:46:38,271986102")}`);
  out.push(`${Temporal.PlainDateTime.compare({ year: 2025, month: 11, day: 18, hour: 15 }, dt2)}`);
  out.push(`${Temporal.PlainDateTime.compare("2025-11-18T15:23:30.123456789", dt2)}`);
  out.push(`${Temporal.PlainDateTime.compare(dt1, { year: 1800, month: 10, day: 29, hour: 10 })}`);
  out.push(`${Temporal.PlainDateTime.compare(dt2, "2019-10-29T10:46:38,271986101")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_exhaustive(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 777, 111),
    new Temporal.PlainDateTime(1987, 5, 31, 12, 15, 45, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(1981, 12, 15, 6, 30, 15, 222, 444, 6),
    new Temporal.PlainDateTime(2048, 12, 15, 6, 30, 15, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 777, 111),
    new Temporal.PlainDateTime(2000, 3, 31, 12, 15, 45, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 222, 444, 6),
    new Temporal.PlainDateTime(1981, 12, 15, 6, 30, 15, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 777, 111),
    new Temporal.PlainDateTime(2000, 5, 14, 12, 15, 45, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 222, 444, 6),
    new Temporal.PlainDateTime(1981, 4, 21, 6, 30, 15, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 777, 111),
    new Temporal.PlainDateTime(2000, 5, 31, 6, 15, 45, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 222, 444, 6),
    new Temporal.PlainDateTime(1981, 4, 15, 22, 30, 15, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 777, 111),
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 22, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 222, 444, 6),
    new Temporal.PlainDateTime(1981, 4, 15, 6, 57, 15, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 6, 333, 777, 111),
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 5, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 3, 222, 444, 6),
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 4, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 6, 777, 111),
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 5, 777, 111)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 3, 444, 6),
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 4, 444, 6)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 6, 111),
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 5, 111)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 222, 3, 6),
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 222, 4, 6)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 777, 999),
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 777, 111)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 222, 444, 0),
    new Temporal.PlainDateTime(1981, 4, 15, 6, 30, 15, 222, 444, 6)
  )}`);
  out.push(`${Temporal.PlainDateTime.compare(
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 777, 111),
    new Temporal.PlainDateTime(2000, 5, 31, 12, 15, 45, 333, 777, 111)
  )}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_compare_leap_second_1() {
  let arg = "2016-12-31T23:59:60";
  const result1 = Temporal.PlainDateTime.compare(arg, new Temporal.PlainDateTime(2016, 12, 31, 23, 59, 59));
  return result1;
}

export function Temporal_PlainDateTime_compare_leap_second_2() {
  let arg = "2016-12-31T23:59:60";
  const result2 = Temporal.PlainDateTime.compare(new Temporal.PlainDateTime(2016, 12, 31, 23, 59, 59), arg);
  return result2;
}

export function Temporal_PlainDateTime_compare_year_zero(): string {
  const out: string[] = [];
  const ok = new Temporal.PlainDateTime(2000, 5, 2, 15);
  const invalidStrings = [
  "-000000-12-07",
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.compare(arg, ok); out.push("no"); } catch (e) { out.push("thrown"); }

  try { const got = Temporal.PlainDateTime.compare(ok, arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_constructor(): string {
  const out: string[] = [];
  try { const got = new Temporal.PlainDateTime(1970, 1, 2, 12, 0, 0); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_object_3(): string {
  return `${Temporal.PlainDateTime.from({year: 1976, month: 11, day: 18, millisecond: 123})}`;
}

export function Temporal_PlainDateTime_from_argument_plaindate_limits(): string {
  const out: string[] = [];
  const minimum = new Temporal.PlainDate(-271821, 4, 19);
  const maximum = new Temporal.PlainDate(275760, 9, 13);
  try { const got = Temporal.PlainDateTime.from(minimum); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${Temporal.PlainDateTime.from(maximum)}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_plaindatetime_1(): string {
  const orig = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 20, 123, 456, 789);
  const result = Temporal.PlainDateTime.from(orig);
  return `${result}`;
}

export function Temporal_PlainDateTime_from_argument_string_comma_decimal_separator(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30,12")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const validStrings = [
  "1976-11-18T15:23+00",
  "1976-11-18T15:23+00:00",
  "1976-11-18T15:23+00:00:00,0",
  "1976-11-18T15:23+00:00:00.000000000",
  "1976-11-18T15:23+0000",
  "1976-11-18T15:23+000000,0",
  "1976-11-18T15:23+000000.000000000",
  "1976-11-18T15:23+00:00[UTC]",
  "1976-11-18T15:23+00:00[!UTC]",
  "1976-11-18T15:23+01[Europe/Vienna]",
  "1976-11-18T15:23-02:30[America/St_Johns]",
  "1976-11-18T15:23-02:30:00,0[America/St_Johns]",
  "1976-11-18T15:23-02:30:00.000000000[America/St_Johns]",
  "1976-11-18T15:23-0230[America/St_Johns]",
  "1976-11-18T15:23-023000,0[America/St_Johns]",
  "1976-11-18T15:23-023000.000000000[America/St_Johns]",
];
  for (const arg of validStrings) {
  const result = Temporal.PlainDateTime.from(arg);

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
  try { const got = Temporal.PlainDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_invalid(): string {
  const out: string[] = [];
  const invalidStrings = [
  "",
  "obviously invalid",
  "2020-01-00",
  "2020-01-32",
  "2020-02-30",
  "2021-02-29",
  "2020-00-01",
  "2020-13-01",
  "2020-01-01T",
  "2020-01-01T25:00:00",
  "2020-01-01T01:60:00",
  "2020-01-01T01:60:61",
  "2020-01-01junk",
  "2020-01-01T00:00:00junk",
  "2020-01-01T00:00:00+00:00junk",
  "2020-01-01T00:00:00+00:00[UTC]junk",
  "2020-01-01T00:00:00+00:00[UTC][u-ca=iso8601]junk",
  "02020-01-01",
  "2020-001-01",
  "2020-01-001",
  "2020-01-01T001",
  "2020-01-01T01:001",
  "2020-01-01T01:01:001",
  "2020-W01-1",
  "2020-001",
  "+0002020-01-01",
  "2020-01-01[u-ca=notexist]",
  "2020-01",
  "+002020-01",
  "01-01",
  "2020-W01",
  "P1Y",
  "-P12Y",
  "-999999-01-01",
  "+999999-01-01",
  "2025-01-01T00:00:00+00:0000",
  "2025-01-01T00:00:00+0000:00",
  "202501-01T00:00:00",
  "2025-0101T00:00:00",
  "2025-01-01T00:0000",
  "2025-01-01T0000:00",
  "2025-01-01[?]",
  "2025-01-01[Bad/IANA/00]",
  "2025-01-01T00:00:00[?]",
  "2025-01-01T00:00:00[Bad/IANA/00]",
];
  invalidStrings.forEach((s) => {
  try { const got = Temporal.PlainDateTime.from(s); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_limits(): string {
  const out: string[] = [];
  const validStrings = [
  "-271821-04-19T00:00:00.000000001",
  "-271821-04-20",
  "+275760-09-13",
  "+275760-09-13T23:59:59.999999999",
];
  for (const arg of validStrings) {
  Temporal.PlainDateTime.from(arg);
}
  const invalidStrings = [
  "-271821-04-19",
  "-271821-04-19T00:00",
  "+275760-09-14",
  "+275760-09-14T00:00",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.PlainDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_optional_data(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30+00")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_out_of_range_1(): void {
  const got = Temporal.PlainDateTime.from("2020-13-34T24:60", {});
}

export function Temporal_PlainDateTime_from_argument_string_out_of_range_3(): void {
  const got = Temporal.PlainDateTime.from("2020-13-34T24:60", {overflow: "constrain"});
}

export function Temporal_PlainDateTime_from_argument_string_out_of_range_4(): void {
  const got = Temporal.PlainDateTime.from("2020-13-34T24:60", {overflow: "reject"});
}

export function Temporal_PlainDateTime_from_argument_string_subsecond(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.1")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.12")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.123")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.1234")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.12345")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.123456")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.1234567")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.12345678")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.123456789")}`);
  try { const got = Temporal.PlainDateTime.from("1976-11-18T15:23:30.1234567891"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_timezone(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDateTime.from("2020-01-01T01:23:45[Asia/Kolkata]")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  invalidStrings.forEach((arg) => {
  try { Temporal.PlainDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_argument_string(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.001")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.001123")}`);
  out.push(`${Temporal.PlainDateTime.from("1976-11-18T15:23:30.001123456")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_calendarresolvefields_error_ordering_8(): void {
  const got = Temporal.PlainDateTime.from({ year: 2021, month: 1, day: 32, hour: 12 }, { overflow: "reject" });
}

export function Temporal_PlainDateTime_from_leap_second_1(): string {
  let arg = "2016-12-31T23:59:60";
  const result1 = Temporal.PlainDateTime.from(arg);
  return `${result1}`;
}

export function Temporal_PlainDateTime_from_leap_second_2(): string {
  let arg = "2016-12-31T23:59:60";
  const result2 = Temporal.PlainDateTime.from(arg);
  return `${result2}`;
}

export function Temporal_PlainDateTime_from_limits_1(): string {
  return `${Temporal.PlainDateTime.from({ year: -271821, month: 4, day: 19, nanosecond: 1 })}`;
}

export function Temporal_PlainDateTime_from_limits_2(): string {
  return `${Temporal.PlainDateTime.from(
    {
      year: 275760,
      month: 9,
      day: 13,
      hour: 23,
      minute: 59,
      second: 59,
      millisecond: 999,
      microsecond: 999,
      nanosecond: 999
    }
  )}`;
}

export function Temporal_PlainDateTime_from_limits_3(): void {
  const got = Temporal.PlainDateTime.from("-271821-04-19T00:00");
}

export function Temporal_PlainDateTime_from_limits_4(): void {
  const got = Temporal.PlainDateTime.from("+275760-09-14T00:00");
}

export function Temporal_PlainDateTime_from_limits_5(): string {
  return `${Temporal.PlainDateTime.from("-271821-04-19T00:00:00.000000001")}`;
}

export function Temporal_PlainDateTime_from_limits_6(): string {
  return `${Temporal.PlainDateTime.from("+275760-09-13T23:59:59.999999999")}`;
}

export function Temporal_PlainDateTime_from_negative_month_or_day(): string {
  const out: string[] = [];
  try { const got = Temporal.PlainDateTime.from({ year: 2000, day: 1, month: -1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDateTime.from({ year: 2000, month: 1, day: -1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_options_object_1(): string {
  return `${Temporal.PlainDateTime.from({ year: 1976, month: 11, day: 18 }, {})}`;
}

export function Temporal_PlainDateTime_from_overflow_reject(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDateTime.from({year: 2019, month: 1, day: 31}, {overflow: "reject"})}`);
  try { const got = Temporal.PlainDateTime.from({year: 2019, month: 1, day: 32}, {overflow: "reject"}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_parser(): string {
  const out: string[] = [];
  const dateTime = Temporal.PlainDateTime.from("2020-01-01T00:00:00+01:00[Custom]");
  out.push(`${dateTime}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_roundtrip_from_string(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDateTime.from("2000-01-01T12:34:56.987654321")}`);
  out.push(`${Temporal.PlainDateTime.from("0001-01-01T12:34:56.987654321")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_from_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07",
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_infinity_throws_rangeerror_1(): void {
  const got = new Temporal.PlainDateTime(toI64(Infinity), 1, 1);
}

export function Temporal_PlainDateTime_infinity_throws_rangeerror_2(): void {
  const got = new Temporal.PlainDateTime(1970, toI64(Infinity), 1);
}

export function Temporal_PlainDateTime_infinity_throws_rangeerror_3(): void {
  const got = new Temporal.PlainDateTime(1970, 1, toI64(Infinity));
}

export function Temporal_PlainDateTime_infinity_throws_rangeerror_4(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, toI64(Infinity));
}

export function Temporal_PlainDateTime_infinity_throws_rangeerror_5(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, toI64(Infinity));
}

export function Temporal_PlainDateTime_infinity_throws_rangeerror_6(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, 0, toI64(Infinity));
}

export function Temporal_PlainDateTime_infinity_throws_rangeerror_7(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, 0, 0, toI64(Infinity));
}

export function Temporal_PlainDateTime_infinity_throws_rangeerror_8(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_PlainDateTime_infinity_throws_rangeerror_9(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, 0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_PlainDateTime_limits(): string {
  const out: string[] = [];
  try { const got = new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 0, 0, 0); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDateTime(275760, 9, 14, 0, 0, 0, 0, 0, 0); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 0, 0, 1)}`);
  out.push(`${new Temporal.PlainDateTime(275760, 9, 13, 23, 59, 59, 999, 999, 999)}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_negative_infinity_throws_rangeerror_1(): void {
  const got = new Temporal.PlainDateTime(toI64(-Infinity), 1, 1);
}

export function Temporal_PlainDateTime_negative_infinity_throws_rangeerror_2(): void {
  const got = new Temporal.PlainDateTime(1970, toI64(-Infinity), 1);
}

export function Temporal_PlainDateTime_negative_infinity_throws_rangeerror_3(): void {
  const got = new Temporal.PlainDateTime(1970, 1, toI64(-Infinity));
}

export function Temporal_PlainDateTime_negative_infinity_throws_rangeerror_4(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, toI64(-Infinity));
}

export function Temporal_PlainDateTime_negative_infinity_throws_rangeerror_5(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, toI64(-Infinity));
}

export function Temporal_PlainDateTime_negative_infinity_throws_rangeerror_6(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, 0, toI64(-Infinity));
}

export function Temporal_PlainDateTime_negative_infinity_throws_rangeerror_7(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_PlainDateTime_negative_infinity_throws_rangeerror_8(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_PlainDateTime_negative_infinity_throws_rangeerror_9(): void {
  const got = new Temporal.PlainDateTime(1970, 1, 1, 0, 0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_PlainDateTime_prototype_add_add_large_subseconds(): string {
  const out: string[] = [];
  const pdt1 = new Temporal.PlainDateTime(2020, 2, 29, 0, 57, 27, 747, 612, 578);
  out.push(`${pdt1.add(Temporal.Duration.from({nanoseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${pdt1.add(Temporal.Duration.from({nanoseconds: Number.MIN_SAFE_INTEGER}))}`);
  out.push(`${pdt1.add(Temporal.Duration.from({microseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${pdt1.add(Temporal.Duration.from({microseconds: Number.MIN_SAFE_INTEGER}))}`);
  try { const got = pdt1.add(Temporal.Duration.from({milliseconds: Number.MAX_SAFE_INTEGER})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.add(Temporal.Duration.from({milliseconds: Number.MIN_SAFE_INTEGER})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.add(Temporal.Duration.from({seconds: Number.MAX_SAFE_INTEGER})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.add(Temporal.Duration.from({seconds: Number.MIN_SAFE_INTEGER})); out.push("no"); } catch (e) { out.push("thrown"); }
  const bigNumber = 9007199254740990976;
  out.push(`${pdt1.add(Temporal.Duration.from({nanoseconds: bigNumber}))}`);
  out.push(`${pdt1.add(Temporal.Duration.from({nanoseconds: -bigNumber}))}`);
  try { const got = pdt1.add(Temporal.Duration.from({microseconds: bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.add(Temporal.Duration.from({microseconds: -bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.add(Temporal.Duration.from({milliseconds: bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.add(Temporal.Duration.from({milliseconds: -bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  const pdt2 = new Temporal.PlainDateTime(0, 1, 1);
  out.push(`${pdt2.add(Temporal.Duration.from({nanoseconds: bigNumber}))}`);
  out.push(`${pdt2.add(Temporal.Duration.from({nanoseconds: -bigNumber}))}`);
  try { const got = pdt2.add(Temporal.Duration.from({microseconds: bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt2.add(Temporal.Duration.from({microseconds: -bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt2.add(Temporal.Duration.from({milliseconds: bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt2.add(Temporal.Duration.from({milliseconds: -bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_ambiguous_date(): string {
  const out: string[] = [];
  const jan31 = new Temporal.PlainDateTime(2020, 1, 31, 15, 0);
  out.push(`${jan31.add({ months: 1 })}`);
  out.push(`${jan31.add({ months: 1 }, { overflow: "constrain" })}`);
  try { const got = jan31.add({ months: 1 }, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_argument_duration(): string {
  const out: string[] = [];
  const jan31 = new Temporal.PlainDateTime(2020, 1, 31, 15, 0);
  out.push(`${jan31.add(Temporal.Duration.from("P1MT1S"))}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_argument_invalid_property_1(): void {
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 15, 30, 45, 987, 654, 321);
  const got = instance.add({});
}

export function Temporal_PlainDateTime_prototype_add_argument_not_object_4(): void {
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 15, 30, 45, 987, 654, 321);
  const got = instance.add("");
}

export function Temporal_PlainDateTime_prototype_add_argument_string_fractional_units_rounding_mode(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2);
  out.push(`${datetime.add("PT1.03125H")}`);
  out.push(`${datetime.add("-PT1.03125H")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  const resultHours = instance.add("-PT24.567890123H");
  out.push(`${resultHours}`);
  const resultMinutes = instance.add("-PT1440.567890123M");
  out.push(`${resultMinutes}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_argument_string(): string {
  const out: string[] = [];
  const instance = Temporal.PlainDateTime.from({ year: 2000, month: 5, day: 2, minute: 34, second: 56, millisecond: 987, microsecond: 654, nanosecond: 321 });
  const result = instance.add("P3D");
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_balance_negative_time_units(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(1996, 5, 2, 1, 1, 1, 1, 1, 1);
  const result1 = datetime.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -2));
  out.push(`${result1}`);
  const result2 = datetime.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -2));
  out.push(`${result2}`);
  const result3 = datetime.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -2));
  out.push(`${result3}`);
  const result4 = datetime.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, -2));
  out.push(`${result4}`);
  const result5 = datetime.add(new Temporal.Duration(0, 0, 0, 0, 0, -2));
  out.push(`${result5}`);
  const result6 = datetime.add(new Temporal.Duration(0, 0, 0, 0, -2));
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_blank_duration(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(2025, 8, 22, 14, 1);
  const blank = new Temporal.Duration();
  const result = dt.add(blank);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_hour_overflow(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2020, 5, 31, 23, 12, 38, 271, 986, 102);
  out.push(`${earlier.add({ hours: 2 })}`);
  const later = new Temporal.PlainDateTime(2019, 10, 29, 10, 46, 38, 271, 986, 102);
  out.push(`${later.add({ hours: -12 })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_negative_duration(): string {
  const out: string[] = [];
  const jan31 = new Temporal.PlainDateTime(2020, 1, 31, 15, 0);
  out.push(`${jan31.add({ minutes: -30 })}`);
  out.push(`${jan31.add({ seconds: -30 })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_options_empty_1(): string {
  const jan31 = new Temporal.PlainDateTime(2020, 1, 31, 15, 0);
  return `${jan31.add({ months: 1 }, {})}`;
}

export function Temporal_PlainDateTime_prototype_add_overflow_adding_months_to_max_year(): string {
  const out: string[] = [];
  const maxYear = new Temporal.PlainDateTime(275760, 1, 1);
  const duration = new Temporal.Duration(0, 5432, 5432, 0, 0, 0, 0, 0, 0, 0);
  try { const got = maxYear.add(duration); out.push("no"); } catch (e) { out.push("thrown"); }
  const minYear = new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 0, 0, 1);
  try { const got = minYear.add(duration.negated()); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_add_overflow_undefined_2(): string {
  const datetime = new Temporal.PlainDateTime(2000, 5, 31, 12);
  const duration = new Temporal.Duration(3, 1);
  const implicit = datetime.add(duration, {});
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_add_throws_if_duration_days_too_large(): string {
  const out: string[] = [];
  const secondsPerDay = 24 * 60 * 60;
  const maxSeconds = 2 ** 53 - 1;
  const maxDays = Math.trunc(maxSeconds / secondsPerDay);
  const maxHours = Math.trunc(((maxSeconds / secondsPerDay) % 1) * 24);
  let d = new Temporal.Duration(0, 0, 0, toI64(maxDays), toI64(maxHours));
  let pdt = new Temporal.PlainDateTime(1970, 1, 1, toI64(24 - maxHours));
  try { const got = pdt.add(d); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_day_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDateTime(2021, 7, 15, 5, 30, 13)).day}`);
  out.push(`${Temporal.PlainDateTime.from('2019-03-18T05:30:13').day}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_2() {
  return (new Temporal.PlainDateTime(1997, 1, 23, 5, 30, 13)).dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_3() {
  return (new Temporal.PlainDateTime(1997, 2, 23, 5, 30, 13)).dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_4() {
  return (new Temporal.PlainDateTime(1996, 3, 23, 5, 30, 13)).dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_5() {
  return (new Temporal.PlainDateTime(1997, 3, 23, 5, 30, 13)).dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_6() {
  return (new Temporal.PlainDateTime(1997, 12, 31, 5, 30, 13)).dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_7() {
  return (new Temporal.PlainDateTime(1996, 12, 31, 5, 30, 13)).dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_8() {
  return Temporal.PlainDateTime.from("1997-01-23T05:30:13").dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_9() {
  return Temporal.PlainDateTime.from("1997-02-23T05:30:13").dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_10() {
  return Temporal.PlainDateTime.from("1996-03-23T05:30:13").dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_11() {
  return Temporal.PlainDateTime.from("1997-03-23T05:30:13").dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_12() {
  return Temporal.PlainDateTime.from("1997-12-31T05:30:13").dayOfYear;
}

export function Temporal_PlainDateTime_prototype_dayOfYear_basic_13() {
  return Temporal.PlainDateTime.from("1996-12-31T05:30:13").dayOfYear;
}

export function Temporal_PlainDateTime_prototype_daysInWeek_basic(): string {
  const out: string[] = [];
  const tests = [
  new Temporal.PlainDateTime(1976, 1, 1, 15, 23, 30, 123, 456, 789),
  new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789),
  new Temporal.PlainDateTime(1976, 12, 31, 15, 23, 30, 123, 456, 789),
];
  for (const plainDateTime of tests) {
  out.push(`${plainDateTime.daysInWeek}`);
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_daysInYear_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(1977, 11, 18, 15, 23, 30, 123, 456, 789)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(1995, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(1996, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(1997, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(1998, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(1999, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(2000, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(2001, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(2002, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(2003, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(2004, 8, 23, 5, 30, 13)).daysInYear}`);
  out.push(`${(new Temporal.PlainDateTime(2005, 8, 23, 5, 30, 13)).daysInYear}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1976, 11, 18, 15, 23);
  const validStrings = [
  "1976-11-18T15:23+00",
  "1976-11-18T15:23+00:00",
  "1976-11-18T15:23+00:00:00,0",
  "1976-11-18T15:23+00:00:00.000000000",
  "1976-11-18T15:23+0000",
  "1976-11-18T15:23+000000,0",
  "1976-11-18T15:23+000000.000000000",
  "1976-11-18T15:23+00:00[UTC]",
  "1976-11-18T15:23+00:00[!UTC]",
  "1976-11-18T15:23+01[Europe/Vienna]",
  "1976-11-18T15:23-02:30[America/St_Johns]",
  "1976-11-18T15:23-02:30:00,0[America/St_Johns]",
  "1976-11-18T15:23-02:30:00.000000000[America/St_Johns]",
  "1976-11-18T15:23-0230[America/St_Johns]",
  "1976-11-18T15:23-023000,0[America/St_Johns]",
  "1976-11-18T15:23-023000.000000000[America/St_Johns]",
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

export function Temporal_PlainDateTime_prototype_equals_argument_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1976, 11, 18, 15, 23);
  const validStrings = [
  "-271821-04-19T00:00:00.000000001",
  "-271821-04-20",
  "+275760-09-13",
  "+275760-09-13T23:59:59.999999999",
];
  for (const arg of validStrings) {
  instance.equals(arg);
}
  const invalidStrings = [
  "-271821-04-19",
  "-271821-04-19T00:00",
  "+275760-09-14",
  "+275760-09-14T00:00",
];
  for (const arg of invalidStrings) {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_basic(): string {
  const out: string[] = [];
  const dt1 = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const dt2 = new Temporal.PlainDateTime(2019, 10, 29, 10, 46, 38, 271, 986, 102);
  const dt3 = new Temporal.PlainDateTime(2019, 10, 29, 10, 46, 38, 271, 986, 102);
  const dt4 = new Temporal.PlainDateTime(2019, 10, 29, 15, 23, 30, 123, 456, 789);
  const dt5 = new Temporal.PlainDateTime(1976, 11, 18, 10, 46, 38, 271, 986, 102);
  out.push(`${dt1.equals(dt1)}`);
  out.push(`${dt1.equals(dt2)}`);
  out.push(`${dt2.equals(dt3)}`);
  out.push(`${dt2.equals(dt4)}`);
  out.push(`${dt2.equals(dt5)}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_cast(): string {
  const out: string[] = [];
  const dt1 = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const dt2 = new Temporal.PlainDateTime(2019, 10, 29, 10, 46, 38, 271, 986, 102);
  out.push(`${dt1.equals({
    year: 1976,
    month: 11,
    day: 18,
    hour: 15,
    minute: 23,
    second: 30,
    millisecond: 123,
    microsecond: 456,
    nanosecond: 789
  })}`);
  out.push(`${dt2.equals({ year: 1976, month: 11, day: 18, hour: 15 })}`);
  out.push(`${dt1.equals("1976-11-18T15:23:30.123456789")}`);
  out.push(`${dt2.equals("1976-11-18T15:23:30.123456789")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_equals_leap_second_1() {
  const instance = new Temporal.PlainDateTime(2016, 12, 31, 23, 59, 59);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.equals(arg);
  return result1;
}

export function Temporal_PlainDateTime_prototype_equals_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07",
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_hour_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2026, 3, 6, 12, 34, 56, 987, 654, 321);
  out.push(`${instance.hour}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_inLeapYear_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(1977, 11, 18, 15, 23, 30, 123, 456, 789)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(1995, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(1996, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(1997, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(1998, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(1999, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(2000, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(2001, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(2002, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(2003, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(2004, 8, 23, 5, 30, 13)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDateTime(2005, 8, 23, 5, 30, 13)).inLeapYear}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_microsecond_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2026, 3, 6, 12, 34, 56, 987, 654, 321);
  out.push(`${instance.microsecond}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_millisecond_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2026, 3, 6, 12, 34, 56, 987, 654, 321);
  out.push(`${instance.millisecond}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_minute_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2026, 3, 6, 12, 34, 56, 987, 654, 321);
  out.push(`${instance.minute}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_month_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDateTime(1997, 8, 23, 5, 30, 13)).month}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_monthCode_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDateTime(1997, 8, 23, 5, 30, 13)).monthCode}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_monthCode_no_leap_months(): string {
  const out: string[] = [];
  for (let year = 1970; year < 1975; year++) {
  for (let month = 1; month < 13; month++) {
    const date = Temporal.PlainDateTime.from({
      year,
      month,
      day: 1, hour: 12, minute: 34
    });
    out.push(`${date.monthCode.endsWith("L")}`);
  }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_monthsInYear_basic_2() {
  return (new Temporal.PlainDateTime(1234, 8, 23, 5, 30, 13)).monthsInYear;
}

export function Temporal_PlainDateTime_prototype_nanosecond_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2026, 3, 6, 12, 34, 56, 987, 654, 321);
  out.push(`${instance.nanosecond}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_round_negative_time(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1938, 4, 24, 22, 13, 20);
  const roundedDown = new Temporal.PlainDateTime(1938, 4, 24, 22, 0, 0);
  const roundedUp = new Temporal.PlainDateTime(1938, 4, 24, 23, 0, 0);
  out.push(`${instance.round({ smallestUnit: "hour", roundingIncrement: 1, roundingMode: "halfCeil" })}`);
  out.push(`${instance.round({ smallestUnit: "hour", roundingIncrement: 1, roundingMode: "halfFloor" })}`);
  out.push(`${instance.round({ smallestUnit: "hour", roundingIncrement: 1, roundingMode: "halfExpand" })}`);
  out.push(`${instance.round({ smallestUnit: "hour", roundingIncrement: 1, roundingMode: "halfTrunc" })}`);
  out.push(`${instance.round({ smallestUnit: "hour", roundingIncrement: 1, roundingMode: "halfEven" })}`);
  out.push(`${instance.round({ smallestUnit: "hour", roundingIncrement: 1, roundingMode: "ceil" })}`);
  out.push(`${instance.round({ smallestUnit: "hour", roundingIncrement: 1, roundingMode: "floor" })}`);
  out.push(`${instance.round({ smallestUnit: "hour", roundingIncrement: 1, roundingMode: "expand" })}`);
  out.push(`${instance.round({ smallestUnit: "hour", roundingIncrement: 1, roundingMode: "trunc" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_round_rounding_direction(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(-99, 12, 15, 12, 0, 0, 500);
  out.push(`${instance.round({ smallestUnit: "second", roundingMode: "floor" })}`);
  out.push(`${instance.round({ smallestUnit: "second", roundingMode: "trunc" })}`);
  out.push(`${instance.round({ smallestUnit: "second", roundingMode: "ceil" })}`);
  out.push(`${instance.round({ smallestUnit: "second", roundingMode: "halfExpand" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_round_roundingincrement_one_day(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(1976, 11, 18, 14, 23, 30, 123, 456, 789);
  out.push(`${dt.round({ smallestUnit: "day", roundingIncrement: 1 })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_round_roundingincrement_out_of_range_2(): void {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 5);
  const got = datetime.round({ smallestUnit: "nanoseconds", roundingIncrement: -1 });
}

export function Temporal_PlainDateTime_prototype_round_roundingincrement_out_of_range_3(): void {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 5);
  const got = datetime.round({ smallestUnit: "nanoseconds", roundingIncrement: 0 });
}

export function Temporal_PlainDateTime_prototype_round_roundingincrement_undefined_2(): string {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const implicit = datetime.round({ smallestUnit: 'second' });
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_round_roundingmode_basic(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(1976, 11, 18, 14, 23, 30, 123, 456, 789);
  out.push(`${dt.round({ smallestUnit: "hour", roundingIncrement: 4 })}`);
  out.push(`${dt.round({ smallestUnit: "minute", roundingIncrement: 15 })}`);
  out.push(`${dt.round({ smallestUnit: "second", roundingIncrement: 30 })}`);
  out.push(`${dt.round({ smallestUnit: "millisecond", roundingIncrement: 10 })}`);
  out.push(`${dt.round({ smallestUnit: "microsecond", roundingIncrement: 10 })}`);
  out.push(`${dt.round({ smallestUnit: "nanosecond", roundingIncrement: 10 })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_round_roundingmode_undefined_2(): string {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const implicit1 = datetime.round({ smallestUnit: "microsecond" });
  return `${implicit1}`;
}

export function Temporal_PlainDateTime_prototype_round_roundingmode_undefined_4(): string {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const implicit2 = datetime.round({ smallestUnit: "millisecond" });
  return `${implicit2}`;
}

export function Temporal_PlainDateTime_prototype_round_roundingmode_undefined_6(): string {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const implicit3 = datetime.round({ smallestUnit: "second" });
  return `${implicit3}`;
}

export function Temporal_PlainDateTime_prototype_second_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2026, 3, 6, 12, 34, 56, 987, 654, 321);
  out.push(`${instance.second}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_argument_object(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  out.push(`${dt.since({ year: 2019, month: 10, day: 29, hour: 10 })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1976, 11, 18, 15, 23);
  const validStrings = [
  "1976-11-18T15:23+00",
  "1976-11-18T15:23+00:00",
  "1976-11-18T15:23+00:00:00,0",
  "1976-11-18T15:23+00:00:00.000000000",
  "1976-11-18T15:23+0000",
  "1976-11-18T15:23+000000,0",
  "1976-11-18T15:23+000000.000000000",
  "1976-11-18T15:23+00:00[UTC]",
  "1976-11-18T15:23+00:00[!UTC]",
  "1976-11-18T15:23+01[Europe/Vienna]",
  "1976-11-18T15:23-02:30[America/St_Johns]",
  "1976-11-18T15:23-02:30:00,0[America/St_Johns]",
  "1976-11-18T15:23-02:30:00.000000000[America/St_Johns]",
  "1976-11-18T15:23-0230[America/St_Johns]",
  "1976-11-18T15:23-023000,0[America/St_Johns]",
  "1976-11-18T15:23-023000.000000000[America/St_Johns]",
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

export function Temporal_PlainDateTime_prototype_since_argument_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1976, 11, 18, 15, 23);
  const validStrings = [
  "-271821-04-19T00:00:00.000000001",
  "-271821-04-20",
  "+275760-09-13",
  "+275760-09-13T23:59:59.999999999",
];
  for (const arg of validStrings) {
  instance.since(arg);
}
  const invalidStrings = [
  "-271821-04-19",
  "-271821-04-19T00:00",
  "+275760-09-14",
  "+275760-09-14T00:00",
];
  for (const arg of invalidStrings) {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_argument_string(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  out.push(`${dt.since("2019-10-29T10:46:38.271986102")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_balance_negative_duration(): string {
  const out: string[] = [];
  const earlier1 = new Temporal.PlainDateTime(2000, 5, 2, 9);
  const later1 = new Temporal.PlainDateTime(2000, 5, 5, 10);
  const result1 = later1.since(earlier1, { largestUnit: 'day' });
  out.push(`${result1}`);
  const earlier2 = new Temporal.PlainDateTime(2000, 5, 2, 10);
  const later2 = new Temporal.PlainDateTime(2000, 5, 5, 9);
  const result2 = later2.since(earlier2, { largestUnit: 'day' });
  out.push(`${result2}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_balance_negative_time_units(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(1996, 5, 2, 1, 1, 1, 1, 1, 1);
  const result1 = datetime.since(new Temporal.PlainDateTime(1996, 5, 2, 0, 0, 0, 0, 0, 2));
  out.push(`${result1}`);
  const result2 = datetime.since(new Temporal.PlainDateTime(1996, 5, 2, 0, 0, 0, 0, 2));
  out.push(`${result2}`);
  const result3 = datetime.since(new Temporal.PlainDateTime(1996, 5, 2, 0, 0, 0, 2));
  out.push(`${result3}`);
  const result4 = datetime.since(new Temporal.PlainDateTime(1996, 5, 2, 0, 0, 2));
  out.push(`${result4}`);
  const result5 = datetime.since(new Temporal.PlainDateTime(1996, 5, 2, 0, 2));
  out.push(`${result5}`);
  const result6 = datetime.since(new Temporal.PlainDateTime(1996, 5, 2, 2));
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_blank_result(): string {
  const out: string[] = [];
  const d1 = new Temporal.PlainDateTime(2025, 8, 22, 13, 52);
  const d2 = new Temporal.PlainDateTime(2025, 8, 22, 13, 52);
  const result = d1.since(d2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_bubble_time_unit(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2025, 6, 14);
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 14);
  const result = later.since(earlier, {
    largestUnit: "hours",
    smallestUnit: "hours",
    roundingIncrement: 12,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 35);
  const result = later.since(earlier, {
    largestUnit: "minutes",
    smallestUnit: "minutes",
    roundingIncrement: 30,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 59, 35);
  const result = later.since(earlier, {
    largestUnit: "seconds",
    smallestUnit: "seconds",
    roundingIncrement: 30,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 59, 59, 650);
  const result = later.since(earlier, {
    largestUnit: "milliseconds",
    smallestUnit: "milliseconds",
    roundingIncrement: 500,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 59, 59, 999, 650);
  const result = later.since(earlier, {
    largestUnit: "microseconds",
    smallestUnit: "microseconds",
    roundingIncrement: 500,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 59, 59, 999, 999, 650);
  const result = later.since(earlier, {
    largestUnit: "nanoseconds",
    smallestUnit: "nanoseconds",
    roundingIncrement: 500,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_largestunit_undefined_2(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2001, 6, 3, 13, 35, 57, 987, 654, 321);
  const implicit = later.since(earlier, {});
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_since_largestunit(): string {
  const out: string[] = [];
  const lastFeb20 = new Temporal.PlainDateTime(2020, 2, 20, 5, 45, 20);
  const lastFeb21 = new Temporal.PlainDateTime(2021, 2, 21, 17, 18, 57);
  out.push(`${lastFeb21.since(lastFeb20)}`);
  out.push(`${lastFeb21.since(lastFeb20, { largestUnit: 'months' })}`);
  out.push(`${lastFeb21.since(lastFeb20, { largestUnit: 'years' })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_leap_second_1(): string {
  const instance = new Temporal.PlainDateTime(2016, 12, 31, 23, 59, 59);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.since(arg);
  return `${result1}`;
}

export function Temporal_PlainDateTime_prototype_since_no_unnecessary_units(): string {
  const out: string[] = [];
  const feb2 = new Temporal.PlainDateTime(2020, 2, 2, 0, 0);
  const feb28 = new Temporal.PlainDateTime(2021, 2, 28, 0, 0);
  out.push(`${feb28.since(feb2)}`);
  out.push(`${feb28.since(feb2, { largestUnit: "months" })}`);
  out.push(`${feb28.since(feb2, { largestUnit: "years" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_options_empty_1(): string {
  const feb20 = new Temporal.PlainDateTime(2020, 2, 1, 0, 0);
  const feb21 = new Temporal.PlainDateTime(2021, 2, 1, 0, 0);
  return `${feb21.since(feb20, {})}`;
}

export function Temporal_PlainDateTime_prototype_since_options_undefined_6() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = later.since(earlier);
  return implicit.years;
}

export function Temporal_PlainDateTime_prototype_since_options_undefined_7() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = later.since(earlier);
  return implicit.months;
}

export function Temporal_PlainDateTime_prototype_since_options_undefined_8() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = later.since(earlier);
  return implicit.weeks;
}

export function Temporal_PlainDateTime_prototype_since_options_undefined_9() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = later.since(earlier);
  return implicit.days;
}

export function Temporal_PlainDateTime_prototype_since_options_undefined_10() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = later.since(earlier);
  return implicit.nanoseconds;
}

export function Temporal_PlainDateTime_prototype_since_returns_days(): string {
  const out: string[] = [];
  const feb_1_2020 = new Temporal.PlainDateTime(2020, 2, 1, 0, 0);
  const feb_1_2021 = new Temporal.PlainDateTime(2021, 2, 1, 0, 0);
  out.push(`${feb_1_2021.since(feb_1_2020)}`);
  out.push(`${feb_1_2021.since(feb_1_2020, { largestUnit: "auto" })}`);
  out.push(`${feb_1_2021.since(feb_1_2020, { largestUnit: "days" })}`);
  const dt = new Temporal.PlainDateTime(2020, 2, 1, 0, 0, 0, 0, 0, 1);
  out.push(`${dt.since(feb_1_2020)}`);
  out.push(`${feb_1_2021.since(dt)}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_round_cross_unit_boundary(): string {
  const out: string[] = [];
  {
  const earlier = new Temporal.PlainDateTime(2022, 1, 1);
  const later = new Temporal.PlainDateTime(2023, 12, 25);
  const duration = earlier.since(later, { largestUnit: "years", smallestUnit: "months", roundingMode: "expand" });
  out.push(`${duration}`);
}
  {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2);
  const later = new Temporal.PlainDateTime(2000, 5, 2, 1, 59, 59);
  const duration = earlier.since(later, { largestUnit: "hours", smallestUnit: "minutes", roundingMode: "expand" });
  out.push(`${duration}`);
}
  {
  const earlier = new Temporal.PlainDateTime(1970, 1, 1);
  const later = new Temporal.PlainDateTime(1971, 12, 31, 23, 59, 59, 999, 999, 999);
  const duration = earlier.since(later, { largestUnit: "years", smallestUnit: "microseconds", roundingMode: "expand" });
  out.push(`${duration}`);
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_round_negative_duration(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12);
  const later = new Temporal.PlainDateTime(2000, 5, 5);
  const result = later.since(earlier, { smallestUnit: "day", roundingIncrement: 2 });
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_round_relative_to_receiver(): string {
  const out: string[] = [];
  const dt1 = new Temporal.PlainDateTime(2019, 1, 1);
  const dt2 = new Temporal.PlainDateTime(2020, 7, 2);
  out.push(`${dt2.since(dt1, { smallestUnit: "years", roundingMode: "halfExpand" })}`);
  out.push(`${dt1.since(dt2, { smallestUnit: "years", roundingMode: "halfExpand" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_rounding_at_limits(): string {
  const out: string[] = [];
  const min = new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 0, 0, 1);
  const max = new Temporal.PlainDateTime(275760, 9, 13, 23, 59, 59, 999, 999, 999);
  const largestUnit = "day";
  out.push(`${max.since(min, { largestUnit, smallestUnit: "hour" })}`);
  out.push(`${min.since(max, { largestUnit, smallestUnit: "hour" })}`);
  out.push(`${max.since(min, { largestUnit, smallestUnit: "hour", roundingMode: "ceil" })}`);
  out.push(`${min.since(max, { largestUnit, smallestUnit: "hour", roundingMode: "floor" })}`);
  out.push(`${max.since(min, { largestUnit, smallestUnit: "minute" })}`);
  out.push(`${min.since(max, { largestUnit, smallestUnit: "minute" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_rounding_near_minimum_date(): string {
  const out: string[] = [];
  const dt1 = new Temporal.PlainDateTime(-271821, 5, 19, 0, 0, 0);
  const dt2 = new Temporal.PlainDateTime(-271821, 5, 18, 0, 0, 0);
  const result = dt1.since(dt2, {
  largestUnit: "year",
  smallestUnit: "day",
  roundingIncrement: 2,
  roundingMode: "expand",
});
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_roundingincrement_basic(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2019, 1, 8, 8, 22, 36, 123, 456, 789);
  const later = new Temporal.PlainDateTime(2021, 9, 7, 12, 39, 40, 987, 654, 321);
  out.push(`${later.since(earlier, { smallestUnit: "hours", roundingIncrement: 3, roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "minutes", roundingIncrement: 30, roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds", roundingIncrement: 15, roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "milliseconds", roundingIncrement: 10, roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "microseconds", roundingIncrement: 10, roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "nanoseconds", roundingIncrement: 10, roundingMode: "halfExpand" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_roundingincrement_out_of_range_2(): void {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 5);
  const got = later.since(earlier, { roundingIncrement: -1 });
}

export function Temporal_PlainDateTime_prototype_since_roundingincrement_out_of_range_3(): void {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 5);
  const got = later.since(earlier, { roundingIncrement: 0 });
}

export function Temporal_PlainDateTime_prototype_since_roundingincrement_undefined_2(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2001, 6, 3, 13, 35, 57, 988, 655, 322);
  const implicit = later.since(earlier, {});
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_half_boundary_1() {
  const yearEarlier1 = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 0, 0);
  const yearLater = new Temporal.PlainDateTime(2020, 7, 2, 0, 0, 0, 0, 0, 0);
  return yearEarlier1.until(yearLater).total({ unit: "years", relativeTo: yearEarlier1 });
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_half_boundary_3() {
  const monthEarlier1 = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 0, 0);
  const monthLater = new Temporal.PlainDateTime(2019, 2, 15, 0, 0, 0, 0, 0, 0);
  return monthEarlier1.until(monthLater).total({ unit: "months", relativeTo: monthEarlier1 });
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_half_boundary_5() {
  const weekStart = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 0, 0);
  const weekLater1 = new Temporal.PlainDateTime(2019, 1, 11, 12, 0, 0, 0, 0, 0);
  return weekStart.until(weekLater1).total({ unit: "weeks", relativeTo: weekStart });
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_half_boundary_7() {
  const dayStart = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 0, 0);
  const dayLater1 = new Temporal.PlainDateTime(2019, 1, 2, 12, 0, 0, 0, 0, 0);
  return dayStart.until(dayLater1).total({ unit: "days", relativeTo: dayStart });
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_half_boundary_9() {
  const hourStart = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 0, 0);
  const hourLater1 = new Temporal.PlainDateTime(2019, 1, 1, 1, 30, 0, 0, 0, 0);
  return hourStart.until(hourLater1).total({ unit: "hours", relativeTo: hourStart });
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_half_boundary_11() {
  const minStart = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 0, 0);
  const minLater1 = new Temporal.PlainDateTime(2019, 1, 1, 0, 1, 30, 0, 0, 0);
  return minStart.until(minLater1).total({ unit: "minutes", relativeTo: minStart });
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_half_boundary_13() {
  const secStart = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 0, 0);
  const secLater1 = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 1, 500, 0, 0);
  return secStart.until(secLater1).total({ unit: "seconds", relativeTo: secStart });
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_half_boundary_15() {
  const msStart = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 0, 0);
  const msLater1 = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 1, 500, 0);
  return msStart.until(msLater1).total({ unit: "milliseconds", relativeTo: msStart });
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_half_boundary_17() {
  const usStart = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 0, 0);
  const usLater1 = new Temporal.PlainDateTime(2019, 1, 1, 0, 0, 0, 0, 1, 500);
  return usStart.until(usLater1).total({ unit: "microseconds", relativeTo: usStart });
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_halfexpand_default_changes(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2019, 1, 8, 8, 22, 36, 123, 456, 789);
  const later = new Temporal.PlainDateTime(2021, 9, 7, 12, 39, 40, 987, 654, 321);
  out.push(`${later.since(earlier, { smallestUnit: "years", roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "months", roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "weeks", roundingMode: "halfExpand" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_trunc_is_default(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2019, 1, 8, 8, 22, 36, 123, 456, 789);
  const later = new Temporal.PlainDateTime(2021, 9, 7, 12, 39, 40, 987, 654, 321);
  out.push(`${later.since(earlier, { smallestUnit: "minutes" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "seconds" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_undefined_2(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 3, 13, 35, 57, 123, 987, 500);
  const implicit1 = later.since(earlier, { smallestUnit: "microsecond" });
  return `${implicit1}`;
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_undefined_4(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 3, 13, 35, 57, 123, 987, 500);
  const implicit2 = later.since(earlier, { smallestUnit: "millisecond" });
  return `${implicit2}`;
}

export function Temporal_PlainDateTime_prototype_since_roundingmode_undefined_6(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 3, 13, 35, 57, 123, 987, 500);
  const implicit3 = later.since(earlier, { smallestUnit: "second" });
  return `${implicit3}`;
}

export function Temporal_PlainDateTime_prototype_since_smallestunit_undefined_2(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 3, 13, 35, 57, 987, 654, 321);
  const implicit = later.since(earlier, {});
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_since_subseconds(): string {
  const out: string[] = [];
  const feb20 = new Temporal.PlainDateTime(2020, 2, 1, 0, 0);
  const feb21 = new Temporal.PlainDateTime(2020, 2, 2, 0, 0, 0, 250, 250, 250);
  out.push(`${feb21.since(feb20, { largestUnit: "milliseconds" })}`);
  out.push(`${feb21.since(feb20, { largestUnit: "microseconds" })}`);
  out.push(`${feb21.since(feb20, { largestUnit: "nanoseconds" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_weeks_months_mutually_exclusive(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const laterDateTime = dt.add({ days: 42, hours: 3 });
  out.push(`${laterDateTime.since(dt, { largestUnit: "weeks" })}`);
  out.push(`${laterDateTime.since(dt, { largestUnit: "months" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_since_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07",
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_ambiguous_date(): string {
  const out: string[] = [];
  const mar31 = new Temporal.PlainDateTime(2020, 3, 31, 15, 0);
  out.push(`${mar31.subtract({ months: 1 })}`);
  out.push(`${mar31.subtract({ months: 1 }, { overflow: "constrain" })}`);
  try { const got = mar31.subtract({ months: 1 }, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_argument_duration(): string {
  const out: string[] = [];
  const jan31 = new Temporal.PlainDateTime(2020, 1, 31, 15, 0);
  const subtractWithDuration = jan31.subtract(new Temporal.Duration(0, 1, 0, 0, 0, 1));
  out.push(`${subtractWithDuration}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_argument_invalid_property_1(): void {
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 15, 30, 45, 987, 654, 321);
  const got = instance.subtract({});
}

export function Temporal_PlainDateTime_prototype_subtract_argument_not_object_4(): void {
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 15, 30, 45, 987, 654, 321);
  const got = instance.subtract("");
}

export function Temporal_PlainDateTime_prototype_subtract_argument_string_fractional_units_rounding_mode(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2);
  out.push(`${datetime.subtract("PT1.03125H")}`);
  out.push(`${datetime.subtract("-PT1.03125H")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  const resultHours = instance.subtract("-PT24.567890123H");
  out.push(`${resultHours}`);
  const resultMinutes = instance.subtract("-PT1440.567890123M");
  out.push(`${resultMinutes}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_argument_string(): string {
  const out: string[] = [];
  const instance = Temporal.PlainDateTime.from({ year: 2000, month: 5, day: 2, minute: 34, second: 56, millisecond: 987, microsecond: 654, nanosecond: 321 });
  const result = instance.subtract("P3D");
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_balance_negative_time_units(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(1996, 5, 2, 1, 1, 1, 1, 1, 1);
  const result1 = datetime.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 2));
  out.push(`${result1}`);
  const result2 = datetime.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 2));
  out.push(`${result2}`);
  const result3 = datetime.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 2));
  out.push(`${result3}`);
  const result4 = datetime.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 2));
  out.push(`${result4}`);
  const result5 = datetime.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 2));
  out.push(`${result5}`);
  const result6 = datetime.subtract(new Temporal.Duration(0, 0, 0, 0, 2));
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_blank_duration(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(2025, 8, 22, 14, 1);
  const blank = new Temporal.Duration();
  const result = dt.subtract(blank);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_hour_overflow(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(2019, 10, 29, 10, 46, 38, 271, 986, 102);
  const later = new Temporal.PlainDateTime(2020, 5, 31, 23, 12, 38, 271, 986, 102);
  out.push(`${dt.subtract({ hours: 12 })}`);
  out.push(`${dt.add({ hours: -12 })}`);
  out.push(`${later.subtract({ hours: -2 })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_negative_duration(): string {
  const out: string[] = [];
  const jan31 = new Temporal.PlainDateTime(2020, 1, 31, 15, 0);
  out.push(`${jan31.subtract({ minutes: -30 })}`);
  out.push(`${jan31.subtract({ seconds: -30 })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_options_empty_1(): string {
  const jan31 = new Temporal.PlainDateTime(2020, 1, 31, 15, 0);
  return `${jan31.subtract({ months: 2 }, {})}`;
}

export function Temporal_PlainDateTime_prototype_subtract_overflow_subtracting_months_from_min_year(): string {
  const out: string[] = [];
  const minYear = new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 0, 0, 1);
  const duration = new Temporal.Duration(0, 5432, 5432, 0, 0, 0, 0, 0, 0, 0);
  try { const got = minYear.subtract(duration); out.push("no"); } catch (e) { out.push("thrown"); }
  const maxYear = new Temporal.PlainDateTime(275760, 1, 1);
  try { const got = maxYear.subtract(duration.negated()); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_overflow_undefined_2(): string {
  const datetime = new Temporal.PlainDateTime(2000, 5, 31, 12);
  const duration = new Temporal.Duration(3, 1);
  const implicit = datetime.subtract(duration, {});
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_subtract_subtract_large_subseconds(): string {
  const out: string[] = [];
  const pdt1 = new Temporal.PlainDateTime(2020, 2, 29, 0, 57, 27, 747, 612, 578);
  out.push(`${pdt1.subtract(Temporal.Duration.from({nanoseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${pdt1.subtract(Temporal.Duration.from({nanoseconds: Number.MIN_SAFE_INTEGER}))}`);
  out.push(`${pdt1.subtract(Temporal.Duration.from({microseconds: Number.MAX_SAFE_INTEGER}))}`);
  out.push(`${pdt1.subtract(Temporal.Duration.from({microseconds: Number.MIN_SAFE_INTEGER}))}`);
  try { const got = pdt1.subtract(Temporal.Duration.from({milliseconds: Number.MAX_SAFE_INTEGER})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.subtract(Temporal.Duration.from({milliseconds: Number.MIN_SAFE_INTEGER})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.subtract(Temporal.Duration.from({seconds: Number.MAX_SAFE_INTEGER})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.subtract(Temporal.Duration.from({seconds: Number.MIN_SAFE_INTEGER})); out.push("no"); } catch (e) { out.push("thrown"); }
  const bigNumber = 9007199254740990976;
  out.push(`${pdt1.subtract(Temporal.Duration.from({nanoseconds: bigNumber}))}`);
  out.push(`${pdt1.subtract(Temporal.Duration.from({nanoseconds: -bigNumber}))}`);
  try { const got = pdt1.subtract(Temporal.Duration.from({microseconds: bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.subtract(Temporal.Duration.from({microseconds: -bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.subtract(Temporal.Duration.from({milliseconds: bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt1.subtract(Temporal.Duration.from({milliseconds: -bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  const pdt2 = new Temporal.PlainDateTime(0, 1, 1);
  out.push(`${pdt2.subtract(Temporal.Duration.from({nanoseconds: bigNumber}))}`);
  out.push(`${pdt2.subtract(Temporal.Duration.from({nanoseconds: -bigNumber}))}`);
  try { const got = pdt2.subtract(Temporal.Duration.from({microseconds: bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt2.subtract(Temporal.Duration.from({microseconds: -bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt2.subtract(Temporal.Duration.from({milliseconds: bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = pdt2.subtract(Temporal.Duration.from({milliseconds: -bigNumber})); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_subtract_throws_if_duration_days_too_large(): string {
  const out: string[] = [];
  const secondsPerDay = 24 * 60 * 60;
  const maxSeconds = 2 ** 53 - 1;
  const maxDays = Math.trunc(maxSeconds / secondsPerDay);
  const maxHours = Math.trunc(((maxSeconds / secondsPerDay) % 1) * 24);
  let d = new Temporal.Duration(0, 0, 0, toI64(-maxDays), toI64(-maxHours));
  let pdt = new Temporal.PlainDateTime(1970, 1, 1, toI64(24 - maxHours));
  try { const got = pdt.subtract(d); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toJSON_year_format(): string {
  const out: string[] = [];
  let instance = new Temporal.PlainDateTime(-100000, 12, 3, 4, 56, 7, 890);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(-10000, 4, 5, 6, 7, 8, 910);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(-9999, 6, 7, 8, 9, 10, 987);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(-1000, 8, 9, 10, 9, 8, 765);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(-999, 10, 9, 8, 7, 6, 543);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(-1, 8, 7, 6, 54, 32, 100);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(0, 6, 5, 4, 32, 10, 123);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(1, 4, 3, 21, 0, 12, 345);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(999, 2, 10, 12, 34, 56, 789);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(1000, 1, 23, 4, 56, 7, 890);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(9999, 4, 5, 6, 7, 8, 910);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(10000, 6, 7, 8, 9, 10, 987);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDateTime(100000, 8, 9, 10, 9, 8, 765);
  out.push(`${instance.toJSON()}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toPlainDate_basic(): string {
  const out: string[] = [];
  let d1 = new Temporal.PlainDateTime(2021, 12, 11, 1, 2, 3, 4, 5, 6);
  out.push(`${d1.toPlainDate()}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toPlainDate_limits(): string {
  const out: string[] = [];
  const min = Temporal.PlainDateTime.from('-271821-04-19T00:00:00.000000001');
  out.push(`${min.toPlainDate()}`);
  const max = Temporal.PlainDateTime.from('+275760-09-13T23:59:59.999999999');
  out.push(`${max.toPlainDate()}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toPlainTime_basic(): string {
  const out: string[] = [];
  const plainDateTime = Temporal.PlainDateTime.from("2020-02-12T11:42:56.987654321+01:00[Europe/Amsterdam]");
  out.push(`${plainDateTime.toPlainTime()}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_fractionalseconddigits_negative(): string {
  const out: string[] = [];
  const pdt = new Temporal.PlainDateTime(1938, 4, 24, 22, 13, 19, 999, 999);
  out.push(`${pdt.toString()}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_fractionalseconddigits_number(): string {
  const out: string[] = [];
  const fewSeconds = new Temporal.PlainDateTime(1976, 2, 4, 5, 3, 1);
  const zeroSeconds = new Temporal.PlainDateTime(1976, 11, 18, 15, 23);
  const wholeSeconds = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30);
  const subSeconds = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 400);
  out.push(`${fewSeconds.toString({ fractionalSecondDigits: 0 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 0 })}`);
  out.push(`${zeroSeconds.toString({ fractionalSecondDigits: 1 })}`);
  out.push(`${zeroSeconds.toString({ fractionalSecondDigits: 2 })}`);
  out.push(`${wholeSeconds.toString({ fractionalSecondDigits: 2 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 2 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 3 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 4 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 5 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 6 })}`);
  out.push(`${zeroSeconds.toString({ fractionalSecondDigits: 7 })}`);
  out.push(`${wholeSeconds.toString({ fractionalSecondDigits: 7 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 7 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 8 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 9 })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_fractionalseconddigits_out_of_range_2(): void {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 650, 0);
  const got = datetime.toString({ fractionalSecondDigits: -1 });
}

export function Temporal_PlainDateTime_prototype_toString_fractionalseconddigits_out_of_range_3(): void {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 650, 0);
  const got = datetime.toString({ fractionalSecondDigits: 10 });
}

export function Temporal_PlainDateTime_prototype_toString_options_object_1() {
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  const result1 = instance.toString({});
  return result1;
}

export function Temporal_PlainDateTime_prototype_toString_rounding_direction(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(-99, 12, 15, 12, 0, 0, 500);
  out.push(`${instance.toString({ smallestUnit: "second", roundingMode: "floor" })}`);
  out.push(`${instance.toString({ smallestUnit: "second", roundingMode: "trunc" })}`);
  out.push(`${instance.toString({ smallestUnit: "second", roundingMode: "ceil" })}`);
  out.push(`${instance.toString({ smallestUnit: "second", roundingMode: "halfExpand" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_rounding_edge_of_range(): string {
  const out: string[] = [];
  const start = new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 1);
  try { const got = start.toString({ smallestUnit: "second" }); out.push("no"); } catch (e) { out.push("thrown"); }
  const end = new Temporal.PlainDateTime(275760, 9, 13, 23, 59, 59, 999);
  try { const got = end.toString({ smallestUnit: "second", roundingMode: "halfExpand" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_ceil(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const result1 = datetime.toString({ smallestUnit: "microsecond", roundingMode: "ceil" });
  out.push(`${result1}`);
  const result2 = datetime.toString({ fractionalSecondDigits: 6, roundingMode: "ceil" });
  out.push(`${result2}`);
  const result3 = datetime.toString({ smallestUnit: "millisecond", roundingMode: "ceil" });
  out.push(`${result3}`);
  const result4 = datetime.toString({ fractionalSecondDigits: 3, roundingMode: "ceil" });
  out.push(`${result4}`);
  const result5 = datetime.toString({ smallestUnit: "second", roundingMode: "ceil" });
  out.push(`${result5}`);
  const result6 = datetime.toString({ fractionalSecondDigits: 0, roundingMode: "ceil" });
  out.push(`${result6}`);
  const result7 = datetime.toString({ smallestUnit: "minute", roundingMode: "ceil" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_expand(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const result1 = datetime.toString({ smallestUnit: "microsecond", roundingMode: "expand" });
  out.push(`${result1}`);
  const result2 = datetime.toString({ fractionalSecondDigits: 6, roundingMode: "expand" });
  out.push(`${result2}`);
  const result3 = datetime.toString({ smallestUnit: "millisecond", roundingMode: "expand" });
  out.push(`${result3}`);
  const result4 = datetime.toString({ fractionalSecondDigits: 3, roundingMode: "expand" });
  out.push(`${result4}`);
  const result5 = datetime.toString({ smallestUnit: "second", roundingMode: "expand" });
  out.push(`${result5}`);
  const result6 = datetime.toString({ fractionalSecondDigits: 0, roundingMode: "expand" });
  out.push(`${result6}`);
  const result7 = datetime.toString({ smallestUnit: "minute", roundingMode: "expand" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_floor(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const result1 = datetime.toString({ smallestUnit: "microsecond", roundingMode: "floor" });
  out.push(`${result1}`);
  const result2 = datetime.toString({ fractionalSecondDigits: 6, roundingMode: "floor" });
  out.push(`${result2}`);
  const result3 = datetime.toString({ smallestUnit: "millisecond", roundingMode: "floor" });
  out.push(`${result3}`);
  const result4 = datetime.toString({ fractionalSecondDigits: 3, roundingMode: "floor" });
  out.push(`${result4}`);
  const result5 = datetime.toString({ smallestUnit: "second", roundingMode: "floor" });
  out.push(`${result5}`);
  const result6 = datetime.toString({ fractionalSecondDigits: 0, roundingMode: "floor" });
  out.push(`${result6}`);
  const result7 = datetime.toString({ smallestUnit: "minute", roundingMode: "floor" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_halfCeil(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const result1 = datetime.toString({ smallestUnit: "microsecond", roundingMode: "halfCeil" });
  out.push(`${result1}`);
  const result2 = datetime.toString({ fractionalSecondDigits: 6, roundingMode: "halfCeil" });
  out.push(`${result2}`);
  const result3 = datetime.toString({ smallestUnit: "millisecond", roundingMode: "halfCeil" });
  out.push(`${result3}`);
  const result4 = datetime.toString({ fractionalSecondDigits: 3, roundingMode: "halfCeil" });
  out.push(`${result4}`);
  const result5 = datetime.toString({ smallestUnit: "second", roundingMode: "halfCeil" });
  out.push(`${result5}`);
  const result6 = datetime.toString({ fractionalSecondDigits: 0, roundingMode: "halfCeil" });
  out.push(`${result6}`);
  const result7 = datetime.toString({ smallestUnit: "minute", roundingMode: "halfCeil" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_halfEven(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const result1 = datetime.toString({ smallestUnit: "microsecond", roundingMode: "halfEven" });
  out.push(`${result1}`);
  const result2 = datetime.toString({ fractionalSecondDigits: 6, roundingMode: "halfEven" });
  out.push(`${result2}`);
  const result3 = datetime.toString({ smallestUnit: "millisecond", roundingMode: "halfEven" });
  out.push(`${result3}`);
  const result4 = datetime.toString({ fractionalSecondDigits: 3, roundingMode: "halfEven" });
  out.push(`${result4}`);
  const result5 = datetime.toString({ smallestUnit: "second", roundingMode: "halfEven" });
  out.push(`${result5}`);
  const result6 = datetime.toString({ fractionalSecondDigits: 0, roundingMode: "halfEven" });
  out.push(`${result6}`);
  const result7 = datetime.toString({ smallestUnit: "minute", roundingMode: "halfEven" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_halfExpand(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const result1 = datetime.toString({ smallestUnit: "microsecond", roundingMode: "halfExpand" });
  out.push(`${result1}`);
  const result2 = datetime.toString({ fractionalSecondDigits: 6, roundingMode: "halfExpand" });
  out.push(`${result2}`);
  const result3 = datetime.toString({ smallestUnit: "millisecond", roundingMode: "halfExpand" });
  out.push(`${result3}`);
  const result4 = datetime.toString({ fractionalSecondDigits: 3, roundingMode: "halfExpand" });
  out.push(`${result4}`);
  const result5 = datetime.toString({ smallestUnit: "second", roundingMode: "halfExpand" });
  out.push(`${result5}`);
  const result6 = datetime.toString({ fractionalSecondDigits: 0, roundingMode: "halfExpand" });
  out.push(`${result6}`);
  const result7 = datetime.toString({ smallestUnit: "minute", roundingMode: "halfExpand" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_halfFloor(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const result1 = datetime.toString({ smallestUnit: "microsecond", roundingMode: "halfFloor" });
  out.push(`${result1}`);
  const result2 = datetime.toString({ fractionalSecondDigits: 6, roundingMode: "halfFloor" });
  out.push(`${result2}`);
  const result3 = datetime.toString({ smallestUnit: "millisecond", roundingMode: "halfFloor" });
  out.push(`${result3}`);
  const result4 = datetime.toString({ fractionalSecondDigits: 3, roundingMode: "halfFloor" });
  out.push(`${result4}`);
  const result5 = datetime.toString({ smallestUnit: "second", roundingMode: "halfFloor" });
  out.push(`${result5}`);
  const result6 = datetime.toString({ fractionalSecondDigits: 0, roundingMode: "halfFloor" });
  out.push(`${result6}`);
  const result7 = datetime.toString({ smallestUnit: "minute", roundingMode: "halfFloor" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_halfTrunc(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const result1 = datetime.toString({ smallestUnit: "microsecond", roundingMode: "halfTrunc" });
  out.push(`${result1}`);
  const result2 = datetime.toString({ fractionalSecondDigits: 6, roundingMode: "halfTrunc" });
  out.push(`${result2}`);
  const result3 = datetime.toString({ smallestUnit: "millisecond", roundingMode: "halfTrunc" });
  out.push(`${result3}`);
  const result4 = datetime.toString({ fractionalSecondDigits: 3, roundingMode: "halfTrunc" });
  out.push(`${result4}`);
  const result5 = datetime.toString({ smallestUnit: "second", roundingMode: "halfTrunc" });
  out.push(`${result5}`);
  const result6 = datetime.toString({ fractionalSecondDigits: 0, roundingMode: "halfTrunc" });
  out.push(`${result6}`);
  const result7 = datetime.toString({ smallestUnit: "minute", roundingMode: "halfTrunc" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_trunc(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const result1 = datetime.toString({ smallestUnit: "microsecond", roundingMode: "trunc" });
  out.push(`${result1}`);
  const result2 = datetime.toString({ fractionalSecondDigits: 6, roundingMode: "trunc" });
  out.push(`${result2}`);
  const result3 = datetime.toString({ smallestUnit: "millisecond", roundingMode: "trunc" });
  out.push(`${result3}`);
  const result4 = datetime.toString({ fractionalSecondDigits: 3, roundingMode: "trunc" });
  out.push(`${result4}`);
  const result5 = datetime.toString({ smallestUnit: "second", roundingMode: "trunc" });
  out.push(`${result5}`);
  const result6 = datetime.toString({ fractionalSecondDigits: 0, roundingMode: "trunc" });
  out.push(`${result6}`);
  const result7 = datetime.toString({ smallestUnit: "minute", roundingMode: "trunc" });
  out.push(`${result7}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_undefined_2() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const implicit1 = datetime.toString({ smallestUnit: "microsecond" });
  return implicit1;
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_undefined_4() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const implicit2 = datetime.toString({ smallestUnit: "millisecond" });
  return implicit2;
}

export function Temporal_PlainDateTime_prototype_toString_roundingmode_undefined_6() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const implicit3 = datetime.toString({ smallestUnit: "second" });
  return implicit3;
}

export function Temporal_PlainDateTime_prototype_toString_smallestunit_undefined_2() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const implicit1 = datetime.toString({ fractionalSecondDigits: 6 });
  return implicit1;
}

export function Temporal_PlainDateTime_prototype_toString_smallestunit_undefined_4() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 123, 987, 500);
  const implicit2 = datetime.toString({ fractionalSecondDigits: 3 });
  return implicit2;
}

export function Temporal_PlainDateTime_prototype_toString_year_format(): string {
  const out: string[] = [];
  let instance = new Temporal.PlainDateTime(-100000, 12, 3, 4, 56, 7, 890);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(-10000, 4, 5, 6, 7, 8, 910);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(-9999, 6, 7, 8, 9, 10, 987);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(-1000, 8, 9, 10, 9, 8, 765);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(-999, 10, 9, 8, 7, 6, 543);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(-1, 8, 7, 6, 54, 32, 100);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(0, 6, 5, 4, 32, 10, 123);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(1, 4, 3, 21, 0, 12, 345);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(999, 2, 10, 12, 34, 56, 789);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(1000, 1, 23, 4, 56, 7, 890);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(9999, 4, 5, 6, 7, 8, 910);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(10000, 6, 7, 8, 9, 10, 987);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDateTime(100000, 8, 9, 10, 9, 8, 765);
  out.push(`${instance.toString()}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_basic_1() {
  const dt = new Temporal.PlainDateTime(2020, 1, 1, 0, 0);
  const zdt = dt.toZonedDateTime("UTC");
  return zdt.epochNanoseconds;
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_basic_3() {
  const dt = new Temporal.PlainDateTime(2020, 1, 1, 0, 0);
  const zdt = dt.toZonedDateTime("UTC");
  return zdt.timeZoneId;
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_fixed_offset_near_date_time_limits_1(): void {
  const minDt = new Temporal.PlainDateTime(-271821, 4, 19, 1, 0, 0, 0, 0, 0);
  const got = minDt.toZonedDateTime("+00");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_fixed_offset_near_date_time_limits_2(): void {
  const minDt = new Temporal.PlainDateTime(-271821, 4, 19, 1, 0, 0, 0, 0, 0);
  const got = minDt.toZonedDateTime("+01");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_fixed_offset_near_date_time_limits_3(): void {
  const minDt = new Temporal.PlainDateTime(-271821, 4, 19, 1, 0, 0, 0, 0, 0);
  const got = minDt.toZonedDateTime("-01");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_invalid_instant(): string {
  const out: string[] = [];
  const max = new Temporal.PlainDateTime(275760, 9, 13, 23, 59, 59, 999, 999, 999);
  const min = new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 0, 0, 1);
  try { const got = max.toZonedDateTime("UTC"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = min.toZonedDateTime("UTC"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_options_object_1() {
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  const result1 = instance.toZonedDateTime("UTC", {});
  return result1.epochNanoseconds;
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_plain_date_time_near_limits(): string {
  const out: string[] = [];
  {
  let dt = new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 0, 0, 1);
  try { const got = dt.toZonedDateTime("UTC"); out.push("no"); } catch (e) { out.push("thrown"); }
}
  {
  let dt = new Temporal.PlainDateTime(-271821, 4, 19, 1, 0, 0, 0, 0, 0);
  try { const got = dt.toZonedDateTime("UTC"); out.push("no"); } catch (e) { out.push("thrown"); }
}
  {
  let dt = new Temporal.PlainDateTime(275760, 9, 13, 0, 0, 0, 0, 0, 1);
  try { const got = dt.toZonedDateTime("UTC"); out.push("no"); } catch (e) { out.push("thrown"); }
}
  {
  let dt = new Temporal.PlainDateTime(275760, 9, 13, 1, 0, 0, 0, 0, 0);
  try { const got = dt.toZonedDateTime("UTC"); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_timezone_case_insensitive(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  const timeZone = 'uTc';
  const result = instance.toZonedDateTime(timeZone);
  out.push(`${result.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_timezone_string_datetime(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  let timeZone = "2021-08-19T17:30";
  try { const got = instance.toZonedDateTime(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
  [
  "2021-08-19T17:30-07:00:01",
  "2021-08-19T17:30-07:00:00",
  "2021-08-19T17:30-07:00:00.1",
  "2021-08-19T17:30-07:00:00.0",
  "2021-08-19T17:30-07:00:00.01",
  "2021-08-19T17:30-07:00:00.00",
  "2021-08-19T17:30-07:00:00.001",
  "2021-08-19T17:30-07:00:00.000",
  "2021-08-19T17:30-07:00:00.0001",
  "2021-08-19T17:30-07:00:00.0000",
  "2021-08-19T17:30-07:00:00.00001",
  "2021-08-19T17:30-07:00:00.00000",
  "2021-08-19T17:30-07:00:00.000001",
  "2021-08-19T17:30-07:00:00.000000",
  "2021-08-19T17:30-07:00:00.0000001",
  "2021-08-19T17:30-07:00:00.0000000",
  "2021-08-19T17:30-07:00:00.00000001",
  "2021-08-19T17:30-07:00:00.00000000",
  "2021-08-19T17:30-07:00:00.000000001",
  "2021-08-19T17:30-07:00:00.000000000",
].forEach((timeZone) => {
  try { const got = instance.toZonedDateTime(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  timeZone = "2021-08-19T17:30Z";
  const result1 = instance.toZonedDateTime(timeZone);
  out.push(`${result1.timeZoneId}`);
  timeZone = "2021-08-19T17:30-07:00";
  const result2 = instance.toZonedDateTime(timeZone);
  out.push(`${result2.timeZoneId}`);
  timeZone = "2021-08-19T17:30[UTC]";
  const result3 = instance.toZonedDateTime(timeZone);
  out.push(`${result3.timeZoneId}`);
  timeZone = "2021-08-19T17:30Z[UTC]";
  const result4 = instance.toZonedDateTime(timeZone);
  out.push(`${result4.timeZoneId}`);
  timeZone = "2021-08-19T17:30-07:00[UTC]";
  const result5 = instance.toZonedDateTime(timeZone);
  out.push(`${result5.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_timezone_string_leap_second(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  let timeZone = "2016-12-31T23:59:60+00:00[UTC]";
  const result = instance.toZonedDateTime(timeZone);
  out.push(`${result.timeZoneId}`);
  timeZone = "2021-08-19T17:30:45.123456789+23:59[+23:59:60]";
  try { const got = instance.toZonedDateTime(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_timezone_string_multiple_offsets(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  const timeZone = "2021-08-19T17:30:45.123456789-12:12[+01:46]";
  const result = instance.toZonedDateTime(timeZone);
  out.push(`${result.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_timezone_string_sub_minute_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1970, 1, 1);
  for (const timeZone of [
  "-12:12:59.9",
  "-12:12:59",
  "-121259",
  "+15:59:00",
  "-170100",
  "2021-08-19T17:30:45.123456789-12:12:59.9[-12:12:59.9]",
  "2021-08-19T17:30:45-12:12:59[-12:12:59]",
  "2021-08-19T17:30:45-121259[-121259]",
  "2021-08-19T17:30:45+15:59:00[+15:59:00]",
  "2021-08-19T17:30:45-170100[-170100]",
]) {
  try { const got = instance.toZonedDateTime(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_timezone_string_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31T17:45Z",
  "-000000-10-31T17:45+00:00[UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  invalidStrings.forEach((timeZone) => {
  try { const got = instance.toZonedDateTime(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_toZonedDateTime_timezone_string(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2000, 5, 2);
  ["UTC", "+01:30"].forEach((timeZone) => {
  const result = instance.toZonedDateTime(timeZone);
  out.push(`${result.timeZoneId}`);
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_argument_object(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  out.push(`${dt.until({ year: 2019, month: 10, day: 29, hour: 10 })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1976, 11, 18, 15, 23);
  const validStrings = [
  "1976-11-18T15:23+00",
  "1976-11-18T15:23+00:00",
  "1976-11-18T15:23+00:00:00,0",
  "1976-11-18T15:23+00:00:00.000000000",
  "1976-11-18T15:23+0000",
  "1976-11-18T15:23+000000,0",
  "1976-11-18T15:23+000000.000000000",
  "1976-11-18T15:23+00:00[UTC]",
  "1976-11-18T15:23+00:00[!UTC]",
  "1976-11-18T15:23+01[Europe/Vienna]",
  "1976-11-18T15:23-02:30[America/St_Johns]",
  "1976-11-18T15:23-02:30:00,0[America/St_Johns]",
  "1976-11-18T15:23-02:30:00.000000000[America/St_Johns]",
  "1976-11-18T15:23-0230[America/St_Johns]",
  "1976-11-18T15:23-023000,0[America/St_Johns]",
  "1976-11-18T15:23-023000.000000000[America/St_Johns]",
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

export function Temporal_PlainDateTime_prototype_until_argument_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1976, 11, 18, 15, 23);
  const validStrings = [
  "-271821-04-19T00:00:00.000000001",
  "-271821-04-20",
  "+275760-09-13",
  "+275760-09-13T23:59:59.999999999",
];
  for (const arg of validStrings) {
  instance.until(arg);
}
  const invalidStrings = [
  "-271821-04-19",
  "-271821-04-19T00:00",
  "+275760-09-14",
  "+275760-09-14T00:00",
];
  for (const arg of invalidStrings) {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_argument_string(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  out.push(`${dt.until("2019-10-29T10:46:38.271986102")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_balance_negative_duration(): string {
  const out: string[] = [];
  const earlier1 = new Temporal.PlainDateTime(2000, 5, 2, 9);
  const later1 = new Temporal.PlainDateTime(2000, 5, 5, 10);
  const result1 = later1.until(earlier1, { largestUnit: "day" });
  out.push(`${result1}`);
  const earlier2 = new Temporal.PlainDateTime(2000, 5, 2, 10);
  const later2 = new Temporal.PlainDateTime(2000, 5, 5, 9);
  const result2 = later2.until(earlier2, { largestUnit: "day" });
  out.push(`${result2}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_balance_negative_time_units(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(1996, 5, 2, 1, 1, 1, 1, 1, 1);
  const result1 = new Temporal.PlainDateTime(1996, 5, 2, 0, 0, 0, 0, 0, 2).until(datetime);
  out.push(`${result1}`);
  const result2 = new Temporal.PlainDateTime(1996, 5, 2, 0, 0, 0, 0, 2).until(datetime);
  out.push(`${result2}`);
  const result3 = new Temporal.PlainDateTime(1996, 5, 2, 0, 0, 0, 2).until(datetime);
  out.push(`${result3}`);
  const result4 = new Temporal.PlainDateTime(1996, 5, 2, 0, 0, 2).until(datetime);
  out.push(`${result4}`);
  const result5 = new Temporal.PlainDateTime(1996, 5, 2, 0, 2).until(datetime);
  out.push(`${result5}`);
  const result6 = new Temporal.PlainDateTime(1996, 5, 2, 2).until(datetime);
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_balance(): string {
  const out: string[] = [];
  const a = Temporal.PlainDateTime.from("2017-10-05T08:07:14+00:00[UTC]");
  const b = Temporal.PlainDateTime.from("2021-03-05T03:32:45+00:00[UTC]");
  const c = Temporal.PlainDateTime.from("2021-03-05T09:32:45+00:00[UTC]");
  const r1 = a.until(b, { largestUnit: "months" });
  out.push(`${r1}`);
  out.push(`${a.add(r1).toString()}`);
  const r2 = b.until(a, { largestUnit: "months" });
  out.push(`${r2}`);
  out.push(`${b.add(r2).toString()}`);
  const r3 = c.until(a, { largestUnit: "months" });
  out.push(`${r3}`);
  out.push(`${c.add(r3).toString()}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_blank_result(): string {
  const out: string[] = [];
  const d1 = new Temporal.PlainDateTime(2025, 8, 22, 13, 52);
  const d2 = new Temporal.PlainDateTime(2025, 8, 22, 13, 52);
  const result = d1.until(d2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_bubble_time_unit(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2025, 6, 14);
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 14);
  const result = earlier.until(later, {
    largestUnit: "hours",
    smallestUnit: "hours",
    roundingIncrement: 12,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 35);
  const result = earlier.until(later, {
    largestUnit: "minutes",
    smallestUnit: "minutes",
    roundingIncrement: 30,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 59, 35);
  const result = earlier.until(later, {
    largestUnit: "seconds",
    smallestUnit: "seconds",
    roundingIncrement: 30,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 59, 59, 650);
  const result = earlier.until(later, {
    largestUnit: "milliseconds",
    smallestUnit: "milliseconds",
    roundingIncrement: 500,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 59, 59, 999, 650);
  const result = earlier.until(later, {
    largestUnit: "microseconds",
    smallestUnit: "microseconds",
    roundingIncrement: 500,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const later = new Temporal.PlainDateTime(2025, 6, 14, 23, 59, 59, 999, 999, 650);
  const result = earlier.until(later, {
    largestUnit: "nanoseconds",
    smallestUnit: "nanoseconds",
    roundingIncrement: 500,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_casts_argument(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  out.push(`${datetime.until({ year: 2019, month: 10, day: 29, hour: 10 })}`);
  out.push(`${datetime.until("2019-10-29T10:46:38.271986102")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_inverse(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const later = new Temporal.PlainDateTime(2016, 3, 3, 18);
  out.push(`${dt.until(later)}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_largestunit_undefined_2(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2001, 6, 3, 13, 35, 57, 987, 654, 321);
  const implicit = earlier.until(later, {});
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_until_leap_second_1(): string {
  const instance = new Temporal.PlainDateTime(2016, 12, 31, 23, 59, 59);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.until(arg);
  return `${result1}`;
}

export function Temporal_PlainDateTime_prototype_until_no_unnecessary_units(): string {
  const out: string[] = [];
  const lastFeb21 = new Temporal.PlainDateTime(2021, 2, 28);
  const lastFeb22 = new Temporal.PlainDateTime(2022, 2, 28);
  out.push(`${lastFeb21.until(lastFeb22, { largestUnit: "months" })}`);
  out.push(`${lastFeb21.until(lastFeb22, { largestUnit: "years" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_options_empty_1(): string {
  const feb20 = new Temporal.PlainDateTime(2020, 2, 1, 0, 0);
  const feb21 = new Temporal.PlainDateTime(2021, 2, 1, 0, 0);
  return `${feb20.until(feb21, {})}`;
}

export function Temporal_PlainDateTime_prototype_until_options_undefined_6() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = earlier.until(later);
  return implicit.years;
}

export function Temporal_PlainDateTime_prototype_until_options_undefined_7() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = earlier.until(later);
  return implicit.months;
}

export function Temporal_PlainDateTime_prototype_until_options_undefined_8() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = earlier.until(later);
  return implicit.weeks;
}

export function Temporal_PlainDateTime_prototype_until_options_undefined_9() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = earlier.until(later);
  return implicit.days;
}

export function Temporal_PlainDateTime_prototype_until_options_undefined_10() {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2000, 6, 12, 12, 34, 56, 987, 654, 322);
  const implicit = earlier.until(later);
  return implicit.nanoseconds;
}

export function Temporal_PlainDateTime_prototype_until_returns_days(): string {
  const out: string[] = [];
  const feb20 = new Temporal.PlainDateTime(2020, 2, 1, 0, 0);
  const feb21 = new Temporal.PlainDateTime(2021, 2, 1, 0, 0);
  out.push(`${feb20.until(feb21, { largestUnit: "auto" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "days" })}`);
  out.push(`${feb20.until(new Temporal.PlainDateTime(2021, 2, 1, 0, 0, 0, 0, 0, 1))}`);
  const dt = new Temporal.PlainDateTime(2020, 2, 1, 0, 0, 0, 0, 0, 1);
  out.push(`${dt.until(feb21)}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_round_cross_unit_boundary(): string {
  const out: string[] = [];
  {
  const earlier = new Temporal.PlainDateTime(2022, 1, 1);
  const later = new Temporal.PlainDateTime(2023, 12, 25);
  const duration = earlier.until(later, { largestUnit: "years", smallestUnit: "months", roundingMode: "expand" });
  out.push(`${duration}`);
}
  {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2);
  const later = new Temporal.PlainDateTime(2000, 5, 2, 1, 59, 59);
  const duration = earlier.until(later, { largestUnit: "hours", smallestUnit: "minutes", roundingMode: "expand" });
  out.push(`${duration}`);
}
  {
  const earlier = new Temporal.PlainDateTime(1970, 1, 1);
  const later = new Temporal.PlainDateTime(1971, 12, 31, 23, 59, 59, 999, 999, 999);
  const duration = earlier.until(later, { largestUnit: "years", smallestUnit: "microseconds", roundingMode: "expand" });
  out.push(`${duration}`);
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_round_negative_duration(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12);
  const later = new Temporal.PlainDateTime(2000, 5, 5);
  const result = later.until(earlier, { smallestUnit: "day", roundingIncrement: 2 });
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_rounding_at_limits(): string {
  const out: string[] = [];
  const min = new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 0, 0, 1);
  const max = new Temporal.PlainDateTime(275760, 9, 13, 23, 59, 59, 999, 999, 999);
  const largestUnit = "day";
  out.push(`${min.until(max, { largestUnit, smallestUnit: "hour" })}`);
  out.push(`${max.until(min, { largestUnit, smallestUnit: "hour" })}`);
  out.push(`${min.until(max, { largestUnit, smallestUnit: "hour", roundingMode: "ceil" })}`);
  out.push(`${max.until(min, { largestUnit, smallestUnit: "hour", roundingMode: "floor" })}`);
  out.push(`${min.until(max, { largestUnit, smallestUnit: "minute" })}`);
  out.push(`${max.until(min, { largestUnit, smallestUnit: "minute" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_rounding_near_minimum_date(): string {
  const out: string[] = [];
  const dt1 = new Temporal.PlainDateTime(-271821, 5, 19, 0, 0, 0);
  const dt2 = new Temporal.PlainDateTime(-271821, 5, 18, 0, 0, 0);
  const result = dt1.until(dt2, {
  largestUnit: "year",
  smallestUnit: "day",
  roundingIncrement: 2,
  roundingMode: "expand",
});
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_roundingincrement_basic(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2019, 1, 8, 8, 22, 36, 123, 456, 789);
  const later = new Temporal.PlainDateTime(2021, 9, 7, 12, 39, 40, 987, 654, 321);
  out.push(`${earlier.until(later, {smallestUnit: "hours", roundingIncrement: 3, roundingMode: "halfExpand"})}`);
  out.push(`${earlier.until(later, {smallestUnit: "minutes", roundingIncrement: 30, roundingMode: "halfExpand"})}`);
  out.push(`${earlier.until(later, {smallestUnit: "seconds", roundingIncrement: 15, roundingMode: "halfExpand"})}`);
  out.push(`${earlier.until(later, {smallestUnit: "milliseconds", roundingIncrement: 10, roundingMode: "halfExpand"})}`);
  out.push(`${earlier.until(later, {smallestUnit: "microseconds", roundingIncrement: 10, roundingMode: "halfExpand"})}`);
  out.push(`${earlier.until(later, {smallestUnit: "nanoseconds", roundingIncrement: 10, roundingMode: "halfExpand"})}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_roundingincrement_out_of_range_2(): void {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 5);
  const got = earlier.until(later, { roundingIncrement: -1 });
}

export function Temporal_PlainDateTime_prototype_until_roundingincrement_out_of_range_3(): void {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 5);
  const got = earlier.until(later, { roundingIncrement: 0 });
}

export function Temporal_PlainDateTime_prototype_until_roundingincrement_undefined_2(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const later = new Temporal.PlainDateTime(2001, 6, 3, 13, 35, 57, 988, 655, 322);
  const implicit = earlier.until(later, {});
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_until_roundingmode_halfexpand_default_changes(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2019, 1, 8, 8, 22, 36, 123, 456, 789);
  const later = new Temporal.PlainDateTime(2021, 9, 7, 12, 39, 40, 987, 654, 321);
  out.push(`${earlier.until(later, {smallestUnit: "years", roundingMode: "halfExpand"})}`);
  out.push(`${earlier.until(later, {smallestUnit: "months", roundingMode: "halfExpand"})}`);
  out.push(`${earlier.until(later, {smallestUnit: "weeks", roundingMode: "halfExpand"})}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_roundingmode_trunc_is_default(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDateTime(2019, 1, 8, 8, 22, 36, 123, 456, 789);
  const later = new Temporal.PlainDateTime(2021, 9, 7, 12, 39, 40, 987, 654, 321);
  out.push(`${earlier.until(later, {smallestUnit: "minutes"})}`);
  out.push(`${earlier.until(later, {smallestUnit: "seconds"})}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_roundingmode_undefined_2(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 3, 13, 35, 57, 123, 987, 500);
  const implicit1 = earlier.until(later, { smallestUnit: "microsecond" });
  return `${implicit1}`;
}

export function Temporal_PlainDateTime_prototype_until_roundingmode_undefined_4(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 3, 13, 35, 57, 123, 987, 500);
  const implicit2 = earlier.until(later, { smallestUnit: "millisecond" });
  return `${implicit2}`;
}

export function Temporal_PlainDateTime_prototype_until_roundingmode_undefined_6(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 3, 13, 35, 57, 123, 987, 500);
  const implicit3 = earlier.until(later, { smallestUnit: "second" });
  return `${implicit3}`;
}

export function Temporal_PlainDateTime_prototype_until_smallestunit_undefined_2(): string {
  const earlier = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 0, 0, 0);
  const later = new Temporal.PlainDateTime(2000, 5, 3, 13, 35, 57, 987, 654, 321);
  const implicit = earlier.until(later, {});
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_until_subseconds(): string {
  const out: string[] = [];
  const feb20 = new Temporal.PlainDateTime(2020, 2, 1, 0, 0);
  const feb21 = new Temporal.PlainDateTime(2020, 2, 2, 0, 0, 0, 250, 250, 250);
  out.push(`${feb20.until(feb21, { largestUnit: "milliseconds" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "microseconds" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "nanoseconds" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_units_changed(): string {
  const out: string[] = [];
  const feb20 = new Temporal.PlainDateTime(2020, 2, 1, 0, 0);
  const feb21 = new Temporal.PlainDateTime(2021, 2, 1, 0, 0);
  out.push(`${feb20.until(feb21, { largestUnit: "years" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "months" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "weeks" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "hours" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "minutes" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "seconds" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "milliseconds" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "microseconds" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "nanoseconds" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_weeks_months_mutually_exclusive(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const laterDateTime = dt.add({ days: 42, hours: 3 });
  out.push(`${dt.until(laterDateTime, { largestUnit: "weeks" })}`);
  out.push(`${dt.until(laterDateTime, { largestUnit: "months" })}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_until_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07",
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_2() {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  return dt1.equals(dt1);
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_3() {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  const dt1again = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  return !dt1.equals(dt1again);
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_4(): void {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  const got = Temporal.PlainDateTime.compare(dt1, dt1) < 0;
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_5(): void {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  const dt2 = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const got = Temporal.PlainDateTime.compare(dt1, dt2) < 0;
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_6(): void {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  const got = Temporal.PlainDateTime.compare(dt1, dt1) > 0;
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_7(): void {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  const dt2 = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const got = Temporal.PlainDateTime.compare(dt1, dt2) > 0;
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_8(): void {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  const got = Temporal.PlainDateTime.compare(dt1, dt1) <= 0;
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_9(): void {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  const dt2 = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const got = Temporal.PlainDateTime.compare(dt1, dt2) <= 0;
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_10(): void {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  const got = Temporal.PlainDateTime.compare(dt1, dt1) >= 0;
}

export function Temporal_PlainDateTime_prototype_valueOf_basic_11(): void {
  const dt1 = new Temporal.PlainDateTime(1963, 2, 13, 9, 36, 29, 123, 456, 789);
  const dt2 = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  const got = Temporal.PlainDateTime.compare(dt1, dt2) >= 0;
}

export function Temporal_PlainDateTime_prototype_weekOfYear_basic(): string {
  const out: string[] = [];
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  out.push(`${datetime.weekOfYear}`);
  for (let i = 29; i <= 31; ++i) {
  const datetime = new Temporal.PlainDateTime(1975, 12, i, 15, 23, 30, 123, 456, 789);
  out.push(`${datetime.weekOfYear}`);
}
  for (let i = 1; i <= 4; ++i) {
  const datetime = new Temporal.PlainDateTime(1976, 1, i, 15, 23, 30, 123, 456, 789);
  out.push(`${datetime.weekOfYear}`);
}
  for (let i = 5; i <= 11; ++i) {
  const datetime = new Temporal.PlainDateTime(1976, 1, i, 15, 23, 30, 123, 456, 789);
  out.push(`${datetime.weekOfYear}`);
}
  for (let i = 20; i <= 26; ++i) {
  const datetime = new Temporal.PlainDateTime(1976, 12, i, 15, 23, 30, 123, 456, 789);
  out.push(`${datetime.weekOfYear}`);
}
  for (let i = 27; i <= 31; ++i) {
  const datetime = new Temporal.PlainDateTime(1976, 12, i, 15, 23, 30, 123, 456, 789);
  out.push(`${datetime.weekOfYear}`);
}
  for (let i = 1; i <= 2; ++i) {
  const datetime = new Temporal.PlainDateTime(1977, 1, i, 15, 23, 30, 123, 456, 789);
  out.push(`${datetime.weekOfYear}`);
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_with_argument_object_insufficient_data_1(): void {
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const got = instance.with({});
}

export function Temporal_PlainDateTime_prototype_with_basic_1(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ year: 2019 })}`;
}

export function Temporal_PlainDateTime_prototype_with_basic_2(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ month: 5 })}`;
}

export function Temporal_PlainDateTime_prototype_with_basic_4(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ day: 5 })}`;
}

export function Temporal_PlainDateTime_prototype_with_basic_5(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ hour: 5 })}`;
}

export function Temporal_PlainDateTime_prototype_with_basic_6(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ minute: 5 })}`;
}

export function Temporal_PlainDateTime_prototype_with_basic_7(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ second: 5 })}`;
}

export function Temporal_PlainDateTime_prototype_with_basic_8(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ millisecond: 5 })}`;
}

export function Temporal_PlainDateTime_prototype_with_basic_9(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ microsecond: 5 })}`;
}

export function Temporal_PlainDateTime_prototype_with_basic_10(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ nanosecond: 5 })}`;
}

export function Temporal_PlainDateTime_prototype_with_basic_11(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ month: 5, second: 15 })}`;
}

export function Temporal_PlainDateTime_prototype_with_options_empty_1(): string {
  const datetime = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789);
  return `${datetime.with({ day: 40 }, {})}`;
}

export function Temporal_PlainDateTime_prototype_with_overflow_undefined_2(): string {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12);
  const implicit = datetime.with({ minute: 67 }, {});
  return `${implicit}`;
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_object_insufficient_data_1(): void {
  const dt = new Temporal.PlainDateTime(2015, 12, 7, 3, 24, 30, 0, 3, 500);
  const got = dt.withPlainTime({});
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_object_insufficient_data_2(): string {
  const dt = new Temporal.PlainDateTime(2015, 12, 7, 3, 24, 30, 0, 3, 500);
  return `${dt.withPlainTime({ hour: 10 })}`;
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_critical_unknown_annotation(): string {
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
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.withPlainTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(1976, 11, 18, 15, 23);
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
  const result = instance.withPlainTime(arg);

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
  try { const got = instance.withPlainTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.withPlainTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_multiple_calendar(): string {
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
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.withPlainTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_multiple_time_zone(): string {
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
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.withPlainTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_no_implicit_midnight(): string {
  const out: string[] = [];
  const arg = "2019-10-01";
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  try { const got = instance.withPlainTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_too_many_decimals(): string {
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
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { instance.withPlainTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_with_time_designator(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDateTime(2000, 1, 1, 12, 30, 45, 123, 456, 789);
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
  const result = instance.withPlainTime(arg);
  out.push(`${result}`);
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
  "09:00:00Z[UTC]",
  "09:00:00Z",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.withPlainTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_string_without_time_designator(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(2015, 12, 7, 3, 24, 30, 0, 3, 500);
  out.push(`${dt.withPlainTime("12:34")}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_argument_time(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(2015, 12, 7, 3, 24, 30, 0, 3, 500);
  const hour = 11;
  const minute = 22;
  const time = new Temporal.PlainTime(hour, minute);
  out.push(`${dt.withPlainTime(time)}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_leap_second_1(): string {
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.withPlainTime(arg);
  return `${result1}`;
}

export function Temporal_PlainDateTime_prototype_withPlainTime_no_argument_default_to_midnight(): string {
  const out: string[] = [];
  const dt = new Temporal.PlainDateTime(2015, 12, 7, 3, 24, 30, 0, 3, 500);
  out.push(`${dt.withPlainTime()}`);
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_throws_if_combined_date_time_outside_valid_iso_range(): string {
  const out: string[] = [];
  const minDateTime = new Temporal.PlainDateTime(-271821, 4, 19, 0, 0, 0, 0, 0, 1);
  const midnight = new Temporal.PlainTime();
  try { const got = minDateTime.withPlainTime(midnight); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_withPlainTime_time_undefined_7() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const implicit = datetime.withPlainTime();
  return implicit.hour;
}

export function Temporal_PlainDateTime_prototype_withPlainTime_time_undefined_8() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const implicit = datetime.withPlainTime();
  return implicit.minute;
}

export function Temporal_PlainDateTime_prototype_withPlainTime_time_undefined_9() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const implicit = datetime.withPlainTime();
  return implicit.second;
}

export function Temporal_PlainDateTime_prototype_withPlainTime_time_undefined_10() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const implicit = datetime.withPlainTime();
  return implicit.millisecond;
}

export function Temporal_PlainDateTime_prototype_withPlainTime_time_undefined_11() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const implicit = datetime.withPlainTime();
  return implicit.microsecond;
}

export function Temporal_PlainDateTime_prototype_withPlainTime_time_undefined_12() {
  const datetime = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  const implicit = datetime.withPlainTime();
  return implicit.nanosecond;
}

export function Temporal_PlainDateTime_prototype_withPlainTime_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  const instance = new Temporal.PlainDateTime(2000, 5, 2, 12, 34, 56, 987, 654, 321);
  invalidStrings.forEach((arg) => {
  try { const got = instance.withPlainTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDateTime_prototype_year_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDateTime(2021, 7, 15, 15, 30, 26, 123, 456, 789)).year}`);
  out.push(`${Temporal.PlainDateTime.from('2019-03-15T15:30:26').year}`);
  return out.join("\n");
}
