export function Temporal_ZonedDateTime_from_argument_object_3(): string {
  return `${Temporal.ZonedDateTime.from({ year: 1976, month: 11, day: 18, millisecond: 123, timeZone: "UTC" }).toPlainDateTime()}`;
}

export function Temporal_ZonedDateTime_from_argument_propertybag_timezone_string_datetime(): string {
  const out: string[] = [];
  let timeZone = "2021-08-19T17:30";
  try { const got = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone }); out.push("no"); } catch (e) { out.push("thrown"); }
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
  try { const got = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  timeZone = "2021-08-19T17:30Z";
  const result1 = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone });
  out.push(`${result1.timeZoneId}`);
  timeZone = "2021-08-19T17:30-07:00";
  const result2 = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone });
  out.push(`${result2.timeZoneId}`);
  timeZone = "2021-08-19T17:30[UTC]";
  const result3 = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone });
  out.push(`${result3.timeZoneId}`);
  timeZone = "2021-08-19T17:30Z[UTC]";
  const result4 = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone });
  out.push(`${result4.timeZoneId}`);
  timeZone = "2021-08-19T17:30-07:00[UTC]";
  const result5 = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone });
  out.push(`${result5.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_propertybag_timezone_string_leap_second(): string {
  const out: string[] = [];
  let timeZone = "2016-12-31T23:59:60+00:00[UTC]";
  const result = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone });
  out.push(`${result.timeZoneId}`);
  timeZone = "2021-08-19T17:30:45.123456789+23:59[+23:59:60]";
  try { const got = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_propertybag_timezone_string_multiple_offsets(): string {
  const out: string[] = [];
  const timeZone = "2021-08-19T17:30:45.123456789-12:12[+01:46]";
  const result = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone });
  out.push(`${result.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_propertybag_timezone_string_sub_minute_offset(): string {
  const out: string[] = [];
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
  try { const got = Temporal.ZonedDateTime.from({ year: 2020, month: 5, day: 2, timeZone }); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_propertybag_timezone_string_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31T17:45Z",
  "-000000-10-31T17:45+00:00[UTC]",
];
  invalidStrings.forEach((timeZone) => {
  try { const got = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_propertybag_timezone_string(): string {
  const out: string[] = [];
  ["UTC", "+01:30"].forEach((timeZone) => {
  const result = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone });
  out.push(`${result.timeZoneId}`);
});
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[UTC][!foo=bar]",
  "1970-01-01T00:00[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.ZonedDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const validStrings = [
  "1970-01-01T00Z[UTC]",
  "1970-01-01T00Z[!UTC]",
  "1970-01-01T00+00[UTC]",
  "1970-01-01T00+00:00[UTC]",
  "1970-01-01T00+00:00:00,0[UTC]",
  "1970-01-01T00+00:00:00.000000000[UTC]",
  "1970-01-01T00+0000[UTC]",
  "1970-01-01T00+000000,0[UTC]",
  "1970-01-01T00+000000.000000000[UTC]",
  "1970-01-01T00+00:00[!UTC]",
  "1970-01-01T00-00[UTC]",
  "1970-01-01T00-00:00[UTC]",
  "1970-01-01T00-00:00:00,0[UTC]",
  "1970-01-01T00-00:00:00.000000000[UTC]",
  "1970-01-01T00-0000[UTC]",
  "1970-01-01T00-000000,0[UTC]",
  "1970-01-01T00-000000.000000000[UTC]",
];
  for (const arg of validStrings) {
  const result = Temporal.ZonedDateTime.from(arg);

  out.push(`${result.timeZoneId}`);
}
  const invalidStrings = [
  "2022-09-15Z[UTC]",
  "2022-09-15Z[Europe/Vienna]",
  "2022-09-15+00:00[UTC]",
  "2022-09-15-02:30[America/St_Johns]",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.ZonedDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_decimal_places(): string {
  const out: string[] = [];
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.1-08:00[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.12-08:00[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.123-08:00[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.1234-08:00[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.12345-08:00[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.123456-08:00[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.1234567-08:00[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.12345678-08:00[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.123456789-08:00[-08:00]")}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_invalid(): string {
  const out: string[] = [];
  const invalidStrings = [
  "2025-01-01T00:00:00+00:0000[UTC]",
  "2025-01-01T00:00:00+0000:00[UTC]",
  "202501-01T00:00:00+00:00[UTC]",
  "2025-0101T00:00:00+00:00[UTC]",
  "2025-01-01T00:0000+00:00[UTC]",
  "2025-01-01T0000:00+00:00[UTC]",
];
  invalidStrings.forEach((s) => {
  try { const got = Temporal.ZonedDateTime.from(s); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "1976-11-18T15:23:30.12-02:00[\u221202:00]",
  "1976-11-18T15:23:30.12\u221202:00[\u221202:00]",
  "\u2212009999-11-18T15:23:30.12[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.ZonedDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00[UTC][!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.ZonedDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00[UTC][UTC]",
  "1970-01-01T00:00[!UTC][UTC]",
  "1970-01-01T00:00[UTC][!UTC]",
  "1970-01-01T00:00[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00[UTC][foo=bar][UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.ZonedDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_negative_extended_year(): string {
  const out: string[] = [];
  out.push(`${Temporal.ZonedDateTime.from("-009999-11-18T15:23:30.12+00:00[UTC]")}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_no_junk_at_end(): string {
  const out: string[] = [];
  try { const got = Temporal.ZonedDateTime.from("1976-11-18T15:23:30.123456789-08:00[-08:00]junk"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_optional_parts(): string {
  const out: string[] = [];
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30-08[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15-08:00[-08:00]")}`);
  out.push(`${Temporal.ZonedDateTime.from("2020-01-01[+09:00]")}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_start_of_day_not_valid_epoch_nanoseconds(): string {
  const out: string[] = [];
  try { const got = Temporal.ZonedDateTime.from("-271821-04-20[+01]"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.ZonedDateTime.from("+275760-09-13[-01]"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_sub_minute_offset(): string {
  const out: string[] = [];
  for (const str of [
  "2021-08-19T17:30:45.123456789-12:12:59.9[-12:12:59.9]",
  "2021-08-19T17:30:45-12:12:59[-12:12:59]",
  "2021-08-19T17:30:45-121259[-121259]",
  "2021-08-19T17:30:45+15:59:00[+15:59:00]",
  "2021-08-19T17:30:45-170100[-170100]",
]) {
  try { const got = Temporal.ZonedDateTime.from(str); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891Z[UTC]",
  "1970-01-01T00:00:00.1234567890Z[UTC]",
  "1970-01-01T00+00:00:00.0000000000Z[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { Temporal.ZonedDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string_variant_decimal_separator(): string {
  const out: string[] = [];
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30,12-08:00[-08:00]")}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_argument_string(): string {
  const out: string[] = [];
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30[UTC]").toPlainDateTime()}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.001[UTC]").toPlainDateTime()}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.001123[UTC]").toPlainDateTime()}`);
  out.push(`${Temporal.ZonedDateTime.from("1976-11-18T15:23:30.001123456[UTC]").toPlainDateTime()}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_calendarresolvefields_error_ordering_8(): void {
  const got = Temporal.ZonedDateTime.from({ year: 2021, month: 1, day: 32, timeZone: "UTC" }, { overflow: "reject" });
}

export function Temporal_ZonedDateTime_from_constrain_has_no_effect_on_invalid_iso_string(): string {
  const out: string[] = [];
  try { const got = Temporal.ZonedDateTime.from("2020-13-34T24:60[-08:00]", { overflow: "constrain" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_leap_second(): string {
  const out: string[] = [];
  let arg = "2016-12-31T23:59:60+00:00[UTC]";
  const result = Temporal.ZonedDateTime.from(arg);
  out.push(`${result.epochNanoseconds}`);
  arg = "2000-05-02T12:34:56+23:59[+23:59:60]";
  try { const got = Temporal.ZonedDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_negative_month_or_day(): string {
  const out: string[] = [];
  try { const got = Temporal.ZonedDateTime.from({ year: 2000, day: 1, timeZone: "UTC", month: -1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.ZonedDateTime.from({ year: 2000, month: 1, timeZone: "UTC", day: -1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_offset_does_not_match_iana_time_zone_3(): void {
  const got = Temporal.ZonedDateTime.from("2020-03-08T01:00-04:00[UTC]");
}

export function Temporal_ZonedDateTime_from_offset_does_not_match_iana_time_zone_4(): void {
  const got = Temporal.ZonedDateTime.from("2020-03-08T01:00-04:00[UTC]", { offset: "reject" });
}

export function Temporal_ZonedDateTime_from_offset_overrides_critical_flag(): string {
  const out: string[] = [];
  const useResult = Temporal.ZonedDateTime.from("2022-10-07T18:37-07:00[!UTC]", { offset: "use" });
  out.push(`${useResult.epochNanoseconds}`);
  const ignoreResult = Temporal.ZonedDateTime.from("2022-10-07T18:37-07:00[!UTC]", { offset: "ignore" });
  out.push(`${ignoreResult.epochNanoseconds}`);
  const preferResult = Temporal.ZonedDateTime.from("2022-10-07T18:37-07:00[!UTC]", { offset: "prefer" });
  out.push(`${useResult.epochNanoseconds}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_options_object_1() {
  return Temporal.ZonedDateTime.from({ year: 1976, month: 11, day: 18, timeZone: "UTC" }, {}).epochNanoseconds;
}

export function Temporal_ZonedDateTime_from_roundtrip_from_string(): string {
  const out: string[] = [];
  out.push(`${Temporal.ZonedDateTime.from("2000-01-01T12:34:56.987654321Z[UTC]").toPlainDateTime()}`);
  out.push(`${Temporal.ZonedDateTime.from("0001-01-01T12:34:56.987654321Z[UTC]").toPlainDateTime()}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_timezone_case_insensitive(): string {
  const out: string[] = [];
  const timeZone = 'uTc';
  const result = Temporal.ZonedDateTime.from({ year: 2000, month: 5, day: 2, timeZone });
  out.push(`${result.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-0000000-01-01T00:02Z[UTC]",
  "-0000000-01-01T00:02+00:00[UTC]",
  "-0000000-01-01T00:02:00.000000000+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.ZonedDateTime.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_zoneddatetime_string_multiple_offsets(): string {
  const out: string[] = [];
  let str = "1970-01-01T01:35:30+01:35:00.000000000[+01:35]";
  const result = Temporal.ZonedDateTime.from(str);
  out.push(`${result.timeZoneId}`);
  str = "1970-01-01T01:35:30+01:35:00.000000000[+01:35:00.000000000]";
  try { const got = Temporal.ZonedDateTime.from(str); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_ZonedDateTime_from_zoneddatetime_string(): string {
  const out: string[] = [];
  let str = "1970-01-01T00:00";
  try { const got = Temporal.ZonedDateTime.from(str); out.push("no"); } catch (e) { out.push("thrown"); }
  str = "1970-01-01T00:00Z";
  try { const got = Temporal.ZonedDateTime.from(str); out.push("no"); } catch (e) { out.push("thrown"); }
  str = "1970-01-01T00:00+01:00";
  try { const got = Temporal.ZonedDateTime.from(str); out.push("no"); } catch (e) { out.push("thrown"); }
  str = "1970-01-01T00:00[+01:00]";
  const result1 = Temporal.ZonedDateTime.from(str);
  out.push(`${result1.epochNanoseconds}`);
  out.push(`${result1.timeZoneId}`);
  str = "1970-01-01T00:00Z[+01:00]";
  const result2 = Temporal.ZonedDateTime.from(str);
  out.push(`${result2.epochNanoseconds}`);
  out.push(`${result2.timeZoneId}`);
  str = "1970-01-01T00:00+01:00[+01:00]";
  const result3 = Temporal.ZonedDateTime.from(str);
  out.push(`${result3.epochNanoseconds}`);
  out.push(`${result3.timeZoneId}`);
  str = "1970-01-01T00:00-04:15[+01:00]";
  try { const got = Temporal.ZonedDateTime.from(str); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.ZonedDateTime.from(str, { offset: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  const result4 = Temporal.ZonedDateTime.from(str, { offset: "ignore" });
  out.push(`${result4.epochNanoseconds}`);
  out.push(`${result4.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_add_overflow_adding_months_to_max_year_1(): void {
  const maxYear = new Temporal.PlainDate(275760, 1, 1).toZonedDateTime("UTC");
  const duration = new Temporal.Duration(0, 5432, 5432, 0, 0, 0, 0, 0, 0, 0);
  const got = maxYear.add(duration);
}

export function Temporal_ZonedDateTime_prototype_day_basic_2() {
  return Temporal.ZonedDateTime.from('2019-03-18T05:30:13+00:00[UTC]').day;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_2() {
  return (new Temporal.PlainDateTime(1997, 1, 23, 5, 30, 13)).toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_3() {
  return (new Temporal.PlainDateTime(1997, 2, 23, 5, 30, 13)).toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_4() {
  return (new Temporal.PlainDateTime(1996, 3, 23, 5, 30, 13)).toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_5() {
  return (new Temporal.PlainDateTime(1997, 3, 23, 5, 30, 13)).toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_6() {
  return (new Temporal.PlainDateTime(1997, 12, 31, 5, 30, 13)).toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_7() {
  return (new Temporal.PlainDateTime(1996, 12, 31, 5, 30, 13)).toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_8() {
  return Temporal.PlainDateTime.from("1997-01-23T05:30:13").toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_9() {
  return Temporal.PlainDateTime.from("1997-02-23T05:30:13").toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_10() {
  return Temporal.PlainDateTime.from("1996-03-23T05:30:13").toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_11() {
  return Temporal.PlainDateTime.from("1997-03-23T05:30:13").toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_12() {
  return Temporal.PlainDateTime.from("1997-12-31T05:30:13").toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_dayOfYear_basic_13() {
  return Temporal.PlainDateTime.from("1996-12-31T05:30:13").toZonedDateTime("UTC").dayOfYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_3() {
  return (new Temporal.PlainDateTime(1995, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_4() {
  return (new Temporal.PlainDateTime(1996, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_5() {
  return (new Temporal.PlainDateTime(1997, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_6() {
  return (new Temporal.PlainDateTime(1998, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_7() {
  return (new Temporal.PlainDateTime(1999, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_8() {
  return (new Temporal.PlainDateTime(2000, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_9() {
  return (new Temporal.PlainDateTime(2001, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_10() {
  return (new Temporal.PlainDateTime(2002, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_11() {
  return (new Temporal.PlainDateTime(2003, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_12() {
  return (new Temporal.PlainDateTime(2004, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_daysInYear_basic_13() {
  return (new Temporal.PlainDateTime(2005, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").daysInYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_3() {
  return (new Temporal.PlainDateTime(1995, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_4() {
  return (new Temporal.PlainDateTime(1996, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_5() {
  return (new Temporal.PlainDateTime(1997, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_6() {
  return (new Temporal.PlainDateTime(1998, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_7() {
  return (new Temporal.PlainDateTime(1999, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_8() {
  return (new Temporal.PlainDateTime(2000, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_9() {
  return (new Temporal.PlainDateTime(2001, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_10() {
  return (new Temporal.PlainDateTime(2002, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_11() {
  return (new Temporal.PlainDateTime(2003, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_12() {
  return (new Temporal.PlainDateTime(2004, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_inLeapYear_basic_13() {
  return (new Temporal.PlainDateTime(2005, 8, 23, 5, 30, 13)).toZonedDateTime("UTC").inLeapYear;
}

export function Temporal_ZonedDateTime_prototype_monthCode_no_leap_months(): string {
  const out: string[] = [];
  for (let year = 1970; year < 1975; year++) {
  for (let month = 1; month < 13; month++) {
    const date = Temporal.ZonedDateTime.from({
      year,
      month,
      day: 1, hour: 12, minute: 34, timeZone: "UTC"
    });
    out.push(`${date.monthCode.endsWith("L")}`);
  }
}
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_since_roundingmode_half_boundary_1() {
  const yearEarlier1 = Temporal.ZonedDateTime.from("2019-01-01T00:00+00:00[UTC]");
  const yearLater = Temporal.ZonedDateTime.from("2020-07-02T00:00+00:00[UTC]");
  return yearEarlier1.until(yearLater).total({ unit: "years", relativeTo: yearEarlier1 });
}

export function Temporal_ZonedDateTime_prototype_since_roundingmode_half_boundary_3() {
  const monthEarlier1 = Temporal.ZonedDateTime.from("2019-01-01T00:00+00:00[UTC]");
  const monthLater = Temporal.ZonedDateTime.from("2019-02-15T00:00+00:00[UTC]");
  return monthEarlier1.until(monthLater).total({ unit: "months", relativeTo: monthEarlier1 });
}

export function Temporal_ZonedDateTime_prototype_since_roundingmode_half_boundary_5() {
  const weekStart = Temporal.ZonedDateTime.from("2019-01-01T00:00+00:00[UTC]");
  const weekLater1 = Temporal.ZonedDateTime.from("2019-01-11T12:00+00:00[UTC]");
  return weekStart.until(weekLater1).total({ unit: "weeks", relativeTo: weekStart });
}

export function Temporal_ZonedDateTime_prototype_since_roundingmode_half_boundary_7() {
  const dayStart = Temporal.ZonedDateTime.from("2019-01-01T00:00+00:00[UTC]");
  const dayLater1 = Temporal.ZonedDateTime.from("2019-01-02T12:00+00:00[UTC]");
  return dayStart.until(dayLater1).total({ unit: "days", relativeTo: dayStart });
}

export function Temporal_ZonedDateTime_prototype_since_roundingmode_half_boundary_9() {
  const hourStart = Temporal.ZonedDateTime.from("2019-01-01T00:00+00:00[UTC]");
  const hourLater1 = Temporal.ZonedDateTime.from("2019-01-01T01:30+00:00[UTC]");
  return hourStart.until(hourLater1).total({ unit: "hours", relativeTo: hourStart });
}

export function Temporal_ZonedDateTime_prototype_since_roundingmode_half_boundary_11() {
  const minStart = Temporal.ZonedDateTime.from("2019-01-01T00:00+00:00[UTC]");
  const minLater1 = Temporal.ZonedDateTime.from("2019-01-01T00:01:30+00:00[UTC]");
  return minStart.until(minLater1).total({ unit: "minutes", relativeTo: minStart });
}

export function Temporal_ZonedDateTime_prototype_since_roundingmode_half_boundary_13() {
  const secStart = Temporal.ZonedDateTime.from("2019-01-01T00:00:00+00:00[UTC]");
  const secLater1 = Temporal.ZonedDateTime.from("2019-01-01T00:00:01.5+00:00[UTC]");
  return secStart.until(secLater1).total({ unit: "seconds", relativeTo: secStart });
}

export function Temporal_ZonedDateTime_prototype_since_roundingmode_half_boundary_15() {
  const msStart = Temporal.ZonedDateTime.from("2019-01-01T00:00:00+00:00[UTC]");
  const msLater1 = Temporal.ZonedDateTime.from("2019-01-01T00:00:00.0015+00:00[UTC]");
  return msStart.until(msLater1).total({ unit: "milliseconds", relativeTo: msStart });
}

export function Temporal_ZonedDateTime_prototype_since_roundingmode_half_boundary_17() {
  const usStart = Temporal.ZonedDateTime.from("2019-01-01T00:00:00+00:00[UTC]");
  const usLater1 = Temporal.ZonedDateTime.from("2019-01-01T00:00:00.0000015+00:00[UTC]");
  return usStart.until(usLater1).total({ unit: "microseconds", relativeTo: usStart });
}

export function Temporal_ZonedDateTime_prototype_subtract_casts_argument(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("1969-12-25T12:23:45.678901234+00:00[UTC]");
  out.push(`${zdt.subtract("PT240H0.000000800S")}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_subtract_constrain_when_ambiguous_result(): string {
  const out: string[] = [];
  const mar31 = Temporal.ZonedDateTime.from("2020-03-31T15:00+00:00[UTC]");
  const expected = Temporal.ZonedDateTime.from("2020-02-29T15:00:00+00:00[UTC]");
  out.push(`${mar31.subtract({ months: 1 })}`);
  out.push(`${mar31.subtract({ months: 1 }, { overflow: "constrain" })}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_subtract_overflow_subtracting_months_from_min_year_2(): void {
  const duration = new Temporal.Duration(0, 5432, 5432, 0, 0, 0, 0, 0, 0, 0);
  const maxYear = new Temporal.PlainDateTime(275760, 1, 1).toZonedDateTime("UTC");
  const got = maxYear.subtract(duration.negated());
}

export function Temporal_ZonedDateTime_prototype_subtract_subtract_duration_object(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("1969-12-25T12:23:45.678901234+00:00[UTC]");
  const d = new Temporal.Duration(0, 0, 0, 0, 240, 0, 0, 0, 0, 800);
  const earlier = zdt.subtract(d);
  out.push(`${earlier}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_subtract_symmetrical_wrt_negative_durations(): string {
  const out: string[] = [];
  const mar31 = Temporal.ZonedDateTime.from("2020-03-31T15:00+00:00[UTC]");
  out.push(`${mar31.subtract({ minutes: -30 })}`);
  out.push(`${mar31.subtract({ seconds: -30 })}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_subtract_throw_when_ambiguous_result_with_reject(): string {
  const out: string[] = [];
  const mar31 = Temporal.ZonedDateTime.from("2020-03-31T15:00+00:00[UTC]");
  try { const got = mar31.subtract({ months: 1 }, { overflow: "reject" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_toInstant_recent_date(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("2019-10-29T10:46:38.271986102+01:00[+01:00]");
  out.push(`${zdt.toInstant()}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_toInstant_year_less_than_1(): string {
  const out: string[] = [];
  let zdt = Temporal.ZonedDateTime.from("0000-10-29T10:46:38.271986102+00:00[UTC]");
  out.push(`${zdt.toInstant()}`);
  zdt = Temporal.ZonedDateTime.from("+000000-10-29T10:46:38.271986102+00:00[UTC]");
  out.push(`${zdt.toInstant()}`);
  zdt = Temporal.ZonedDateTime.from("-001000-10-29T10:46:38.271986102+00:00[UTC]");
  out.push(`${zdt.toInstant()}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_toInstant_year_less_than_99(): string {
  const out: string[] = [];
  let zdt = Temporal.ZonedDateTime.from("0098-10-29T10:46:38.271986102+00:00[UTC]");
  out.push(`${zdt.toInstant()}`);
  zdt = Temporal.ZonedDateTime.from("+000098-10-29T10:46:38.271986102+00:00[UTC]");
  out.push(`${zdt.toInstant()}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_toInstant_year_zero_leap_day(): string {
  const out: string[] = [];
  let zdt = Temporal.ZonedDateTime.from("0000-02-29T00:00-00:01[-00:01]");
  out.push(`${zdt.toInstant()}`);
  zdt = Temporal.ZonedDateTime.from("+000000-02-29T00:00-00:01[-00:01]");
  out.push(`${zdt.toInstant()}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_toPlainDate_basic(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("2019-10-29T09:46:38.271986102[-07:00]");
  out.push(`${zdt.toPlainDate()}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_toPlainDateTime_basic_2(): string {
  const zdtPostEpoch = Temporal.ZonedDateTime.from("2014-11-21T14:32:27.234567891[+01:00]");
  return `${zdtPostEpoch.toPlainDateTime()}`;
}

export function Temporal_ZonedDateTime_prototype_toPlainDateTime_basic_3(): string {
  const zdtPreEpoch = Temporal.ZonedDateTime.from("1969-07-16T13:32:01.234567891Z[-04:00]");
  return `${zdtPreEpoch.toPlainDateTime()}`;
}

export function Temporal_ZonedDateTime_prototype_toPlainTime_basic(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("2019-10-29T09:46:38.271986102Z[-07:00]");
  out.push(`${zdt.toPlainTime()}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_toString_offset_auto(): string {
  const out: string[] = [];
  const zdt1 = Temporal.ZonedDateTime.from("1976-11-18T15:23+00:00[UTC]");
  out.push(`${zdt1.toString({ offset: "auto" })}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_toString_offset_never(): string {
  const out: string[] = [];
  const zdt1 = Temporal.ZonedDateTime.from("1976-11-18T15:23+00:00[UTC]");
  out.push(`${zdt1.toString({ offset: "never" })}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_can_return_lower_or_higher_units(): string {
  const out: string[] = [];
  const feb20 = Temporal.ZonedDateTime.from("2020-02-01T00:00+01:00[+01:00]");
  const feb21 = Temporal.ZonedDateTime.from("2021-02-01T00:00+01:00[+01:00]");
  out.push(`${feb20.until(feb21, { largestUnit: "years" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "months" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "weeks" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "days" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "minutes" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "seconds" })}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_casts_argument(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("1976-11-18T15:23:30.123456789+01:00[+01:00]");
  out.push(`${zdt.until({
        year: 2019,
        month: 10,
        day: 29,
        hour: 10,
        timeZone: "+01:00"
    })}`);
  out.push(`${zdt.until("2019-10-29T10:46:38.271986102+01:00[+01:00]")}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_defaults_to_returning_hours(): string {
  const out: string[] = [];
  const feb20 = Temporal.ZonedDateTime.from("2020-02-01T00:00+01:00[+01:00]");
  const feb21 = Temporal.ZonedDateTime.from("2021-02-01T00:00+01:00[+01:00]");
  out.push(`${feb20.until(feb21)}`);
  out.push(`${feb20.until(feb21, { largestUnit: "auto" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "hours" })}`);
  out.push(`${feb20.until(Temporal.ZonedDateTime.from("2021-02-01T00:00:00.000000001+01:00[+01:00]"))}`);
  out.push(`${Temporal.ZonedDateTime.from("2020-02-01T00:00:00.000000001+01:00[+01:00]").until(feb21)}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_does_not_include_higher_units_than_necessary(): string {
  const out: string[] = [];
  const lastFeb20 = Temporal.ZonedDateTime.from("2020-02-29T00:00+01:00[+01:00]");
  const lastJan21 = Temporal.ZonedDateTime.from("2021-01-31T00:00+01:00[+01:00]");
  out.push(`${lastFeb20.until(lastJan21)}`);
  out.push(`${lastFeb20.until(lastJan21, { largestUnit: "months" })}`);
  out.push(`${lastFeb20.until(lastJan21, { largestUnit: "years" })}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_largestunit_default(): string {
  const out: string[] = [];
  const earlier = Temporal.ZonedDateTime.from('2019-01-08T09:22:36.123456789+01:00[+01:00]');
  const later = Temporal.ZonedDateTime.from('2021-09-07T13:39:40.987654321+01:00[+01:00]');
  out.push(`${earlier.until(later, {
  smallestUnit: "years",
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  smallestUnit: "months",
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  smallestUnit: "weeks",
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  smallestUnit: "days",
  roundingMode: "halfExpand"
})}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_rounding_increments(): string {
  const out: string[] = [];
  const earlier = Temporal.ZonedDateTime.from('2019-01-08T09:22:36.123456789+01:00[+01:00]');
  const later = Temporal.ZonedDateTime.from('2021-09-07T13:39:40.987654321+01:00[+01:00]');
  out.push(`${earlier.until(later, {
  smallestUnit: "hours",
  roundingIncrement: 3,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  smallestUnit: "minutes",
  roundingIncrement: 30,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  smallestUnit: "seconds",
  roundingIncrement: 15,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  smallestUnit: "milliseconds",
  roundingIncrement: 10,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  smallestUnit: "microseconds",
  roundingIncrement: 10,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  smallestUnit: "nanoseconds",
  roundingIncrement: 10,
  roundingMode: "halfExpand"
})}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_rounds_relative_to_receiver(): string {
  const out: string[] = [];
  const dt1 = Temporal.ZonedDateTime.from("2019-01-01T00:00+00:00[UTC]");
  const dt2 = Temporal.ZonedDateTime.from("2020-07-02T00:00+00:00[UTC]");
  out.push(`${dt1.until(dt2, {
  smallestUnit: "years",
  roundingMode: "halfExpand"
})}`);
  out.push(`${dt2.until(dt1, {
  smallestUnit: "years",
  roundingMode: "halfExpand"
})}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_subseconds(): string {
  const out: string[] = [];
  const feb20 = Temporal.ZonedDateTime.from("2020-02-01T00:00+01:00[+01:00]");
  const feb21 = Temporal.ZonedDateTime.from("2021-02-01T00:00+01:00[+01:00]");
  const later = feb20.add({
  days: 1,
  milliseconds: 250,
  microseconds: 250,
  nanoseconds: 250
});
  const msDiff = feb20.until(later, { largestUnit: "milliseconds" });
  out.push(`${msDiff}`);
  const µsDiff = feb20.until(later, { largestUnit: "microseconds" });
  out.push(`${µsDiff}`);
  const nsDiff = feb20.until(later, { largestUnit: "nanoseconds" });
  out.push(`${nsDiff}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_until_since(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("1976-11-18T15:23:30.123456789+01:00[+01:00]");
  const later = Temporal.ZonedDateTime.from({
  year: 2016,
  month: 3,
  day: 3,
  hour: 18,
  timeZone: "+01:00"
});
  out.push(`${zdt.until(later)}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_until_weeks_and_months_are_mutually_exclusive(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("1976-11-18T15:23:30.123456789+01:00[+01:00]");
  const laterDateTime = zdt.add({
  days: 42,
  hours: 3
});
  const weeksDifference = zdt.until(laterDateTime, { largestUnit: "weeks" });
  out.push(`${weeksDifference.weeks}`);
  out.push(`${weeksDifference.months}`);
  const monthsDifference = zdt.until(laterDateTime, { largestUnit: "months" });
  out.push(`${monthsDifference.weeks}`);
  out.push(`${monthsDifference.months}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_weekOfYear_basic(): string {
  const out: string[] = [];
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  out.push(`${zdt.weekOfYear}`);
  for (let i = 29; i <= 31; ++i) {
  const zdt = new Temporal.PlainDateTime(1975, 12, i, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  out.push(`${zdt.weekOfYear}`);
}
  for (let i = 1; i <= 4; ++i) {
  const zdt = new Temporal.PlainDateTime(1976, 1, i, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  out.push(`${zdt.weekOfYear}`);
}
  for (let i = 5; i <= 11; ++i) {
  const zdt = new Temporal.PlainDateTime(1976, 1, i, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  out.push(`${zdt.weekOfYear}`);
}
  for (let i = 20; i <= 26; ++i) {
  const zdt = new Temporal.PlainDateTime(1976, 12, i, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  out.push(`${zdt.weekOfYear}`);
}
  for (let i = 27; i <= 31; ++i) {
  const zdt = new Temporal.PlainDateTime(1976, 12, i, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  out.push(`${zdt.weekOfYear}`);
}
  for (let i = 1; i <= 2; ++i) {
  const zdt = new Temporal.PlainDateTime(1977, 1, i, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  out.push(`${zdt.weekOfYear}`);
}
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_with_basic_1(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({ year: 2019 })}`;
}

export function Temporal_ZonedDateTime_prototype_with_basic_2(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({ month: 5 })}`;
}

export function Temporal_ZonedDateTime_prototype_with_basic_4(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({ day: 5 })}`;
}

export function Temporal_ZonedDateTime_prototype_with_basic_5(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({ hour: 5 })}`;
}

export function Temporal_ZonedDateTime_prototype_with_basic_6(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({ minute: 5 })}`;
}

export function Temporal_ZonedDateTime_prototype_with_basic_7(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({ second: 5 })}`;
}

export function Temporal_ZonedDateTime_prototype_with_basic_8(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({ millisecond: 5 })}`;
}

export function Temporal_ZonedDateTime_prototype_with_basic_9(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({ microsecond: 5 })}`;
}

export function Temporal_ZonedDateTime_prototype_with_basic_10(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({ nanosecond: 5 })}`;
}

export function Temporal_ZonedDateTime_prototype_with_basic_11(): string {
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  return `${zdt.with({
        month: 5,
        second: 15
    })}`;
}

export function Temporal_ZonedDateTime_prototype_with_overflow_options(): string {
  const out: string[] = [];
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  const overflow = "constrain";
  out.push(`${zdt.with({ month: 29 }, { overflow })}`);
  out.push(`${zdt.with({ day: 31 }, { overflow })}`);
  out.push(`${zdt.with({ hour: 29 }, { overflow })}`);
  out.push(`${zdt.with({ nanosecond: 9000 }, { overflow })}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_with_overflow_reject_throws(): string {
  const out: string[] = [];
  const zdt = new Temporal.PlainDateTime(1976, 11, 18, 15, 23, 30, 123, 456, 789).toZonedDateTime("UTC");
  const overflow = "reject";
  try { const got = zdt.with({ month: 29 }, { overflow }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = zdt.with({ day: 31 }, { overflow }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = zdt.with({ hour: 29 }, { overflow }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = zdt.with({ nanosecond: 9000 }, { overflow }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_withPlainTime_basic(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("2015-12-07T03:24:30.000003500[-08:00]");
  out.push(`${zdt.withPlainTime({ hour: 10 })}`);
  const time = new Temporal.PlainTime(11, 22);
  out.push(`${zdt.withPlainTime(time)}`);
  out.push(`${zdt.withPlainTime("12:34")}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_withTimeZone_preserves_instant(): string {
  const out: string[] = [];
  const zdt = Temporal.ZonedDateTime.from("2019-11-18T15:23:30.123456789+01:00[+01:00]");
  const zdt2 = zdt.withTimeZone("-08:00");
  out.push(`${zdt.epochNanoseconds}`);
  out.push(`${zdt2.timeZoneId}`);
  out.push(`${zdt.toPlainDateTime()}`);
  out.push(`${zdt2.toPlainDateTime()}`);
  return out.join("\n");
}

export function Temporal_ZonedDateTime_prototype_year_basic_2() {
  return Temporal.ZonedDateTime.from('2019-03-15T15:30:26+00:00[UTC]').year;
}
