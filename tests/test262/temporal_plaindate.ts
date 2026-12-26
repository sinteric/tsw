export function Temporal_PlainDate_compare_argument_object_1() {
  const d2 = Temporal.PlainDate.from("2019-06-30");
  return Temporal.PlainDate.compare({ year: 1976, month: 11, day: 18 }, d2);
}

export function Temporal_PlainDate_compare_argument_object_2() {
  const d2 = Temporal.PlainDate.from("2019-06-30");
  return Temporal.PlainDate.compare({ year: 2019, month: 6, day: 30 }, d2);
}

export function Temporal_PlainDate_compare_argument_object_3() {
  const d2 = Temporal.PlainDate.from("2019-06-30");
  return Temporal.PlainDate.compare({ year: 2024, month: 1, day: 12 }, d2);
}

export function Temporal_PlainDate_compare_argument_object_4() {
  const d1 = Temporal.PlainDate.from("1976-11-18");
  return Temporal.PlainDate.compare(d1, { year: 2024, month: 1, day: 12 });
}

export function Temporal_PlainDate_compare_argument_object_5() {
  const d1 = Temporal.PlainDate.from("1976-11-18");
  return Temporal.PlainDate.compare(d1, { year: 1976, month: 11, day: 18 });
}

export function Temporal_PlainDate_compare_argument_object_6() {
  const d1 = Temporal.PlainDate.from("1976-11-18");
  return Temporal.PlainDate.compare(d1, { year: 1926, month: 7, day: 7 });
}

export function Temporal_PlainDate_compare_argument_propertybag_calendar_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31",
  "-000000-10-31T17:45",
  "-000000-10-31T17:45Z",
  "-000000-10-31T17:45+01:00",
  "-000000-10-31T17:45+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.compare(arg, new Temporal.PlainDate(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.compare(new Temporal.PlainDate(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.compare(arg, new Temporal.PlainDate(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.compare(new Temporal.PlainDate(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const validStrings = [
  "2000-05-02T00+00",
  "2000-05-02T00+00:00",
  "2000-05-02T00+00:00:00,0",
  "2000-05-02T00+00:00:00.000000000",
  "2000-05-02T00+0000",
  "2000-05-02T00+000000,0",
  "2000-05-02T00+000000.000000000",
  "2000-05-02T00+00:00[UTC]",
  "2000-05-02T00+00:00[!UTC]",
  "2000-05-02T00+01[Europe/Vienna]",
  "2000-05-02T00-02:30[America/St_Johns]",
  "2000-05-02T00-02:30:00,0[America/St_Johns]",
  "2000-05-02T00-02:30:00.000000000[America/St_Johns]",
  "2000-05-02T00-0230[America/St_Johns]",
  "2000-05-02T00-023000,0[America/St_Johns]",
  "2000-05-02T00-023000.000000000[America/St_Johns]",
];
  for (const arg of validStrings) {
  const result = Temporal.PlainDate.compare(arg, arg);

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
  try { const got = Temporal.PlainDate.compare(arg, new Temporal.PlainDate(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.compare(new Temporal.PlainDate(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string_invalid(): string {
  const out: string[] = [];
  const invalidStrings = [
  "",
  "invalid iso8601",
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
];
  const other = new Temporal.PlainDate(2020, 1, 1);
  for (const arg of invalidStrings) {
  try { const got = Temporal.PlainDate.compare(arg, other); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.compare(other, arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(1976, 11, 18);
  const validStrings = [
  "-271821-04-19",
  "-271821-04-19T01:00",
  "+275760-09-13",
  "+275760-09-13T23:00",
];
  for (const arg of validStrings) {
  Temporal.PlainDate.compare(arg, instance);
  Temporal.PlainDate.compare(instance, arg);
}
  const invalidStrings = [
  "-271821-04-18",
  "-271821-04-18T23:00",
  "+275760-09-14",
  "+275760-09-14T01:00",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.PlainDate.compare(arg, instance); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.compare(instance, arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.compare(arg, new Temporal.PlainDate(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }

  try { const got = Temporal.PlainDate.compare(new Temporal.PlainDate(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string_multiple_calendar(): string {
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
  try { const got = Temporal.PlainDate.compare(arg, new Temporal.PlainDate(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.compare(new Temporal.PlainDate(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.compare(arg, new Temporal.PlainDate(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.compare(new Temporal.PlainDate(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  invalidStrings.forEach((arg) => {
  try { Temporal.PlainDate.compare(arg, new Temporal.PlainDate(1976, 11, 18)); out.push("no"); } catch (e) { out.push("thrown"); }
  try { Temporal.PlainDate.compare(new Temporal.PlainDate(1976, 11, 18), arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  const plainDate = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.compare(arg, plainDate); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.compare(plainDate, arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_compare_argument_string(): string {
  const out: string[] = [];
  const d1 = Temporal.PlainDate.from("1976-11-18");
  const d2 = Temporal.PlainDate.from("2019-06-30");
  out.push(`${Temporal.PlainDate.compare("1976-11-18", d2)}`);
  out.push(`${Temporal.PlainDate.compare("2019-06-30", d2)}`);
  out.push(`${Temporal.PlainDate.compare("2024-01-12", d2)}`);
  out.push(`${Temporal.PlainDate.compare(d1, "2019-06-30")}`);
  out.push(`${Temporal.PlainDate.compare(d1, "1976-11-18")}`);
  out.push(`${Temporal.PlainDate.compare(d1, "1926-07-07")}`);
  return out.join("\n");
}

export function Temporal_PlainDate_compare_basic(): string {
  const out: string[] = [];
  const d1 = Temporal.PlainDate.from("1976-11-18");
  const d2 = Temporal.PlainDate.from("2019-06-30");
  const d3 = Temporal.PlainDate.from("2019-06-30");
  out.push(`${Temporal.PlainDate.compare(d1, d1)}`);
  out.push(`${Temporal.PlainDate.compare(d1, d2)}`);
  out.push(`${Temporal.PlainDate.compare(d2, d1)}`);
  out.push(`${Temporal.PlainDate.compare(d2, d3)}`);
  return out.join("\n");
}

export function Temporal_PlainDate_compare_leap_second_1() {
  let arg = "2016-12-31T23:59:60";
  let result = Temporal.PlainDate.compare(arg, new Temporal.PlainDate(2016, 12, 31));
  return result;
}

export function Temporal_PlainDate_compare_leap_second_2() {
  let arg = "2016-12-31T23:59:60";
  let result = Temporal.PlainDate.compare(arg, new Temporal.PlainDate(2016, 12, 31));
  result = Temporal.PlainDate.compare(new Temporal.PlainDate(2016, 12, 31), arg);
  return result;
}

export function Temporal_PlainDate_compare_not_same_object(): string {
  const out: string[] = [];
  const date1 = new Temporal.PlainDate(1914, 2, 23);
  const date2 = new Temporal.PlainDate(1914, 2, 23);
  out.push(`${Temporal.PlainDate.compare(date1, date1)}`);
  out.push(`${Temporal.PlainDate.compare(date1, date2)}`);
  return out.join("\n");
}

export function Temporal_PlainDate_compare_year_zero(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const invalidStrings = [
  "-000000-10-31",
  "-000000-10-31T00:45",
  "-000000-10-31T00:45+01:00",
  "-000000-10-31T00:45+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.compare(arg, instance); out.push("no"); } catch (e) { out.push("thrown"); }

  try { const got = Temporal.PlainDate.compare(instance, arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_constructor(): string {
  const out: string[] = [];
  try { const got = new Temporal.PlainDate(1970, 1, 2); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_leap_second_1(): string {
  let arg = "2016-12-31T23:59:60";
  const result1 = Temporal.PlainDate.from(arg);
  return `${result1}`;
}

export function Temporal_PlainDate_from_argument_leap_second_2(): string {
  let arg = "2016-12-31T23:59:60";
  const result2 = Temporal.PlainDate.from(arg, { overflow: "reject" });
  return `${result2}`;
}

export function Temporal_PlainDate_from_argument_object_invalid_1(): void {
  const badFields = { year: 2019, month: 1, day: 32 };
  const got = Temporal.PlainDate.from(badFields, { overflow: "reject" });
}

export function Temporal_PlainDate_from_argument_object_invalid_2(): string {
  const badFields = { year: 2019, month: 1, day: 32 };
  return `${Temporal.PlainDate.from(badFields)}`;
}

export function Temporal_PlainDate_from_argument_object_invalid_3(): string {
  const badFields = { year: 2019, month: 1, day: 32 };
  return `${Temporal.PlainDate.from(badFields, { overflow: "constrain" })}`;
}

export function Temporal_PlainDate_from_argument_plaindate_1(): string {
  const orig = new Temporal.PlainDate(2000, 5, 2);
  const result = Temporal.PlainDate.from(orig);
  return `${result}`;
}

export function Temporal_PlainDate_from_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const validStrings = [
  "2000-05-02T00+00",
  "2000-05-02T00+00:00",
  "2000-05-02T00+00:00:00,0",
  "2000-05-02T00+00:00:00.000000000",
  "2000-05-02T00+0000",
  "2000-05-02T00+000000,0",
  "2000-05-02T00+000000.000000000",
  "2000-05-02T00+00:00[UTC]",
  "2000-05-02T00+00:00[!UTC]",
  "2000-05-02T00+01[Europe/Vienna]",
  "2000-05-02T00-02:30[America/St_Johns]",
  "2000-05-02T00-02:30:00,0[America/St_Johns]",
  "2000-05-02T00-02:30:00.000000000[America/St_Johns]",
  "2000-05-02T00-0230[America/St_Johns]",
  "2000-05-02T00-023000,0[America/St_Johns]",
  "2000-05-02T00-023000.000000000[America/St_Johns]",
];
  for (const arg of validStrings) {
  const result = Temporal.PlainDate.from(arg);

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
  try { const got = Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_string_invalid(): string {
  const out: string[] = [];
  const invalidStrings = [
  "",
  "invalid iso8601",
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
  "2020-0101",
  "202001-01",
  "2025-01-01[?]",
  "2025-01-01[Bad/IANA/00]",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_string_limits(): string {
  const out: string[] = [];
  const validStrings = [
  "-271821-04-19",
  "-271821-04-19T01:00",
  "+275760-09-13",
  "+275760-09-13T23:00",
];
  for (const arg of validStrings) {
  Temporal.PlainDate.from(arg);
}
  const invalidStrings = [
  "-271821-04-18",
  "-271821-04-18T23:00",
  "+275760-09-14",
  "+275760-09-14T01:00",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_string_multiple_calendar(): string {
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
  try { const got = Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  invalidStrings.forEach((arg) => {
  try { Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_string_trailing_junk(): string {
  const out: string[] = [];
  try { const got = Temporal.PlainDate.from("1976-11-18junk"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_from_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_from_calendarresolvefields_error_ordering_7(): void {
  const got = Temporal.PlainDate.from({ year: 2021, month: 1, day: 32 }, { overflow: "reject" });
}

export function Temporal_PlainDate_from_limits_1(): string {
  return `${Temporal.PlainDate.from({ year: -271821, month: 4, day: 19 })}`;
}

export function Temporal_PlainDate_from_limits_2(): string {
  return `${Temporal.PlainDate.from({ year: 275760, month: 9, day: 13 })}`;
}

export function Temporal_PlainDate_from_limits_3(): string {
  return `${Temporal.PlainDate.from("-271821-04-19")}`;
}

export function Temporal_PlainDate_from_limits_4(): string {
  return `${Temporal.PlainDate.from("+275760-09-13")}`;
}

export function Temporal_PlainDate_from_negative_month_or_day(): string {
  const out: string[] = [];
  try { const got = Temporal.PlainDate.from({ year: 2000, day: 1, month: -1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({ year: 2000, month: 1, day: -1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_from_one_of_era_erayear_undefined(): string {
  const out: string[] = [];
  const base = { year: 2000, month: 5, day: 2, era: 'ce' };
  out.push(`${Temporal.PlainDate.from(base)}`);
  const base2 = { year: 2000, month: 5, day: 2, eraYear: 1 };
  out.push(`${Temporal.PlainDate.from(base2)}`);
  return out.join("\n");
}

export function Temporal_PlainDate_from_options_object_1(): string {
  return `${Temporal.PlainDate.from({ year: 1976, month: 11, day: 18 }, {})}`;
}

export function Temporal_PlainDate_from_options_undefined_2() {
  const fields = { year: 2000, month: 13, day: 2 };
  const implicit = Temporal.PlainDate.from(fields);
  return implicit.month;
}

export function Temporal_PlainDate_from_options_undefined_3() {
  const fields = { year: 2000, month: 13, day: 2 };
  const implicitEmpty = Temporal.PlainDate.from(fields, {});
  return implicitEmpty.month;
}

export function Temporal_PlainDate_from_out_of_range_9(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: -1, day: 17});
}

export function Temporal_PlainDate_from_out_of_range_10(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: toI64(-Infinity), day: 17});
}

export function Temporal_PlainDate_from_out_of_range_11(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 7, day: -17});
}

export function Temporal_PlainDate_from_out_of_range_12(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 7, day: toI64(-Infinity)});
}

export function Temporal_PlainDate_from_out_of_range_13(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 12, day: 0}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_14(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 12, day: 32}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_15(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 1, day: 32}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_16(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 2, day: 29}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_17(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 6, day: 31}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_18(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 9, day: 31}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_19(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 0, day: 5}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_20(): void {
  const got = Temporal.PlainDate.from({year: 2021, month: 13, day: 5}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_29(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 12, day: 0});
}

export function Temporal_PlainDate_from_out_of_range_30(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 0, day: 3});
}

export function Temporal_PlainDate_from_out_of_range_31(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 1, day: 32}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_32(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 2, day: 29}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_33(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 3, day: 32}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_34(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 4, day: 31}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_35(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 5, day: 32}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_36(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 6, day: 31}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_37(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 7, day: 32}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_38(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 8, day: 32}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_39(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 9, day: 31}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_40(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 10, day: 32}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_41(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 11, day: 31}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_42(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 12, day: 32}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_out_of_range_43(): void {
  const got = Temporal.PlainDate.from(
    {year: 2021, month: 13, day: 5}, {overflow: "reject"});
}

export function Temporal_PlainDate_from_overflow_reject(): string {
  const out: string[] = [];
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 1,
  day: 32
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 2,
  day: 29
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 3,
  day: 32
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 4,
  day: 31
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 5,
  day: 32
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 6,
  day: 31
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 7,
  day: 32
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 8,
  day: 32
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 9,
  day: 31
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 10,
  day: 32
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 11,
  day: 31
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 12,
  day: 32
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.PlainDate.from({
  year: 2021,
  month: 13,
  day: 5
}, { overflow: 'reject' }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_from_roundtrip_from_string(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDate.from("2000-01-01")}`);
  out.push(`${Temporal.PlainDate.from("0001-01-01")}`);
  return out.join("\n");
}

export function Temporal_PlainDate_from_with_year_month_day(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDate.from({year: 2021, month: 7, day: 15})}`);
  return out.join("\n");
}

export function Temporal_PlainDate_from_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31",
  "-000000-10-31T00:45",
  "-000000-10-31T00:45+01:00",
  "-000000-10-31T00:45+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.PlainDate.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_infinity_throws_rangeerror_1(): void {
  const got = new Temporal.PlainDate(toI64(Infinity), 1, 1);
}

export function Temporal_PlainDate_infinity_throws_rangeerror_2(): void {
  const got = new Temporal.PlainDate(1970, toI64(Infinity), 1);
}

export function Temporal_PlainDate_infinity_throws_rangeerror_3(): void {
  const got = new Temporal.PlainDate(1970, 1, toI64(Infinity));
}

export function Temporal_PlainDate_limits(): string {
  const out: string[] = [];
  try { const got = new Temporal.PlainDate(-271821, 4, 18); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(275760, 9, 14); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${new Temporal.PlainDate(-271821, 4, 19)}`);
  out.push(`${new Temporal.PlainDate(275760, 9, 13)}`);
  out.push(`${new Temporal.PlainDate(2021, 1, 31)}`);
  out.push(`${new Temporal.PlainDate(2021, 2, 28)}`);
  out.push(`${new Temporal.PlainDate(2021, 3, 31)}`);
  out.push(`${new Temporal.PlainDate(2021, 4, 30)}`);
  out.push(`${new Temporal.PlainDate(2021, 5, 31)}`);
  out.push(`${new Temporal.PlainDate(2021, 6, 30)}`);
  out.push(`${new Temporal.PlainDate(2021, 7, 31)}`);
  out.push(`${new Temporal.PlainDate(2021, 8, 31)}`);
  out.push(`${new Temporal.PlainDate(2021, 9, 30)}`);
  out.push(`${new Temporal.PlainDate(2021, 10, 31)}`);
  out.push(`${new Temporal.PlainDate(2021, 11, 30)}`);
  out.push(`${new Temporal.PlainDate(2021, 12, 31)}`);
  out.push(`${new Temporal.PlainDate(2004, 2, 29)}`);
  try { const got = new Temporal.PlainDate(1900, 2, 29); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2001, 2, 29); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2002, 2, 29); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2003, 2, 29); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2100, 2, 29); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 1, 32); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 2, 29); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 3, 32); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 4, 31); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 5, 32); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 6, 31); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 7, 32); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 8, 32); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 9, 31); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 10, 32); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 11, 31); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.PlainDate(2021, 12, 32); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_negative_infinity_throws_rangeerror_1(): void {
  const got = new Temporal.PlainDate(toI64(-Infinity), 1, 1);
}

export function Temporal_PlainDate_negative_infinity_throws_rangeerror_2(): void {
  const got = new Temporal.PlainDate(1970, toI64(-Infinity), 1);
}

export function Temporal_PlainDate_negative_infinity_throws_rangeerror_3(): void {
  const got = new Temporal.PlainDate(1970, 1, toI64(-Infinity));
}

export function Temporal_PlainDate_prototype_add_argument_invalid_property_1(): void {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const got = instance.add({});
}

export function Temporal_PlainDate_prototype_add_argument_not_object_4(): void {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const got = instance.add("");
}

export function Temporal_PlainDate_prototype_add_argument_string_invalid(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  try { const got = instance.add("invalid duration string"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_add_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const resultHours = instance.add("-PT24.567890123H");
  out.push(`${resultHours}`);
  const resultMinutes = instance.add("-PT1440.567890123M");
  out.push(`${resultMinutes}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_add_argument_string(): string {
  const out: string[] = [];
  const instance = Temporal.PlainDate.from({ year: 2000, month: 5, day: 2 });
  const result = instance.add("P3D");
  out.push(`${result}`);
  out.push(`${instance.add("P1M1W")}`);
  out.push(`${instance.add("-P1M1D")}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_add_balance_smaller_units_basic(): string {
  const out: string[] = [];
  const date = new Temporal.PlainDate(1976, 11, 18);
  out.push(`${date.add({ hours: 1 })}`);
  out.push(`${date.add({ minutes: 1 })}`);
  out.push(`${date.add({ seconds: 1 })}`);
  out.push(`${date.add({ milliseconds: 1 })}`);
  out.push(`${date.add({ microseconds: 1 })}`);
  out.push(`${date.add({ nanoseconds: 1 })}`);
  out.push(`${date.add({ hours: 24 })}`);
  out.push(`${date.add({ hours: 36 })}`);
  out.push(`${date.add({ hours: 48 })}`);
  out.push(`${date.add({ minutes: 1440 })}`);
  out.push(`${date.add({ seconds: 86400 })}`);
  out.push(`${date.add({ milliseconds: 86400_000 })}`);
  out.push(`${date.add({ microseconds: 86400_000_000 })}`);
  out.push(`${date.add({ nanoseconds: 86400_000_000_000 })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_add_balance_smaller_units(): string {
  const out: string[] = [];
  const date = new Temporal.PlainDate(2000, 5, 2);
  const duration = new Temporal.Duration(0, 0, 0, 1, 24, 1440, 86400, 86400_000, 86400_000_000, 86400_000_000_000);
  const result = date.add(duration);
  out.push(`${result}`);
  const resultString = date.add("P1DT24H1440M86400S");
  out.push(`${resultString}`);
  const resultPropBag = date.add({ days: 1, hours: 24, minutes: 1440, seconds: 86400, milliseconds: 86400_000, microseconds: 86400_000_000, nanoseconds: 86400_000_000_000 });
  out.push(`${resultPropBag}`);
  const negativeDuration = new Temporal.Duration(0, 0, 0, -1, -24, -1440, -86400, -86400_000, -86400_000_000, -86400_000_000_000);
  const resultNegative = date.add(negativeDuration);
  out.push(`${resultNegative}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_add_basic_1(): string {
  const date = Temporal.PlainDate.from("1976-11-18");
  return `${date.add({ years: 43 })}`;
}

export function Temporal_PlainDate_prototype_add_basic_2(): string {
  const date = Temporal.PlainDate.from("1976-11-18");
  return `${date.add({ months: 3 })}`;
}

export function Temporal_PlainDate_prototype_add_basic_3(): string {
  const date = Temporal.PlainDate.from("1976-11-18");
  return `${date.add({ days: 20 })}`;
}

export function Temporal_PlainDate_prototype_add_basic_4(): string {
  return `${Temporal.PlainDate.from("2019-01-31").add({ months: 1 })}`;
}

export function Temporal_PlainDate_prototype_add_basic_5(): string {
  const date = Temporal.PlainDate.from("1976-11-18");
  return `${date.add(Temporal.Duration.from('P43Y'))}`;
}

export function Temporal_PlainDate_prototype_add_basic_6(): string {
  return `${Temporal.PlainDate.from('2019-11-18').add({ years: -43 })}`;
}

export function Temporal_PlainDate_prototype_add_basic_7(): string {
  return `${Temporal.PlainDate.from('1977-02-18').add({ months: -3 })}`;
}

export function Temporal_PlainDate_prototype_add_basic_8(): string {
  return `${Temporal.PlainDate.from('1976-12-08').add({ days: -20 })}`;
}

export function Temporal_PlainDate_prototype_add_basic_9(): string {
  return `${Temporal.PlainDate.from('2019-02-28').add({ months: -1 })}`;
}

export function Temporal_PlainDate_prototype_add_blank_duration(): string {
  const out: string[] = [];
  const d = new Temporal.PlainDate(2025, 8, 22);
  const blank = new Temporal.Duration();
  const result = d.add(blank);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_add_constrain_days(): string {
  const out: string[] = [];
  const common0131 = new Temporal.PlainDate(2019, 1, 31);
  const common1231 = new Temporal.PlainDate(2019, 12, 31);
  const leap0131 = new Temporal.PlainDate(2016, 1, 31);
  const leap1231 = new Temporal.PlainDate(2016, 12, 31);
  const months1 = new Temporal.Duration(0, 1);
  const months2 = new Temporal.Duration(0, 2);
  const months3 = new Temporal.Duration(0, 3);
  const months4 = new Temporal.Duration(0, 4);
  const months5 = new Temporal.Duration(0, 5);
  const months6 = new Temporal.Duration(0, 6);
  const months7 = new Temporal.Duration(0, 7);
  const months8 = new Temporal.Duration(0, 8);
  const months9 = new Temporal.Duration(0, 9);
  const months10 = new Temporal.Duration(0, 10);
  const months11 = new Temporal.Duration(0, 11);
  const months1n = new Temporal.Duration(0, -1);
  const months2n = new Temporal.Duration(0, -2);
  const months3n = new Temporal.Duration(0, -3);
  const months4n = new Temporal.Duration(0, -4);
  const months5n = new Temporal.Duration(0, -5);
  const months6n = new Temporal.Duration(0, -6);
  const months7n = new Temporal.Duration(0, -7);
  const months8n = new Temporal.Duration(0, -8);
  const months9n = new Temporal.Duration(0, -9);
  const months10n = new Temporal.Duration(0, -10);
  const months11n = new Temporal.Duration(0, -11);
  out.push(`${common0131.add(months1)}`);
  try { common0131.add(months1, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common0131.add(months2, { overflow: "reject" })}`);
  out.push(`${common0131.add(months3)}`);
  try { common0131.add(months3, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common0131.add(months4, { overflow: "reject" })}`);
  out.push(`${common0131.add(months5)}`);
  try { common0131.add(months5, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common0131.add(months6, { overflow: "reject" })}`);
  out.push(`${common0131.add(months7, { overflow: "reject" })}`);
  out.push(`${common0131.add(months8)}`);
  try { common0131.add(months8, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common0131.add(months9, { overflow: "reject" })}`);
  out.push(`${common0131.add(months10)}`);
  try { common0131.add(months10, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common0131.add(months11, { overflow: "reject" })}`);
  out.push(`${leap0131.add(months1)}`);
  try { leap0131.add(months1, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap0131.add(months2, { overflow: "reject" })}`);
  out.push(`${leap0131.add(months3)}`);
  try { leap0131.add(months3, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap0131.add(months4, { overflow: "reject" })}`);
  out.push(`${leap0131.add(months5)}`);
  try { leap0131.add(months5, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap0131.add(months6, { overflow: "reject" })}`);
  out.push(`${leap0131.add(months7, { overflow: "reject" })}`);
  out.push(`${leap0131.add(months8)}`);
  try { leap0131.add(months8, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap0131.add(months9, { overflow: "reject" })}`);
  out.push(`${leap0131.add(months10)}`);
  try { leap0131.add(months10, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap0131.add(months11, { overflow: "reject" })}`);
  out.push(`${common1231.add(months1n)}`);
  try { common1231.add(months1n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common1231.add(months2n, { overflow: "reject" })}`);
  out.push(`${common1231.add(months3n)}`);
  try { common1231.add(months3n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common1231.add(months4n, { overflow: "reject" })}`);
  out.push(`${common1231.add(months5n, { overflow: "reject" })}`);
  out.push(`${common1231.add(months6n)}`);
  try { common1231.add(months6n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common1231.add(months7n, { overflow: "reject" })}`);
  out.push(`${common1231.add(months8n)}`);
  try { common1231.add(months8n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common1231.add(months9n, { overflow: "reject" })}`);
  out.push(`${common1231.add(months10n)}`);
  try { common1231.add(months10n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${common1231.add(months11n, { overflow: "reject" })}`);
  out.push(`${leap1231.add(months1n)}`);
  try { leap1231.add(months1n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap1231.add(months2n, { overflow: "reject" })}`);
  out.push(`${leap1231.add(months3n)}`);
  try { leap1231.add(months3n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap1231.add(months4n, { overflow: "reject" })}`);
  out.push(`${leap1231.add(months5n, { overflow: "reject" })}`);
  out.push(`${leap1231.add(months6n)}`);
  try { leap1231.add(months6n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap1231.add(months7n, { overflow: "reject" })}`);
  out.push(`${leap1231.add(months8n)}`);
  try { leap1231.add(months8n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap1231.add(months9n, { overflow: "reject" })}`);
  out.push(`${leap1231.add(months10n)}`);
  try { leap1231.add(months10n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${leap1231.add(months11n, { overflow: "reject" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_add_leap_year_arithmetic(): string {
  const out: string[] = [];
  const years1 = new Temporal.Duration(1);
  const years1n = new Temporal.Duration(-1);
  const years4 = new Temporal.Duration(4);
  const years4n = new Temporal.Duration(-4);
  const date20200229 = Temporal.PlainDate.from("2020-02-29");
  out.push(`${date20200229.add(years1)}`);
  try { date20200229.add(years1, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${date20200229.add(years4, { overflow: "reject" })}`);
  out.push(`${date20200229.add(years1n)}`);
  try { date20200229.add(years1n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${date20200229.add(years4n, { overflow: "reject" })}`);
  const months1 = new Temporal.Duration(0, 1);
  const months1n = new Temporal.Duration(0, -1);
  const months5 = new Temporal.Duration(0, 5);
  const months11n = new Temporal.Duration(0, -11);
  const years1months2 = new Temporal.Duration(1, 2);
  const years1months2n = new Temporal.Duration(-1, -2);
  const date20200131 = Temporal.PlainDate.from("2020-01-31");
  const date20200331 = Temporal.PlainDate.from("2020-03-31");
  out.push(`${date20200131.add(months1, { overflow: "constrain" })}`);
  try { date20200131.add(months1, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${Temporal.PlainDate.from("2021-09-30").add(months5)}`);
  out.push(`${Temporal.PlainDate.from("2019-09-30").add(months5)}`);
  out.push(`${Temporal.PlainDate.from("2021-12-31").add(years1months2)}`);
  out.push(`${Temporal.PlainDate.from("2022-12-31").add(years1months2)}`);
  out.push(`${date20200331.add(months1n, { overflow: "constrain" })}`);
  try { date20200331.add(months1n, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${date20200131.add(months11n)}`);
  out.push(`${Temporal.PlainDate.from("2021-01-31").add(months11n)}`);
  out.push(`${Temporal.PlainDate.from("2022-04-30").add(years1months2n)}`);
  out.push(`${Temporal.PlainDate.from("2021-04-30").add(years1months2n)}`);
  const weeks1 = new Temporal.Duration(0, 0, 1);
  const weeks1n = new Temporal.Duration(0, 0, -1);
  const weeks6 = new Temporal.Duration(0, 0, 6);
  const weeks6n = new Temporal.Duration(0, 0, -6);
  const years1weeks2 = new Temporal.Duration(1, 0, 2);
  const years1weeks2n = new Temporal.Duration(-1, 0, -2);
  const months2weeks3 = new Temporal.Duration(0, 2, 3);
  const months2weeks3n = new Temporal.Duration(0, -2, -3);
  const months11weeks3n = new Temporal.Duration(0, -11, -3);
  const date20191228 = Temporal.PlainDate.from("2019-12-28");
  const date20200219 = Temporal.PlainDate.from("2020-02-19");
  const date20200228 = Temporal.PlainDate.from("2020-02-28");
  const date20200301 = Temporal.PlainDate.from("2020-03-01");
  const date20200303 = Temporal.PlainDate.from("2020-03-03");
  const date20201228 = Temporal.PlainDate.from("2020-12-28");
  const date20210219 = Temporal.PlainDate.from("2021-02-19");
  const date20210228 = Temporal.PlainDate.from("2021-02-28");
  const date20210301 = Temporal.PlainDate.from("2021-03-01");
  const date20210303 = Temporal.PlainDate.from("2021-03-03");
  out.push(`${Temporal.PlainDate.from("2021-02-27").add(weeks1)}`);
  out.push(`${Temporal.PlainDate.from("2020-02-27").add(weeks1)}`);
  out.push(`${date20210219.add(weeks6)}`);
  out.push(`${date20200219.add(weeks6)}`);
  out.push(`${Temporal.PlainDate.from("2020-01-27").add(weeks6)}`);
  out.push(`${date20200228.add(years1weeks2)}`);
  out.push(`${date20210228.add(years1weeks2)}`);
  out.push(`${date20200229.add(years1weeks2)}`);
  out.push(`${Temporal.PlainDate.from("2019-02-28").add(years1weeks2)}`);
  out.push(`${date20200229.add(months2weeks3)}`);
  out.push(`${date20200228.add(months2weeks3)}`);
  out.push(`${date20210228.add(months2weeks3)}`);
  out.push(`${date20201228.add(months2weeks3)}`);
  out.push(`${date20191228.add(months2weeks3)}`);
  out.push(`${date20210303.add(weeks1n)}`);
  out.push(`${date20200303.add(weeks1n)}`);
  out.push(`${Temporal.PlainDate.from("2021-04-02").add(weeks6n)}`);
  out.push(`${Temporal.PlainDate.from("2020-04-02").add(weeks6n)}`);
  out.push(`${Temporal.PlainDate.from("2020-03-09").add(weeks6n)}`);
  out.push(`${date20200301.add(years1weeks2n)}`);
  out.push(`${Temporal.PlainDate.from("2023-03-01").add(years1weeks2n)}`);
  out.push(`${date20200229.add(years1weeks2n)}`);
  out.push(`${date20210301.add(years1weeks2n)}`);
  out.push(`${date20200229.add(months2weeks3n)}`);
  out.push(`${date20200301.add(months2weeks3n)}`);
  out.push(`${Temporal.PlainDate.from("2019-03-01").add(months2weeks3n)}`);
  out.push(`${date20191228.add(months11weeks3n)}`);
  out.push(`${date20201228.add(months11weeks3n)}`);
  const days10 = new Temporal.Duration(0, 0, 0, 10);
  const days10n = new Temporal.Duration(0, 0, 0, -10);
  const weeks2days3 = new Temporal.Duration(0, 0, 2, 3);
  const weeks2days3n = new Temporal.Duration(0, 0, -2, -3);
  const years1months2days4 = new Temporal.Duration(1, 2, 0, 4);
  const years1months2days4n = new Temporal.Duration(-1, -2, 0, -4);
  const date20210226 = Temporal.PlainDate.from("2021-02-26");
  out.push(`${Temporal.PlainDate.from("2020-02-26").add(days10)}`);
  out.push(`${date20210226.add(days10)}`);
  out.push(`${date20200219.add(days10)}`);
  out.push(`${date20210219.add(days10)}`);
  out.push(`${date20200229.add(weeks2days3)}`);
  out.push(`${date20210228.add(weeks2days3)}`);
  out.push(`${date20200228.add(weeks2days3)}`);
  out.push(`${date20210226.add(years1months2days4)}`);
  out.push(`${Temporal.PlainDate.from("2023-02-26").add(years1months2days4)}`);
  out.push(`${Temporal.PlainDate.from("2021-12-30").add(years1months2days4)}`);
  out.push(`${Temporal.PlainDate.from("2022-12-30").add(years1months2days4)}`);
  out.push(`${Temporal.PlainDate.from("2022-12-29").add(years1months2days4)}`);
  out.push(`${date20200303.add(days10n)}`);
  out.push(`${date20210303.add(days10n)}`);
  out.push(`${Temporal.PlainDate.from("2020-03-10").add(days10n)}`);
  out.push(`${Temporal.PlainDate.from("2021-03-10").add(days10n)}`);
  out.push(`${date20200229.add(weeks2days3n)}`);
  out.push(`${date20210301.add(weeks2days3n)}`);
  out.push(`${date20200301.add(weeks2days3n)}`);
  out.push(`${Temporal.PlainDate.from("2023-03-24").add(years1months2days4n)}`);
  out.push(`${Temporal.PlainDate.from("2021-03-24").add(years1months2days4n)}`);
  out.push(`${Temporal.PlainDate.from("2023-05-01").add(years1months2days4n)}`);
  out.push(`${Temporal.PlainDate.from("2021-05-01").add(years1months2days4n)}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_add_options_object_1(): string {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const result1 = instance.add({ months: 1 }, {});
  return `${result1}`;
}

export function Temporal_PlainDate_prototype_add_overflow_adding_months_to_max_year(): string {
  const out: string[] = [];
  const maxYear = new Temporal.PlainDate(275760, 1, 1);
  const duration = new Temporal.Duration(0, 5432, 5432, 0, 0, 0, 0, 0, 0, 0);
  try { const got = maxYear.add(duration); out.push("no"); } catch (e) { out.push("thrown"); }
  const minYear = new Temporal.PlainDate(-271821, 4, 19);
  try { const got = minYear.add(duration.negated()); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_add_overflow_undefined_2(): string {
  const date = new Temporal.PlainDate(2000, 5, 31);
  const duration = new Temporal.Duration(3, 1);
  const implicit = date.add(duration, {});
  return `${implicit}`;
}

export function Temporal_PlainDate_prototype_day_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDate(2021, 7, 15)).day}`);
  out.push(`${Temporal.PlainDate.from('2019-03-18').day}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_dayOfWeek_basic(): string {
  const out: string[] = [];
  for (let i = 1; i <= 7; ++i) {
  const plainDate = new Temporal.PlainDate(1976, 11, 14 + i);
  out.push(`${plainDate.dayOfWeek}`);
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_dayOfYear_basic(): string {
  const out: string[] = [];
  for (let i = 1; i <= 7; ++i) {
  const plainDate = new Temporal.PlainDate(1976, 11, 14 + i);
  out.push(`${plainDate.dayOfYear}`);
}
  out.push(`${(new Temporal.PlainDate(1970, 1, 1)).dayOfYear}`);
  out.push(`${(new Temporal.PlainDate(2000, 1, 1)).dayOfYear}`);
  out.push(`${(new Temporal.PlainDate(2021, 1, 15)).dayOfYear}`);
  out.push(`${(new Temporal.PlainDate(2020, 2, 15)).dayOfYear}`);
  out.push(`${(new Temporal.PlainDate(2000, 2, 15)).dayOfYear}`);
  out.push(`${(new Temporal.PlainDate(2020, 3, 15)).dayOfYear}`);
  out.push(`${(new Temporal.PlainDate(2000, 3, 15)).dayOfYear}`);
  out.push(`${(new Temporal.PlainDate(2001, 3, 15)).dayOfYear}`);
  out.push(`${(new Temporal.PlainDate(2000, 12, 31)).dayOfYear}`);
  out.push(`${(new Temporal.PlainDate(2001, 12, 31)).dayOfYear}`);
  out.push(`${Temporal.PlainDate.from('2019-01-18').dayOfYear}`);
  out.push(`${Temporal.PlainDate.from('2020-02-18').dayOfYear}`);
  out.push(`${Temporal.PlainDate.from('2019-12-31').dayOfYear}`);
  out.push(`${Temporal.PlainDate.from('2000-12-31').dayOfYear}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_daysInWeek_basic(): string {
  const out: string[] = [];
  const tests = [
  new Temporal.PlainDate(1976, 1, 1),
  new Temporal.PlainDate(1976, 11, 18),
  new Temporal.PlainDate(1976, 12, 31),
];
  for (const plainDate of tests) {
  out.push(`${plainDate.daysInWeek}`);
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_daysInYear_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDate(1976, 11, 18)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(1977, 11, 18)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(1995, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(1996, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(1997, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(1998, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(1999, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(2000, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(2001, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(2002, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(2003, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(2004, 7, 15)).daysInYear}`);
  out.push(`${(new Temporal.PlainDate(2005, 7, 15)).daysInYear}`);
  out.push(`${Temporal.PlainDate.from('2019-03-18').daysInYear}`);
  out.push(`${Temporal.PlainDate.from('2020-03-18').daysInYear}`);
  out.push(`${Temporal.PlainDate.from('2021-03-18').daysInYear}`);
  out.push(`${Temporal.PlainDate.from('2022-03-18').daysInYear}`);
  out.push(`${Temporal.PlainDate.from('2023-03-18').daysInYear}`);
  out.push(`${Temporal.PlainDate.from('2024-03-18').daysInYear}`);
  out.push(`${Temporal.PlainDate.from('2025-03-18').daysInYear}`);
  out.push(`${Temporal.PlainDate.from('2026-03-18').daysInYear}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_argument_leap_second_1() {
  const instance = new Temporal.PlainDate(2016, 12, 31);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.equals(arg);
  return result1;
}

export function Temporal_PlainDate_prototype_equals_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const validStrings = [
  "2000-05-02T00+00",
  "2000-05-02T00+00:00",
  "2000-05-02T00+00:00:00,0",
  "2000-05-02T00+00:00:00.000000000",
  "2000-05-02T00+0000",
  "2000-05-02T00+000000,0",
  "2000-05-02T00+000000.000000000",
  "2000-05-02T00+00:00[UTC]",
  "2000-05-02T00+00:00[!UTC]",
  "2000-05-02T00+01[Europe/Vienna]",
  "2000-05-02T00-02:30[America/St_Johns]",
  "2000-05-02T00-02:30:00,0[America/St_Johns]",
  "2000-05-02T00-02:30:00.000000000[America/St_Johns]",
  "2000-05-02T00-0230[America/St_Johns]",
  "2000-05-02T00-023000,0[America/St_Johns]",
  "2000-05-02T00-023000.000000000[America/St_Johns]",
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

export function Temporal_PlainDate_prototype_equals_argument_string_invalid(): string {
  const out: string[] = [];
  const invalidStrings = [
  "",
  "invalid iso8601",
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
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  for (const arg of invalidStrings) {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_argument_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const validStrings = [
  "-271821-04-19",
  "-271821-04-19T01:00",
  "+275760-09-13",
  "+275760-09-13T23:00",
];
  for (const arg of validStrings) {
  instance.equals(arg);
}
  const invalidStrings = [
  "-271821-04-18",
  "-271821-04-18T23:00",
  "+275760-09-14",
  "+275760-09-14T01:00",
];
  for (const arg of invalidStrings) {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_argument_string_multiple_calendar(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_argument_string(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  out.push(`${instance.equals("2000-05-02")}`);
  out.push(`${instance.equals("2000-05-04")}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_basic(): string {
  const out: string[] = [];
  const date1 = new Temporal.PlainDate(1976, 11, 18);
  const date2 = new Temporal.PlainDate(1914, 2, 23);
  const date3 = new Temporal.PlainDate(1914, 2, 23);
  out.push(`${date1.equals(date2)}`);
  out.push(`${date2.equals(date3)}`);
  out.push(`${date2.equals(date2)}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_equals_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31",
  "-000000-10-31T00:45",
  "-000000-10-31T00:45+01:00",
  "-000000-10-31T00:45+00:00[UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.equals(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_inLeapYear_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDate(1976, 11, 18)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(1977, 11, 18)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(1995, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(1996, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(1997, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(1998, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(1999, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(2000, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(2001, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(2002, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(2003, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(2004, 7, 15)).inLeapYear}`);
  out.push(`${(new Temporal.PlainDate(2005, 7, 15)).inLeapYear}`);
  out.push(`${Temporal.PlainDate.from('2019-03-18').inLeapYear}`);
  out.push(`${Temporal.PlainDate.from('2020-03-18').inLeapYear}`);
  out.push(`${Temporal.PlainDate.from('2021-03-18').inLeapYear}`);
  out.push(`${Temporal.PlainDate.from('2022-03-18').inLeapYear}`);
  out.push(`${Temporal.PlainDate.from('2023-03-18').inLeapYear}`);
  out.push(`${Temporal.PlainDate.from('2024-03-18').inLeapYear}`);
  out.push(`${Temporal.PlainDate.from('2025-03-18').inLeapYear}`);
  out.push(`${Temporal.PlainDate.from('2026-03-18').inLeapYear}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_month_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDate(2021, 7, 15)).month}`);
  out.push(`${Temporal.PlainDate.from('2019-03-15').month}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_monthCode_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDate(2021, 7, 15)).monthCode}`);
  out.push(`${Temporal.PlainDate.from('2019-03-15').monthCode}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_monthCode_no_leap_months(): string {
  const out: string[] = [];
  for (let year = 1970; year < 1975; year++) {
  for (let month = 1; month < 13; month++) {
    const date = Temporal.PlainDate.from({
      year,
      month,
      day: 1
    });
    out.push(`${date.monthCode.endsWith("L")}`);
  }
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_monthsInYear_basic(): string {
  const out: string[] = [];
  const plainDate = new Temporal.PlainDate(1976, 11, 18);
  out.push(`${plainDate.monthsInYear}`);
  out.push(`${(new Temporal.PlainDate(1234, 7, 15)).monthsInYear}`);
  out.push(`${Temporal.PlainDate.from('2019-03-18').monthsInYear}`);
  out.push(`${Temporal.PlainDate.from('1234-03-18').monthsInYear}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_argument_leap_second_1(): string {
  const instance = new Temporal.PlainDate(2016, 12, 31);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.since(arg);
  return `${result1}`;
}

export function Temporal_PlainDate_prototype_since_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const validStrings = [
  "2000-05-02T00+00",
  "2000-05-02T00+00:00",
  "2000-05-02T00+00:00:00,0",
  "2000-05-02T00+00:00:00.000000000",
  "2000-05-02T00+0000",
  "2000-05-02T00+000000,0",
  "2000-05-02T00+000000.000000000",
  "2000-05-02T00+00:00[UTC]",
  "2000-05-02T00+00:00[!UTC]",
  "2000-05-02T00+01[Europe/Vienna]",
  "2000-05-02T00-02:30[America/St_Johns]",
  "2000-05-02T00-02:30:00,0[America/St_Johns]",
  "2000-05-02T00-02:30:00.000000000[America/St_Johns]",
  "2000-05-02T00-0230[America/St_Johns]",
  "2000-05-02T00-023000,0[America/St_Johns]",
  "2000-05-02T00-023000.000000000[America/St_Johns]",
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

export function Temporal_PlainDate_prototype_since_argument_string_invalid(): string {
  const out: string[] = [];
  const invalidStrings = [
  "",
  "invalid iso8601",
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
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  for (const arg of invalidStrings) {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_argument_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const validStrings = [
  "-271821-04-19",
  "-271821-04-19T01:00",
  "+275760-09-13",
  "+275760-09-13T23:00",
];
  for (const arg of validStrings) {
  instance.since(arg);
}
  const invalidStrings = [
  "-271821-04-18",
  "-271821-04-18T23:00",
  "+275760-09-14",
  "+275760-09-14T01:00",
];
  for (const arg of invalidStrings) {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_argument_string_multiple_calendar(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_basic_conversions(): string {
  const out: string[] = [];
  const plainDate = new Temporal.PlainDate(1969, 7, 24);
  out.push(`${plainDate.since({ year: 2019, month: 7, day: 24 })}`);
  out.push(`${plainDate.since("2019-07-24")}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_blank_result(): string {
  const out: string[] = [];
  const d1 = new Temporal.PlainDate(2025, 8, 22);
  const d2 = new Temporal.PlainDate(2025, 8, 22);
  const result = d1.since(d2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_days_in_month(): string {
  const out: string[] = [];
  const plainDate1 = Temporal.PlainDate.from("2019-01-01");
  const plainDate2 = Temporal.PlainDate.from("2019-02-01");
  const plainDate3 = Temporal.PlainDate.from("2019-03-01");
  out.push(`${plainDate2.since(plainDate1)}`);
  out.push(`${plainDate3.since(plainDate2)}`);
  const plainDate4 = Temporal.PlainDate.from("2020-02-01");
  const plainDate5 = Temporal.PlainDate.from("2020-03-01");
  out.push(`${plainDate5.since(plainDate4)}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_days_in_year(): string {
  const out: string[] = [];
  const plainDate1 = Temporal.PlainDate.from("2019-01-01");
  const plainDate2 = Temporal.PlainDate.from("2020-01-01");
  const plainDate3 = Temporal.PlainDate.from("2021-01-01");
  out.push(`${plainDate2.since(plainDate1)}`);
  out.push(`${plainDate3.since(plainDate2)}`);
  const plainDate4 = Temporal.PlainDate.from("2019-06-01");
  const plainDate5 = Temporal.PlainDate.from("2020-06-01");
  const plainDate6 = Temporal.PlainDate.from("2021-06-01");
  out.push(`${plainDate5.since(plainDate4)}`);
  out.push(`${plainDate6.since(plainDate5)}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_largestunit_default_1(): string {
  const feb20 = Temporal.PlainDate.from("2020-02-01");
  const feb21 = Temporal.PlainDate.from("2021-02-01");
  return `${feb21.since(feb20)}`;
}

export function Temporal_PlainDate_prototype_since_largestunit_default_3(): string {
  const feb20 = Temporal.PlainDate.from("2020-02-01");
  const feb21 = Temporal.PlainDate.from("2021-02-01");
  return `${feb21.since(feb20, {})}`;
}

export function Temporal_PlainDate_prototype_since_largestunit_default_5(): string {
  const feb20 = Temporal.PlainDate.from("2020-02-01");
  const feb21 = Temporal.PlainDate.from("2021-02-01");
  return `${feb21.since(feb20, { largestUnit: "days" })}`;
}

export function Temporal_PlainDate_prototype_since_largestunit_default_6(): string {
  const feb20 = Temporal.PlainDate.from("2020-02-01");
  const feb21 = Temporal.PlainDate.from("2021-02-01");
  return `${feb21.since(feb20, { largestUnit: "auto" })}`;
}

export function Temporal_PlainDate_prototype_since_largestunit_higher_units(): string {
  const out: string[] = [];
  const date = new Temporal.PlainDate(1969, 7, 24);
  const later = Temporal.PlainDate.from({ year: 2019, month: 7, day: 24 });
  const duration = later.since(date, { largestUnit: "years" });
  out.push(`${duration}`);
  const feb20 = Temporal.PlainDate.from("2020-02-01");
  const feb21 = Temporal.PlainDate.from("2021-02-01");
  out.push(`${feb21.since(feb20, { largestUnit: "years" })}`);
  out.push(`${feb21.since(feb20, { largestUnit: "months" })}`);
  out.push(`${feb21.since(feb20, { largestUnit: "weeks" })}`);
  const lastFeb20 = Temporal.PlainDate.from("2020-02-29");
  const lastFeb21 = Temporal.PlainDate.from("2021-02-28");
  out.push(`${lastFeb21.since(lastFeb20, { largestUnit: "years" })}`);
  out.push(`${lastFeb21.since(lastFeb20, { largestUnit: "months" })}`);
  out.push(`${lastFeb21.since(lastFeb20, { largestUnit: "weeks" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_largestunit_undefined_2(): string {
  const earlier = new Temporal.PlainDate(2000, 5, 2);
  const later = new Temporal.PlainDate(2001, 6, 3);
  const implicit = later.since(earlier, {});
  return `${implicit}`;
}

export function Temporal_PlainDate_prototype_since_largestunit(): string {
  const out: string[] = [];
  const pd1 = new Temporal.PlainDate(2020, 11, 1);
  const pd2 = new Temporal.PlainDate(2021, 11, 30);
  out.push(`${pd2.since(pd1)}`);
  out.push(`${pd2.since(pd1, { largestUnit: 'months' })}`);
  out.push(`${pd2.since(pd1, { largestUnit: 'years' })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_options_object_1(): string {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const result1 = instance.since(new Temporal.PlainDate(1976, 11, 18), {});
  return `${result1}`;
}

export function Temporal_PlainDate_prototype_since_round_cross_unit_boundary(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDate(2022, 1, 1);
  const later = new Temporal.PlainDate(2023, 12, 25);
  const duration = earlier.since(later, { largestUnit: "years", smallestUnit: "months", roundingMode: "expand" });
  out.push(`${duration}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_rounding_at_limits(): string {
  const out: string[] = [];
  const min = new Temporal.PlainDate(-271821, 4, 19);
  const max = new Temporal.PlainDate(275760, 9, 13);
  out.push(`${max.since(min, { largestUnit: "day", smallestUnit: "day", roundingIncrement: 2 })}`);
  out.push(`${min.since(max, { largestUnit: "day", smallestUnit: "day", roundingIncrement: 2 })}`);
  out.push(`${max.since(min, { largestUnit: "day", smallestUnit: "day", roundingIncrement: 2, roundingMode: "expand" })}`);
  out.push(`${min.since(max, { largestUnit: "day", smallestUnit: "day", roundingIncrement: 2, roundingMode: "expand" })}`);
  const minPlusOneDay = new Temporal.PlainDate(-271821, 4, 20);
  const minPlusOneWeek = new Temporal.PlainDate(-271821, 4, 26);
  const minPlusOneMonth = new Temporal.PlainDate(-271821, 5, 19);
  const minPlusOneYear = new Temporal.PlainDate(-271820, 4, 19);
  out.push(`${min.since(minPlusOneDay, { roundingIncrement: 2, roundingMode: "expand" })}`);
  out.push(`${min.since(minPlusOneWeek, { smallestUnit: "week" })}`);
  out.push(`${min.since(minPlusOneMonth, { smallestUnit: "month" })}`);
  out.push(`${min.since(minPlusOneYear, { smallestUnit: "year" })}`);
  out.push(`${new Temporal.PlainDate(-271821, 4, 19).since(new Temporal.PlainDate(-271821, 4, 20), { smallestUnit: "year" })}`);
  out.push(`${new Temporal.PlainDate(-271821, 5, 19).since(new Temporal.PlainDate(-271821, 5, 1), { smallestUnit: "month" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_rounding_near_minimum_date(): string {
  const out: string[] = [];
  const d1 = new Temporal.PlainDate(-271821, 5, 19);
  const d2 = new Temporal.PlainDate(-271821, 5, 18);
  const result = d1.since(d2, {
  largestUnit: "year",
  smallestUnit: "day",
  roundingIncrement: 2,
  roundingMode: "expand",
});
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_rounding_relative_1(): string {
  const date1 = Temporal.PlainDate.from("2019-01-01");
  const date2 = Temporal.PlainDate.from("2019-02-15");
  return `${date2.since(date1, { smallestUnit: "months", roundingMode: "halfExpand" })}`;
}

export function Temporal_PlainDate_prototype_since_rounding_relative_2(): string {
  const date1 = Temporal.PlainDate.from("2019-01-01");
  const date2 = Temporal.PlainDate.from("2019-02-15");
  return `${date1.since(date2, { smallestUnit: "months", roundingMode: "halfExpand" })}`;
}

export function Temporal_PlainDate_prototype_since_roundingincrement_out_of_range_2(): void {
  const earlier = new Temporal.PlainDate(2000, 5, 2);
  const later = new Temporal.PlainDate(2000, 5, 7);
  const got = later.since(earlier, { roundingIncrement: -1 });
}

export function Temporal_PlainDate_prototype_since_roundingincrement_out_of_range_3(): void {
  const earlier = new Temporal.PlainDate(2000, 5, 2);
  const later = new Temporal.PlainDate(2000, 5, 7);
  const got = later.since(earlier, { roundingIncrement: 0 });
}

export function Temporal_PlainDate_prototype_since_roundingincrement(): string {
  const out: string[] = [];
  const earlier = Temporal.PlainDate.from("2019-01-08");
  const later = Temporal.PlainDate.from("2021-09-07");
  out.push(`${later.since(earlier, { smallestUnit: "years", roundingIncrement: 4, roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "months", roundingIncrement: 10, roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "weeks", roundingIncrement: 12, roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "days", roundingIncrement: 100, roundingMode: "halfExpand" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_roundingmode_half_boundary_1() {
  const yearEarlier1 = new Temporal.PlainDate(2019, 1, 1);
  const yearLater = new Temporal.PlainDate(2020, 7, 2);
  return yearEarlier1.until(yearLater).total({ unit: "years", relativeTo: yearEarlier1 });
}

export function Temporal_PlainDate_prototype_since_roundingmode_half_boundary_3() {
  const monthEarlier1 = new Temporal.PlainDate(2019, 1, 1);
  const monthLater = new Temporal.PlainDate(2019, 2, 15);
  return monthEarlier1.until(monthLater).total({ unit: "months", relativeTo: monthEarlier1 });
}

export function Temporal_PlainDate_prototype_since_roundingmode_undefined_2(): string {
  const earlier = new Temporal.PlainDate(2000, 1, 1);
  const later1 = new Temporal.PlainDate(2005, 2, 20);
  const implicit1 = later1.since(earlier, { smallestUnit: "year" });
  return `${implicit1}`;
}

export function Temporal_PlainDate_prototype_since_roundingmode_undefined_4(): string {
  const earlier = new Temporal.PlainDate(2000, 1, 1);
  const later2 = new Temporal.PlainDate(2005, 12, 15);
  const implicit2 = later2.since(earlier, { smallestUnit: "year" });
  return `${implicit2}`;
}

export function Temporal_PlainDate_prototype_since_smallestunit_higher_units(): string {
  const out: string[] = [];
  const earlier = Temporal.PlainDate.from("2019-01-08");
  const later = Temporal.PlainDate.from("2021-09-07");
  out.push(`${later.since(earlier, { smallestUnit: "years", roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "months", roundingMode: "halfExpand" })}`);
  out.push(`${later.since(earlier, { smallestUnit: "weeks", roundingMode: "halfExpand" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_weeks_months(): string {
  const out: string[] = [];
  const date = new Temporal.PlainDate(1969, 7, 24);
  const laterDate = new Temporal.PlainDate(1969, 9, 4);
  out.push(`${laterDate.since(date, { largestUnit: "weeks" })}`);
  out.push(`${laterDate.since(date, { largestUnit: "months" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_since_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31",
  "-000000-10-31T00:45",
  "-000000-10-31T00:45+01:00",
  "-000000-10-31T00:45+00:00[UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.since(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_subtract_argument_invalid_property_1(): void {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const got = instance.subtract({});
}

export function Temporal_PlainDate_prototype_subtract_argument_not_object_4(): void {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const got = instance.subtract("");
}

export function Temporal_PlainDate_prototype_subtract_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const resultHours = instance.subtract("-PT24.567890123H");
  out.push(`${resultHours}`);
  const resultMinutes = instance.subtract("-PT1440.567890123M");
  out.push(`${resultMinutes}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_subtract_argument_string(): string {
  const out: string[] = [];
  const instance = Temporal.PlainDate.from({ year: 2000, month: 5, day: 2 });
  out.push(`${instance.subtract("P3D")}`);
  out.push(`${instance.subtract("-P3D")}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_subtract_balance_smaller_units_basic(): string {
  const out: string[] = [];
  const date = new Temporal.PlainDate(1976, 11, 18);
  out.push(`${date.subtract({ hours: 1 })}`);
  out.push(`${date.subtract({ minutes: 1 })}`);
  out.push(`${date.subtract({ seconds: 1 })}`);
  out.push(`${date.subtract({ milliseconds: 1 })}`);
  out.push(`${date.subtract({ microseconds: 1 })}`);
  out.push(`${date.subtract({ nanoseconds: 1 })}`);
  out.push(`${date.subtract({ hours: 24 })}`);
  out.push(`${date.subtract({ hours: 36 })}`);
  out.push(`${date.subtract({ hours: 48 })}`);
  out.push(`${date.subtract({ minutes: 1440 })}`);
  out.push(`${date.subtract({ seconds: 86400 })}`);
  out.push(`${date.subtract({ milliseconds: 86400_000 })}`);
  out.push(`${date.subtract({ microseconds: 86400_000_000 })}`);
  out.push(`${date.subtract({ nanoseconds: 86400_000_000_000 })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_subtract_balance_smaller_units(): string {
  const out: string[] = [];
  const date = new Temporal.PlainDate(2000, 5, 2);
  const duration = new Temporal.Duration(0, 0, 0, 1, 24, 1440, 86400, 86400_000, 86400_000_000, 86400_000_000_000);
  const result = date.subtract(duration);
  out.push(`${result}`);
  const resultString = date.subtract("P1DT24H1440M86400S");
  out.push(`${resultString}`);
  const resultPropBag = date.subtract({ days: 1, hours: 24, minutes: 1440, seconds: 86400, milliseconds: 86400_000, microseconds: 86400_000_000, nanoseconds: 86400_000_000_000 });
  out.push(`${resultPropBag}`);
  const negativeDuration = new Temporal.Duration(0, 0, 0, -1, -24, -1440, -86400, -86400_000, -86400_000_000, -86400_000_000_000);
  const resultNegative = date.subtract(negativeDuration);
  out.push(`${resultNegative}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_subtract_basic_1(): string {
  const date = Temporal.PlainDate.from("2019-11-18");
  return `${date.subtract({ years: 43 })}`;
}

export function Temporal_PlainDate_prototype_subtract_basic_2(): string {
  const date = Temporal.PlainDate.from("2019-11-18");
  return `${date.subtract({ months: 11 })}`;
}

export function Temporal_PlainDate_prototype_subtract_basic_3(): string {
  const date = Temporal.PlainDate.from("2019-11-18");
  return `${date.subtract({ days: 20 })}`;
}

export function Temporal_PlainDate_prototype_subtract_basic_4(): string {
  return `${Temporal.PlainDate.from('2019-02-28').subtract({ months: 1 })}`;
}

export function Temporal_PlainDate_prototype_subtract_basic_5(): string {
  const date = Temporal.PlainDate.from("2019-11-18");
  return `${date.subtract(Temporal.Duration.from('P43Y'))}`;
}

export function Temporal_PlainDate_prototype_subtract_basic_6(): string {
  return `${Temporal.PlainDate.from('1976-11-18').subtract({ years: -43 })}`;
}

export function Temporal_PlainDate_prototype_subtract_basic_7(): string {
  return `${Temporal.PlainDate.from('2018-12-18').subtract({ months: -11 })}`;
}

export function Temporal_PlainDate_prototype_subtract_basic_8(): string {
  return `${Temporal.PlainDate.from('2019-10-29').subtract({ days: -20 })}`;
}

export function Temporal_PlainDate_prototype_subtract_basic_9(): string {
  return `${Temporal.PlainDate.from('2019-01-28').subtract({ months: -1 })}`;
}

export function Temporal_PlainDate_prototype_subtract_blank_duration(): string {
  const out: string[] = [];
  const d = new Temporal.PlainDate(2025, 8, 22);
  const blank = new Temporal.Duration();
  const result = d.subtract(blank);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_subtract_options_object_1(): string {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const result1 = instance.subtract({ months: 1 }, {});
  return `${result1}`;
}

export function Temporal_PlainDate_prototype_subtract_overflow_constrain(): string {
  const out: string[] = [];
  const mar31 = Temporal.PlainDate.from("2020-03-31");
  out.push(`${mar31.subtract({ months: 1 }, { overflow: "constrain" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_subtract_overflow_reject(): string {
  const out: string[] = [];
  const mar31 = Temporal.PlainDate.from("2020-03-31");
  try { const got = mar31.subtract({ months: 1 }, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_subtract_overflow_subtracting_months_from_min_year(): string {
  const out: string[] = [];
  const minYear = new Temporal.PlainDate(-271821, 4, 19);
  const duration = new Temporal.Duration(0, 5432, 5432, 0, 0, 0, 0, 0, 0, 0);
  try { const got = minYear.subtract(duration); out.push("no"); } catch (e) { out.push("thrown"); }
  const maxYear = new Temporal.PlainDate(275760, 1, 1);
  try { const got = maxYear.subtract(duration.negated()); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_subtract_overflow_undefined_2(): string {
  const date = new Temporal.PlainDate(2000, 5, 31);
  const duration = new Temporal.Duration(3, 1);
  const implicit = date.subtract(duration, {});
  return `${implicit}`;
}

export function Temporal_PlainDate_prototype_toJSON_year_format(): string {
  const out: string[] = [];
  let instance = new Temporal.PlainDate(-100000, 12, 3);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(-10000, 4, 5);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(-9999, 6, 7);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(-1000, 8, 9);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(-999, 10, 9);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(-1, 8, 7);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(0, 6, 5);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(1, 4, 3);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(999, 2, 10);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(1000, 1, 23);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(9999, 4, 5);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(10000, 6, 7);
  out.push(`${instance.toJSON()}`);
  instance = new Temporal.PlainDate(100000, 8, 9);
  out.push(`${instance.toJSON()}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_object_1(): string {
  const plainDate = new Temporal.PlainDate(2000, 5, 2);
  const withOverflow = plainDate.toPlainDateTime({ hour: 25, minute: 70, second: 23 });
  return `${withOverflow}`;
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_string_critical_unknown_annotation(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toPlainDateTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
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
  const result = instance.toPlainDateTime(arg);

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
  try { const got = instance.toPlainDateTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toPlainDateTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_string_multiple_calendar(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toPlainDateTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_string_multiple_time_zone(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toPlainDateTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_string_no_implicit_midnight(): string {
  const out: string[] = [];
  const arg = "2019-10-01";
  const instance = new Temporal.PlainDate(2000, 5, 2);
  try { const got = instance.toPlainDateTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_string_too_many_decimals(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { instance.toPlainDateTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_string_with_time_designator(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 1, 1);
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
  const result = instance.toPlainDateTime(arg);
  out.push(`${result}`);
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
  "09:00:00Z[UTC]",
  "09:00:00Z",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toPlainDateTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_basic_1(): string {
  const date = new Temporal.PlainDate(2000, 5, 2);
  const string = date.toPlainDateTime("11:30:23");
  return `${string}`;
}

export function Temporal_PlainDate_prototype_toPlainDateTime_basic_3(): string {
  const date = new Temporal.PlainDate(2000, 5, 2);
  const optionBag = date.toPlainDateTime({ hour: 11, minute: 30, second: 23 });
  return `${optionBag}`;
}

export function Temporal_PlainDate_prototype_toPlainDateTime_basic_5(): string {
  const date = new Temporal.PlainDate(2000, 5, 2);
  const plainTime = date.toPlainDateTime(Temporal.PlainTime.from("11:30:23"));
  return `${plainTime}`;
}

export function Temporal_PlainDate_prototype_toPlainDateTime_basic_7(): string {
  const date = new Temporal.PlainDate(2000, 5, 2);
  const plainDateTime = date.toPlainDateTime(Temporal.PlainDateTime.from("1999-07-14T11:30:23"));
  return `${plainDateTime}`;
}

export function Temporal_PlainDate_prototype_toPlainDateTime_basic_9(): string {
  const date = new Temporal.PlainDate(2000, 5, 2);
  const zonedDateTime = date.toPlainDateTime(Temporal.ZonedDateTime.from("1999-07-14T11:30:23Z[UTC]"));
  return `${zonedDateTime}`;
}

export function Temporal_PlainDate_prototype_toPlainDateTime_leap_second_1(): string {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.toPlainDateTime(arg);
  return `${result1}`;
}

export function Temporal_PlainDate_prototype_toPlainDateTime_limits(): string {
  const out: string[] = [];
  const midnight = new Temporal.PlainTime(0, 0);
  const firstNs = new Temporal.PlainTime(0, 0, 0, 0, 0, 1);
  const lastNs = new Temporal.PlainTime(23, 59, 59, 999, 999, 999);
  const min = new Temporal.PlainDate(-271821, 4, 19);
  const max = new Temporal.PlainDate(275760, 9, 13);
  try { const got = min.toPlainDateTime(midnight); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${max.toPlainDateTime(midnight)}`);
  out.push(`${min.toPlainDateTime(firstNs)}`);
  out.push(`${max.toPlainDateTime(lastNs)}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toPlainDateTime_time_invalid_1(): void {
  const plainDate = new Temporal.PlainDate(2000, 5, 2);
  const got = plainDate.toPlainDateTime({});
}

export function Temporal_PlainDate_prototype_toPlainDateTime_time_undefined_2(): string {
  const date = new Temporal.PlainDate(2000, 5, 2);
  const implicit = date.toPlainDateTime();
  return `${implicit}`;
}

export function Temporal_PlainDate_prototype_toPlainDateTime_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toPlainDateTime(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toString_basic(): string {
  const out: string[] = [];
  const date1 = new Temporal.PlainDate(1976, 11, 18);
  out.push(`${date1.toString()}`);
  const date2 = new Temporal.PlainDate(1914, 2, 23);
  out.push(`${date2.toString()}`);
  const date3 = new Temporal.PlainDate(1996, 2, 29);
  out.push(`${date3.toString()}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toString_year_format(): string {
  const out: string[] = [];
  let instance = new Temporal.PlainDate(-100000, 12, 3);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(-10000, 4, 5);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(-9999, 6, 7);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(-1000, 8, 9);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(-999, 10, 9);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(-1, 8, 7);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(0, 6, 5);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(1, 4, 3);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(999, 2, 10);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(1000, 1, 23);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(9999, 4, 5);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(10000, 6, 7);
  out.push(`${instance.toString()}`);
  instance = new Temporal.PlainDate(100000, 8, 9);
  out.push(`${instance.toString()}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_argument_string_critical_unknown_annotation(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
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
  const result = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" });

  out.push(`${result.epochNanoseconds}`);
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
  try { const got = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" }); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_argument_string_multiple_calendar(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_argument_string_multiple_time_zone(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_argument_string_no_implicit_midnight(): string {
  const out: string[] = [];
  const arg = "2019-10-01";
  const instance = new Temporal.PlainDate(2000, 5, 2);
  try { const got = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_argument_string_too_many_decimals(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_argument_string_with_time_designator(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 1, 1);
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
  const result = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" });
  out.push(`${result.epochNanoseconds}`);
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
  "09:00:00Z[UTC]",
  "09:00:00Z",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_basic(): string {
  const out: string[] = [];
  const plainDate = Temporal.PlainDate.from("2020-01-01");
  const timeZone = "UTC";
  const plainTime = Temporal.PlainTime.from("12:00");
  let result = plainDate.toZonedDateTime({ timeZone, plainTime });
  out.push(`${result.toString()}`);
  result = plainDate.toZonedDateTime(timeZone);
  out.push(`${result.toString()}`);
  result = plainDate.toZonedDateTime({ timeZone, plainTime });
  out.push(`${result.toString()}`);
  result = plainDate.toZonedDateTime({ timeZone, plainTime: "12:00" });
  out.push(`${result.toString()}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_get_epoch_nanoseconds_for_throws_1(): void {
  const minDate = new Temporal.PlainDate(-271821, 4, 19);
  const oneHourPastMidnight = new Temporal.PlainTime(1);
  const got = minDate.toZonedDateTime({
  timeZone: "UTC",
  plainTime: oneHourPastMidnight,
});
}

export function Temporal_PlainDate_prototype_toZonedDateTime_get_epoch_nanoseconds_for_throws_2(): void {
  const minDate = new Temporal.PlainDate(-271821, 4, 19);
  const oneHourPastMidnight = new Temporal.PlainTime(1);
  const got = minDate.toZonedDateTime({
  timeZone: "+00",
  plainTime: oneHourPastMidnight,
});
}

export function Temporal_PlainDate_prototype_toZonedDateTime_get_start_of_day_throws(): string {
  const out: string[] = [];
  const minDate = new Temporal.PlainDate(-271821, 4, 19);
  const minDateTime = new Temporal.PlainDate(-271821, 4, 20);
  const maxDate = new Temporal.PlainDate(275760, 9, 13);
  try { const got = minDate.toZonedDateTime("UTC"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = minDate.toZonedDateTime("+00"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = minDateTime.toZonedDateTime("+01"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = maxDate.toZonedDateTime("-01"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_leap_second_1() {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" });
  return result1.epochNanoseconds;
}

export function Temporal_PlainDate_prototype_toZonedDateTime_timezone_case_insensitive(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const timeZone = 'uTc';
  const result = instance.toZonedDateTime(timeZone);
  out.push(`${result.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_timezone_string_datetime(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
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

export function Temporal_PlainDate_prototype_toZonedDateTime_timezone_string_leap_second(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  let timeZone = "2016-12-31T23:59:60+00:00[UTC]";
  const result = instance.toZonedDateTime(timeZone);
  out.push(`${result.timeZoneId}`);
  timeZone = "2021-08-19T17:30:45.123456789+23:59[+23:59:60]";
  try { const got = instance.toZonedDateTime(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_timezone_string_multiple_offsets(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const timeZone = "2021-08-19T17:30:45.123456789-12:12[+01:46]";
  const result = instance.toZonedDateTime(timeZone);
  out.push(`${result.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_timezone_string_sub_minute_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(1970, 1, 1);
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

export function Temporal_PlainDate_prototype_toZonedDateTime_timezone_string_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31T17:45Z",
  "-000000-10-31T17:45+00:00[UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((timeZone) => {
  try { const got = instance.toZonedDateTime(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_timezone_string(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  ["UTC", "+01:30"].forEach((timeZone) => {
  const result = instance.toZonedDateTime(timeZone);
  out.push(`${result.timeZoneId}`);
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_toZonedDateTime_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-12-07T03:24:30",
  "-000000-12-07T03:24:30+01:00",
  "-000000-12-07T03:24:30+00:00[UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.toZonedDateTime({ plainTime: arg, timeZone: "UTC" }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_argument_leap_second_1(): string {
  const instance = new Temporal.PlainDate(2016, 12, 31);
  let arg = "2016-12-31T23:59:60";
  const result1 = instance.until(arg);
  return `${result1}`;
}

export function Temporal_PlainDate_prototype_until_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[!foo=bar]",
  "1970-01-01T00:00[!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const validStrings = [
  "2000-05-02T00+00",
  "2000-05-02T00+00:00",
  "2000-05-02T00+00:00:00,0",
  "2000-05-02T00+00:00:00.000000000",
  "2000-05-02T00+0000",
  "2000-05-02T00+000000,0",
  "2000-05-02T00+000000.000000000",
  "2000-05-02T00+00:00[UTC]",
  "2000-05-02T00+00:00[!UTC]",
  "2000-05-02T00+01[Europe/Vienna]",
  "2000-05-02T00-02:30[America/St_Johns]",
  "2000-05-02T00-02:30:00,0[America/St_Johns]",
  "2000-05-02T00-02:30:00.000000000[America/St_Johns]",
  "2000-05-02T00-0230[America/St_Johns]",
  "2000-05-02T00-023000,0[America/St_Johns]",
  "2000-05-02T00-023000.000000000[America/St_Johns]",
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

export function Temporal_PlainDate_prototype_until_argument_string_invalid(): string {
  const out: string[] = [];
  const invalidStrings = [
  "",
  "invalid iso8601",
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
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  for (const arg of invalidStrings) {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_argument_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const validStrings = [
  "-271821-04-19",
  "-271821-04-19T01:00",
  "+275760-09-13",
  "+275760-09-13T23:00",
];
  for (const arg of validStrings) {
  instance.until(arg);
}
  const invalidStrings = [
  "-271821-04-18",
  "-271821-04-18T23:00",
  "+275760-09-14",
  "+275760-09-14T01:00",
];
  for (const arg of invalidStrings) {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_argument_string_multiple_calendar(): string {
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
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01[UTC][UTC]",
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891",
  "1970-01-01T00:00:00.1234567890",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_argument_string_with_utc_designator(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2019-10-01T09:00:00Z",
  "2019-10-01T09:00:00Z[UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_basic_conversions(): string {
  const out: string[] = [];
  const plainDate = new Temporal.PlainDate(1969, 7, 24);
  out.push(`${plainDate.until({ year: 2019, month: 7, day: 24 })}`);
  out.push(`${plainDate.until("2019-07-24")}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_blank_result(): string {
  const out: string[] = [];
  const d1 = new Temporal.PlainDate(2025, 8, 22);
  const d2 = new Temporal.PlainDate(2025, 8, 22);
  const result = d1.until(d2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_largestunit_default_1(): string {
  const feb20 = Temporal.PlainDate.from("2020-02-01");
  const feb21 = Temporal.PlainDate.from("2021-02-01");
  return `${feb20.until(feb21)}`;
}

export function Temporal_PlainDate_prototype_until_largestunit_default_3(): string {
  const feb20 = Temporal.PlainDate.from("2020-02-01");
  const feb21 = Temporal.PlainDate.from("2021-02-01");
  return `${feb20.until(feb21, {})}`;
}

export function Temporal_PlainDate_prototype_until_largestunit_default_5(): string {
  const feb20 = Temporal.PlainDate.from("2020-02-01");
  const feb21 = Temporal.PlainDate.from("2021-02-01");
  return `${feb20.until(feb21, { largestUnit: "days" })}`;
}

export function Temporal_PlainDate_prototype_until_largestunit_default_6(): string {
  const feb20 = Temporal.PlainDate.from("2020-02-01");
  const feb21 = Temporal.PlainDate.from("2021-02-01");
  return `${feb20.until(feb21, { largestUnit: "auto" })}`;
}

export function Temporal_PlainDate_prototype_until_largestunit_undefined_2(): string {
  const earlier = new Temporal.PlainDate(2000, 5, 2);
  const later = new Temporal.PlainDate(2001, 6, 3);
  const implicit = earlier.until(later, {});
  return `${implicit}`;
}

export function Temporal_PlainDate_prototype_until_no_options(): string {
  const out: string[] = [];
  out.push(`${Temporal.PlainDate.from("2021-07-16").until("2021-07-16")}`);
  out.push(`${Temporal.PlainDate.from("2021-07-16").until("2021-07-17")}`);
  out.push(`${Temporal.PlainDate.from("2021-07-16").until("2021-08-17")}`);
  out.push(`${Temporal.PlainDate.from("2021-07-16").until("2021-09-16")}`);
  out.push(`${Temporal.PlainDate.from("2021-07-16").until("2022-07-16")}`);
  out.push(`${Temporal.PlainDate.from("2021-07-16").until("2031-07-16")}`);
  out.push(`${Temporal.PlainDate.from("2021-07-17").until("2021-07-16")}`);
  out.push(`${Temporal.PlainDate.from("2021-08-17").until("2021-07-16")}`);
  out.push(`${Temporal.PlainDate.from("2021-09-16").until("2021-07-16")}`);
  out.push(`${Temporal.PlainDate.from("2022-07-16").until("2021-07-16")}`);
  out.push(`${Temporal.PlainDate.from("2031-07-16").until("2021-07-16")}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_options_object_1(): string {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const result1 = instance.until(new Temporal.PlainDate(1976, 11, 18), {});
  return `${result1}`;
}

export function Temporal_PlainDate_prototype_until_round_cross_unit_boundary(): string {
  const out: string[] = [];
  const earlier = new Temporal.PlainDate(2022, 1, 1);
  const later = new Temporal.PlainDate(2023, 12, 25);
  const duration = earlier.until(later, { largestUnit: "years", smallestUnit: "months", roundingMode: "expand" });
  out.push(`${duration}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_rounding_at_limits(): string {
  const out: string[] = [];
  const min = new Temporal.PlainDate(-271821, 4, 19);
  const max = new Temporal.PlainDate(275760, 9, 13);
  out.push(`${min.until(max, { largestUnit: "day", smallestUnit: "day", roundingIncrement: 2 })}`);
  out.push(`${max.until(min, { largestUnit: "day", smallestUnit: "day", roundingIncrement: 2 })}`);
  out.push(`${min.until(max, { largestUnit: "day", smallestUnit: "day", roundingIncrement: 2, roundingMode: "expand" })}`);
  out.push(`${max.until(min, { largestUnit: "day", smallestUnit: "day", roundingIncrement: 2, roundingMode: "expand" })}`);
  const minPlusOneDay = new Temporal.PlainDate(-271821, 4, 20);
  const minPlusOneWeek = new Temporal.PlainDate(-271821, 4, 26);
  const minPlusOneMonth = new Temporal.PlainDate(-271821, 5, 19);
  const minPlusOneYear = new Temporal.PlainDate(-271820, 4, 19);
  out.push(`${min.until(minPlusOneDay, { roundingIncrement: 2, roundingMode: "expand" })}`);
  out.push(`${min.until(minPlusOneWeek, { smallestUnit: "week" })}`);
  out.push(`${min.until(minPlusOneMonth, { smallestUnit: "month" })}`);
  out.push(`${min.until(minPlusOneYear, { smallestUnit: "year" })}`);
  out.push(`${new Temporal.PlainDate(-271821, 4, 19).until(new Temporal.PlainDate(-271821, 4, 20), { smallestUnit: "year" })}`);
  out.push(`${new Temporal.PlainDate(-271821, 5, 19).until(new Temporal.PlainDate(-271821, 5, 1), { smallestUnit: "month" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_rounding_near_minimum_date(): string {
  const out: string[] = [];
  const d1 = new Temporal.PlainDate(-271821, 5, 19);
  const d2 = new Temporal.PlainDate(-271821, 5, 18);
  const result = d1.until(d2, {
  largestUnit: "year",
  smallestUnit: "day",
  roundingIncrement: 2,
  roundingMode: "expand",
});
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_rounding_relative_1(): string {
  const date1 = Temporal.PlainDate.from("2019-01-01");
  const date2 = Temporal.PlainDate.from("2019-02-15");
  return `${date1.until(date2, { smallestUnit: "months", roundingMode: "halfExpand" })}`;
}

export function Temporal_PlainDate_prototype_until_rounding_relative_2(): string {
  const date1 = Temporal.PlainDate.from("2019-01-01");
  const date2 = Temporal.PlainDate.from("2019-02-15");
  return `${date2.until(date1, { smallestUnit: "months", roundingMode: "halfExpand" })}`;
}

export function Temporal_PlainDate_prototype_until_roundingincrement_out_of_range_2(): void {
  const earlier = new Temporal.PlainDate(2000, 5, 2);
  const later = new Temporal.PlainDate(2000, 5, 7);
  const got = earlier.until(later, { roundingIncrement: -1 });
}

export function Temporal_PlainDate_prototype_until_roundingincrement_out_of_range_3(): void {
  const earlier = new Temporal.PlainDate(2000, 5, 2);
  const later = new Temporal.PlainDate(2000, 5, 7);
  const got = earlier.until(later, { roundingIncrement: 0 });
}

export function Temporal_PlainDate_prototype_until_roundingincrement(): string {
  const out: string[] = [];
  const earlier = Temporal.PlainDate.from("2019-01-08");
  const later = Temporal.PlainDate.from("2021-09-07");
  out.push(`${earlier.until(later, { smallestUnit: "years", roundingIncrement: 4, roundingMode: "halfExpand" })}`);
  out.push(`${earlier.until(later, { smallestUnit: "months", roundingIncrement: 10, roundingMode: "halfExpand" })}`);
  out.push(`${earlier.until(later, { smallestUnit: "weeks", roundingIncrement: 12, roundingMode: "halfExpand" })}`);
  out.push(`${earlier.until(later, { smallestUnit: "days", roundingIncrement: 100, roundingMode: "halfExpand" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_roundingmode_undefined_2(): string {
  const earlier = new Temporal.PlainDate(2000, 1, 1);
  const later1 = new Temporal.PlainDate(2005, 2, 20);
  const implicit1 = earlier.until(later1, { smallestUnit: "year" });
  return `${implicit1}`;
}

export function Temporal_PlainDate_prototype_until_roundingmode_undefined_4(): string {
  const earlier = new Temporal.PlainDate(2000, 1, 1);
  const later2 = new Temporal.PlainDate(2005, 12, 15);
  const implicit2 = earlier.until(later2, { smallestUnit: "year" });
  return `${implicit2}`;
}

export function Temporal_PlainDate_prototype_until_smallestunit_higher_units(): string {
  const out: string[] = [];
  const earlier = Temporal.PlainDate.from("2019-01-08");
  const later = Temporal.PlainDate.from("2021-09-07");
  out.push(`${earlier.until(later, { smallestUnit: "years", roundingMode: "halfExpand" })}`);
  out.push(`${earlier.until(later, { smallestUnit: "months", roundingMode: "halfExpand" })}`);
  out.push(`${earlier.until(later, { smallestUnit: "weeks", roundingMode: "halfExpand" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_weeks_months(): string {
  const out: string[] = [];
  const date = new Temporal.PlainDate(1969, 7, 24);
  const laterDate = new Temporal.PlainDate(1969, 9, 4);
  out.push(`${date.until(laterDate, { largestUnit: "weeks" })}`);
  out.push(`${date.until(laterDate, { largestUnit: "months" })}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_until_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31",
  "-000000-10-31T00:45",
  "-000000-10-31T00:45+01:00",
  "-000000-10-31T00:45+00:00[UTC]",
];
  const instance = new Temporal.PlainDate(2000, 5, 2);
  invalidStrings.forEach((arg) => {
  try { const got = instance.until(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_valueOf_basic_2(): void {
  const plainDate = Temporal.PlainDate.from("1963-02-13");
  const got = Temporal.PlainDate.compare(plainDate, plainDate) < 0;
}

export function Temporal_PlainDate_prototype_valueOf_basic_3(): void {
  const plainDate = Temporal.PlainDate.from("1963-02-13");
  const got = Temporal.PlainDate.compare(plainDate, plainDate) <= 0;
}

export function Temporal_PlainDate_prototype_valueOf_basic_4(): void {
  const plainDate = Temporal.PlainDate.from("1963-02-13");
  const got = Temporal.PlainDate.compare(plainDate, plainDate) > 0;
}

export function Temporal_PlainDate_prototype_valueOf_basic_5(): void {
  const plainDate = Temporal.PlainDate.from("1963-02-13");
  const got = Temporal.PlainDate.compare(plainDate, plainDate) >= 0;
}

export function Temporal_PlainDate_prototype_valueOf_basic_6() {
  const plainDate = Temporal.PlainDate.from("1963-02-13");
  return plainDate.equals(plainDate);
}

export function Temporal_PlainDate_prototype_valueOf_basic_7() {
  const plainDate = Temporal.PlainDate.from("1963-02-13");
  const plainDate2 = Temporal.PlainDate.from("1963-02-13");
  return plainDate.equals(plainDate2);
}

export function Temporal_PlainDate_prototype_valueOf_basic_8() {
  const plainDate = Temporal.PlainDate.from("1963-02-13");
  return !plainDate.equals(plainDate);
}

export function Temporal_PlainDate_prototype_valueOf_basic_9() {
  const plainDate = Temporal.PlainDate.from("1963-02-13");
  const plainDate2 = Temporal.PlainDate.from("1963-02-13");
  return !plainDate.equals(plainDate2);
}

export function Temporal_PlainDate_prototype_weekOfYear_basic(): string {
  const out: string[] = [];
  for (let i = 29; i <= 31; ++i) {
  const plainDate = new Temporal.PlainDate(1975, 12, i);
  out.push(`${plainDate.weekOfYear}`);
}
  for (let i = 1; i <= 4; ++i) {
  const plainDate = new Temporal.PlainDate(1976, 1, i);
  out.push(`${plainDate.weekOfYear}`);
}
  for (let i = 5; i <= 11; ++i) {
  const plainDate = new Temporal.PlainDate(1976, 1, i);
  out.push(`${plainDate.weekOfYear}`);
}
  for (let i = 20; i <= 26; ++i) {
  const plainDate = new Temporal.PlainDate(1976, 12, i);
  out.push(`${plainDate.weekOfYear}`);
}
  for (let i = 27; i <= 31; ++i) {
  const plainDate = new Temporal.PlainDate(1976, 12, i);
  out.push(`${plainDate.weekOfYear}`);
}
  for (let i = 1; i <= 2; ++i) {
  const plainDate = new Temporal.PlainDate(1977, 1, i);
  out.push(`${plainDate.weekOfYear}`);
}
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_with_leap_year_2(): string {
  const leapDay = new Temporal.PlainDate(2016, 2, 29);
  return `${leapDay.with({ year: 2018 })}`;
}

export function Temporal_PlainDate_prototype_with_options_object_1(): string {
  const instance = new Temporal.PlainDate(2000, 5, 2);
  const result1 = instance.with({ day: 5 }, {});
  return `${result1}`;
}

export function Temporal_PlainDate_prototype_with_overflow_undefined_2(): string {
  const date = new Temporal.PlainDate(2000, 5, 2);
  const implicit = date.with({ month: 15 }, {});
  return `${implicit}`;
}

export function Temporal_PlainDate_prototype_with_overflow_1(): void {
  const date = new Temporal.PlainDate(1976, 11, 18);
  const got = date.with({ year: -300000 });
}

export function Temporal_PlainDate_prototype_with_overflow_2(): void {
  const date = new Temporal.PlainDate(1976, 11, 18);
  const got = date.with({ year: 300000 });
}

export function Temporal_PlainDate_prototype_with_overflow_3(): void {
  const date = new Temporal.PlainDate(1976, 11, 18);
  const got = date.with({ month: 0 });
}

export function Temporal_PlainDate_prototype_with_overflow_4(): string {
  const date = new Temporal.PlainDate(1976, 11, 18);
  return `${date.with({ month: 13 })}`;
}

export function Temporal_PlainDate_prototype_with_overflow_5(): void {
  const date = new Temporal.PlainDate(1976, 11, 18);
  date.with({ month: 13 }, { overflow: "reject" });
}

export function Temporal_PlainDate_prototype_with_overflow_7(): void {
  const date = new Temporal.PlainDate(1976, 11, 18);
  const got = date.with({ day: 0 });
}

export function Temporal_PlainDate_prototype_with_overflow_8(): string {
  const date = new Temporal.PlainDate(1976, 11, 18);
  return `${date.with({ day: 31 })}`;
}

export function Temporal_PlainDate_prototype_with_overflow_9(): void {
  const date = new Temporal.PlainDate(1976, 11, 18);
  date.with({ day: 31 }, { overflow: "reject" });
}

export function Temporal_PlainDate_prototype_year_basic(): string {
  const out: string[] = [];
  out.push(`${(new Temporal.PlainDate(2021, 7, 15)).year}`);
  out.push(`${Temporal.PlainDate.from('2019-03-15').year}`);
  return out.join("\n");
}

export function Temporal_PlainDate_prototype_yearOfWeek_basic(): string {
  const out: string[] = [];
  for (let i = 29; i <= 31; ++i) {
  const plainDate = new Temporal.PlainDate(1975, 12, i);
  out.push(`${plainDate.yearOfWeek}`);
}
  for (let i = 1; i <= 11; ++i) {
  const plainDate = new Temporal.PlainDate(1976, 1, i);
  out.push(`${plainDate.yearOfWeek}`);
}
  for (let i = 20; i <= 31; ++i) {
  const plainDate = new Temporal.PlainDate(1976, 12, i);
  out.push(`${plainDate.yearOfWeek}`);
}
  for (let i = 1; i <= 2; ++i) {
  const plainDate = new Temporal.PlainDate(1977, 1, i);
  out.push(`${plainDate.yearOfWeek}`);
}
  return out.join("\n");
}
