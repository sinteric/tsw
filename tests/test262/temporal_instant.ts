export function Temporal_Instant_argument_4(): void {
  const got = new Temporal.Instant(42);
}

export function Temporal_Instant_compare_cross_epoch(): string {
  const out: string[] = [];
  const i1 = Temporal.Instant.from("1963-02-13T09:36:29.123456789Z");
  const i2 = Temporal.Instant.from("1976-11-18T15:23:30.123456789Z");
  const i3 = Temporal.Instant.from("1981-12-15T14:34:31.987654321Z");
  out.push(`${Temporal.Instant.compare(i1, i1)}`);
  out.push(`${Temporal.Instant.compare(i2, i2)}`);
  out.push(`${Temporal.Instant.compare(i1, i2)}`);
  out.push(`${Temporal.Instant.compare(i2, i1)}`);
  out.push(`${Temporal.Instant.compare(i2, i3)}`);
  out.push(`${Temporal.Instant.compare(i3, i2)}`);
  return out.join("\n");
}

export function Temporal_Instant_from_argument_string_critical_unknown_annotation(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00Z[!foo=bar]",
  "1970-01-01T00:00Z[UTC][!foo=bar]",
  "1970-01-01T00:00Z[u-ca=iso8601][!foo=bar]",
  "1970-01-01T00:00Z[UTC][!foo=bar][u-ca=iso8601]",
  "1970-01-01T00:00Z[foo=bar][!_foo-bar0=Dont-Ignore-This-99999999999]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.Instant.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Instant_from_argument_string_date_with_utc_offset(): string {
  const out: string[] = [];
  const validStrings = [
  "1970-01-01T00Z",
  "1970-01-01T00Z[UTC]",
  "1970-01-01T00Z[!UTC]",
  "1970-01-01T00Z[Europe/Vienna]",
  "1970-01-01T00+00",
  "1970-01-01T00+00:00",
  "1970-01-01T00+00:00:00,0",
  "1970-01-01T00+00:00:00.000000000",
  "1970-01-01T00+0000",
  "1970-01-01T00+000000,0",
  "1970-01-01T00+000000.000000000",
  "1970-01-01T00+00:00[UTC]",
  "1970-01-01T00+00:00[!UTC]",
  "1969-12-31T16-08[America/Vancouver]",
  "1969-12-31T16-08:00[America/Vancouver]",
  "1969-12-31T16-08:00:00,0[America/Vancouver]",
  "1969-12-31T16-08:00:00.000000000[America/Vancouver]",
  "1969-12-31T16-0800[America/Vancouver]",
  "1969-12-31T16-080000,0[America/Vancouver]",
  "1969-12-31T16-080000.000000000[America/Vancouver]",
];
  for (const arg of validStrings) {
  const result = Temporal.Instant.from(arg);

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
  try { const got = Temporal.Instant.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Instant_from_argument_string_invalid(): string {
  const out: string[] = [];
  const invalidStrings = [
  "",
  "invalid iso8601",
  "2020-01-00T00:00Z",
  "2020-01-32T00:00Z",
  "2020-02-30T00:00Z",
  "2021-02-29T00:00Z",
  "2020-00-01T00:00Z",
  "2020-13-01T00:00Z",
  "2020-01-01TZ",
  "2020-01-01T25:00:00Z",
  "2020-01-01T01:60:00Z",
  "2020-01-01T01:60:61Z",
  "2020-01-01T00:00Zjunk",
  "2020-01-01T00:00:00Zjunk",
  "2020-01-01T00:00:00.000000000Zjunk",
  "2020-01-01T00:00:00+00:00junk",
  "2020-01-01T00:00:00+00:00[UTC]junk",
  "2020-01-01T00:00:00+00:00[UTC][u-ca=iso8601]junk",
  "02020-01-01T00:00Z",
  "2020-001-01T00:00Z",
  "2020-01-001T00:00Z",
  "2020-01-01T001Z",
  "2020-01-01T01:001Z",
  "2020-01-01T01:01:001Z",
  "2020-01-01T00:00-24:00",
  "2020-01-01T00:00+24:00",
  "2020-W01-1T00:00Z",
  "2020-001T00:00Z",
  "+0002020-01-01T00:00Z",
  "2020-01",
  "+002020-01",
  "01-01",
  "2020-W01",
  "P1Y",
  "-P12Y",
  "2020-01-01",
  "2020-01-01T00",
  "2020-01-01T00:00",
  "2020-01-01T00:00:00",
  "2020-01-01T00:00:00.000000000",
  "-999999-01-01T00:00Z",
  "+999999-01-01T00:00Z",
  "2025-01-01T00:00:00+00:0000",
  "2025-01-01T00:00:00Z[?]",
  "2025-01-01T00:00:00Z[Bad/IANA/00]",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.Instant.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Instant_from_argument_string_limits(): string {
  const out: string[] = [];
  const validStrings = [
  "-271821-04-20T00:00Z",
  "-271821-04-19T23:00-01:00",
  "-271821-04-19T00:00:00.000000001-23:59:59.999999999",
  "+275760-09-13T00:00Z",
  "+275760-09-13T01:00+01:00",
  "+275760-09-13T23:59:59.999999999+23:59:59.999999999",
];
  for (const arg of validStrings) {
  Temporal.Instant.from(arg);
}
  const invalidStrings = [
  "-271821-04-19T23:59:59.999999999Z",
  "-271821-04-19T23:00-00:59:59.999999999",
  "-271821-04-19T00:00:00-23:59:59.999999999",
  "+275760-09-13T00:00:00.000000001Z",
  "+275760-09-13T01:00+00:59:59.999999999",
  "+275760-09-14T00:00+23:59:59.999999999",
];
  for (const arg of invalidStrings) {
  try { const got = Temporal.Instant.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Instant_from_argument_string_minus_sign(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1976-11-18T15:23:30.12\u221202:00",
  "\u2212009999-11-18T15:23:30.12",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.Instant.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Instant_from_argument_string_multiple_calendar(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00Z[u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00Z[!u-ca=iso8601][u-ca=iso8601]",
  "1970-01-01T00:00Z[UTC][u-ca=iso8601][!u-ca=iso8601]",
  "1970-01-01T00:00Z[u-ca=iso8601][foo=bar][!u-ca=iso8601]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.Instant.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Instant_from_argument_string_multiple_time_zone(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00Z[UTC][UTC]",
  "1970-01-01T00:00Z[!UTC][UTC]",
  "1970-01-01T00:00Z[UTC][!UTC]",
  "1970-01-01T00:00Z[UTC][u-ca=iso8601][UTC]",
  "1970-01-01T00:00Z[UTC][foo=bar][UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.Instant.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Instant_from_argument_string_too_many_decimals(): string {
  const out: string[] = [];
  const invalidStrings = [
  "1970-01-01T00:00:00.1234567891Z",
  "1970-01-01T00:00:00.1234567890Z",
  "1970-01-01T00+00:00:00.1234567891",
  "1970-01-01T00+00:00:00.1234567890",
];
  invalidStrings.forEach((arg) => {
  try { Temporal.Instant.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Instant_from_instant_string_multiple_offsets(): string {
  const out: string[] = [];
  const str = "1970-01-01T00:02:00.000000000+00:02[+01:30]";
  const result = Temporal.Instant.from(str);
  out.push(`${result.epochNanoseconds}`);
  return out.join("\n");
}

export function Temporal_Instant_from_instant_string_sub_minute_offset(): string {
  const out: string[] = [];
  const str = "1970-01-01T00:19:32.37+00:19:32.37";
  const result = Temporal.Instant.from(str);
  out.push(`${result.epochNanoseconds}`);
  [
  "2021-08-19T17:30-07:00:01[-07:00:01]",
  "2021-08-19T17:30-07:00:00[-07:00:00]",
  "2021-08-19T17:30-07:00:00.1[-07:00:00.1]",
  "2021-08-19T17:30-07:00:00.0[-07:00:00.0]",
  "2021-08-19T17:30-07:00:00.01[-07:00:00.01]",
  "2021-08-19T17:30-07:00:00.00[-07:00:00.00]",
  "2021-08-19T17:30-07:00:00.001[-07:00:00.001]",
  "2021-08-19T17:30-07:00:00.000[-07:00:00.000]",
  "2021-08-19T17:30-07:00:00.0001[-07:00:00.0001]",
  "2021-08-19T17:30-07:00:00.0000[-07:00:00.0000]",
  "2021-08-19T17:30-07:00:00.00001[-07:00:00.00001]",
  "2021-08-19T17:30-07:00:00.00000[-07:00:00.00000]",
  "2021-08-19T17:30-07:00:00.000001[-07:00:00.000001]",
  "2021-08-19T17:30-07:00:00.000000[-07:00:00.000000]",
  "2021-08-19T17:30-07:00:00.0000001[-07:00:00.0000001]",
  "2021-08-19T17:30-07:00:00.0000000[-07:00:00.0000000]",
  "2021-08-19T17:30-07:00:00.00000001[-07:00:00.00000001]",
  "2021-08-19T17:30-07:00:00.00000000[-07:00:00.00000000]",
  "2021-08-19T17:30-07:00:00.000000001[-07:00:00.000000001]",
  "2021-08-19T17:30-07:00:00.000000000[-07:00:00.000000000]",

  "2021-08-19T17:30-07:00:01[-070001]",
  "2021-08-19T17:30-07:00:00[-070000]",
  "2021-08-19T17:30-07:00:00.1[-070000.1]",
  "2021-08-19T17:30-07:00:00.0[-070000.0]",
  "2021-08-19T17:30-07:00:00.01[-070000.01]",
  "2021-08-19T17:30-07:00:00.00[-070000.00]",
  "2021-08-19T17:30-07:00:00.001[-070000.001]",
  "2021-08-19T17:30-07:00:00.000[-070000.000]",
  "2021-08-19T17:30-07:00:00.0001[-070000.0001]",
  "2021-08-19T17:30-07:00:00.0000[-070000.0000]",
  "2021-08-19T17:30-07:00:00.00001[-070000.00001]",
  "2021-08-19T17:30-07:00:00.00000[-070000.00000]",
  "2021-08-19T17:30-07:00:00.000001[-070000.000001]",
  "2021-08-19T17:30-07:00:00.000000[-070000.000000]",
  "2021-08-19T17:30-07:00:00.0000001[-070000.0000001]",
  "2021-08-19T17:30-07:00:00.0000000[-070000.0000000]",
  "2021-08-19T17:30-07:00:00.00000001[-070000.00000001]",
  "2021-08-19T17:30-07:00:00.00000000[-070000.00000000]",
  "2021-08-19T17:30-07:00:00.000000001[-070000.000000001]",
  "2021-08-19T17:30-07:00:00.000000000[-070000.000000000]"
].forEach((str) => {
  try { const got = Temporal.Instant.from(str); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Instant_from_instant_string(): string {
  const out: string[] = [];
  let str = "1970-01-01T00:00";
  try { const got = Temporal.Instant.from(str); out.push("no"); } catch (e) { out.push("thrown"); }
  str = "1970-01-01T00:00[UTC]";
  try { const got = Temporal.Instant.from(str); out.push("no"); } catch (e) { out.push("thrown"); }
  str = "1970-01-01T00:00Z";
  const result1 = Temporal.Instant.from(str);
  out.push(`${result1.epochNanoseconds}`);
  str = "1970-01-01T00:00+01:00";
  const result2 = Temporal.Instant.from(str);
  out.push(`${result2.epochNanoseconds}`);
  str = "1970-01-01T00:00Z[Etc/Ignored]";
  const result3 = Temporal.Instant.from(str);
  out.push(`${result3.epochNanoseconds}`);
  str = "1970-01-01T00:00+01:00[Etc/Ignored]";
  const result4 = Temporal.Instant.from(str);
  out.push(`${result4.epochNanoseconds}`);
  str = "1970-01-01T00:00Z[u-ca=hebrew]";
  const result6 = Temporal.Instant.from(str);
  out.push(`${result6.epochNanoseconds}`);
  str = "1970-01-01T00:00+01:00[u-ca=hebrew]";
  const result7 = Temporal.Instant.from(str);
  out.push(`${result7.epochNanoseconds}`);
  str = "1970-01-01T00:00+01:00[Etc/Ignored][u-ca=hebrew]";
  const result8 = Temporal.Instant.from(str);
  out.push(`${result8.epochNanoseconds}`);
  return out.join("\n");
}

export function Temporal_Instant_from_leap_second(): string {
  const out: string[] = [];
  const arg = "2016-12-31T23:59:60Z";
  const result = Temporal.Instant.from(arg);
  out.push(`${result.epochNanoseconds}`);
  return out.join("\n");
}

export function Temporal_Instant_from_timezone_custom(): string {
  const out: string[] = [];
  const instant = Temporal.Instant.from("1975-02-02T14:25:36.123456789+01:00[Invalid/TimeZone]");
  out.push(`${instant.epochMilliseconds}`);
  return out.join("\n");
}

export function Temporal_Instant_from_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-03-30T00:45Z",
  "-000000-03-30T01:45+01:00",
  "-000000-03-30T01:45:00+00:00[UTC]",
];
  invalidStrings.forEach((arg) => {
  try { const got = Temporal.Instant.from(arg); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Instant_fromEpochMilliseconds_basic(): string {
  const out: string[] = [];
  const afterEpoch = Temporal.Instant.fromEpochMilliseconds(217175010_123);
  out.push(`${afterEpoch.epochNanoseconds}`);
  const beforeEpoch = Temporal.Instant.fromEpochMilliseconds(-217175010_876);
  out.push(`${beforeEpoch.epochNanoseconds}`);
  return out.join("\n");
}

export function Temporal_Instant_fromEpochMilliseconds_limits(): string {
  const out: string[] = [];
  const limit = 8640000000000000;
  try { const got = Temporal.Instant.fromEpochMilliseconds(-limit - 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Instant.fromEpochMilliseconds(limit + 1); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${Temporal.Instant.fromEpochMilliseconds(-limit)}`);
  out.push(`${Temporal.Instant.fromEpochMilliseconds(limit)}`);
  return out.join("\n");
}

export function Temporal_Instant_fromEpochMilliseconds_non_integer_3(): void {
  const got = Temporal.Instant.fromEpochMilliseconds(toI64(Infinity));
}

export function Temporal_Instant_fromEpochMilliseconds_non_integer_4(): void {
  const got = Temporal.Instant.fromEpochMilliseconds(toI64(-Infinity));
}

export function Temporal_Instant_fromEpochMilliseconds_non_integer_5(): void {
  const got = Temporal.Instant.fromEpochMilliseconds(toI64(NaN));
}

export function Temporal_Instant_fromEpochNanoseconds_argument_4(): void {
  const got = Temporal.Instant.fromEpochNanoseconds(42);
}

export function Temporal_Instant_prototype_add_argument_string(): string {
  const out: string[] = [];
  const instance = Temporal.Instant.fromEpochMilliseconds(10_000);
  const result = instance.add("PT3H");
  out.push(`${result.epochNanoseconds}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_add_cross_epoch(): string {
  const out: string[] = [];
  const inst = Temporal.Instant.from("1969-12-25T12:23:45.678901234Z");
  const one = inst.subtract({
  hours: 240,
  nanoseconds: 800
});
  const two = inst.add({
  hours: 240,
  nanoseconds: 800
});
  const three = two.subtract({
  hours: 480,
  nanoseconds: 1600
});
  const four = one.add({
  hours: 480,
  nanoseconds: 1600
});
  out.push(`${one}`);
  out.push(`${two}`);
  out.push(`${three}`);
  out.push(`${four}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_equals_cross_epoch(): string {
  const out: string[] = [];
  const i1 = Temporal.Instant.from("1963-02-13T09:36:29.123456789Z");
  const i2 = Temporal.Instant.from("1976-11-18T15:23:30.123456789Z");
  const i3 = Temporal.Instant.from("1981-12-15T14:34:31.987654321Z");
  out.push(`${i1.equals(i1)}`);
  out.push(`${i2.equals(i2)}`);
  out.push(`${!i1.equals(i2)}`);
  out.push(`${!i2.equals(i3)}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_round_round_to_days(): string {
  const out: string[] = [];
  const inst = Temporal.Instant.from("1976-11-18T14:23:30.123456789Z");
  const expected = Temporal.Instant.from("1976-11-19T00:00:00Z");
  out.push(`${inst.round({
  smallestUnit: "hour",
  roundingIncrement: 24
})}`);
  out.push(`${inst.round({
  smallestUnit: "minute",
  roundingIncrement: 1440
})}`);
  out.push(`${inst.round({
  smallestUnit: "second",
  roundingIncrement: 86400
})}`);
  out.push(`${inst.round({
  smallestUnit: "millisecond",
  roundingIncrement: 86400000
})}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_round_rounding_increments_1(): string {
  const inst = Temporal.Instant.from("1976-11-18T14:23:30.123456789Z");
  return `${inst.round({
  smallestUnit: "hour",
  roundingIncrement: 4
})}`;
}

export function Temporal_Instant_prototype_round_rounding_increments_2(): string {
  const inst = Temporal.Instant.from("1976-11-18T14:23:30.123456789Z");
  return `${inst.round({
  smallestUnit: "minute",
  roundingIncrement: 15
})}`;
}

export function Temporal_Instant_prototype_round_rounding_increments_3(): string {
  const inst = Temporal.Instant.from("1976-11-18T14:23:30.123456789Z");
  return `${inst.round({
  smallestUnit: "second",
  roundingIncrement: 30
})}`;
}

export function Temporal_Instant_prototype_round_rounding_increments_4(): string {
  const inst = Temporal.Instant.from("1976-11-18T14:23:30.123456789Z");
  return `${inst.round({
  smallestUnit: "millisecond",
  roundingIncrement: 10
})}`;
}

export function Temporal_Instant_prototype_round_rounding_increments_5(): string {
  const inst = Temporal.Instant.from("1976-11-18T14:23:30.123456789Z");
  return `${inst.round({
  smallestUnit: "microsecond",
  roundingIncrement: 10
})}`;
}

export function Temporal_Instant_prototype_round_rounding_increments_6(): string {
  const inst = Temporal.Instant.from("1976-11-18T14:23:30.123456789Z");
  return `${inst.round({
  smallestUnit: "nanosecond",
  roundingIncrement: 10
})}`;
}

export function Temporal_Instant_prototype_since_add_subtract(): string {
  const out: string[] = [];
  const earlier = Temporal.Instant.from("1976-11-18T15:23:30.123456789Z");
  const later = Temporal.Instant.from("2019-10-29T10:46:38.271986102Z");
  const diff = later.since(earlier);
  out.push(`${earlier.since(later)}`);
  out.push(`${earlier.until(later)}`);
  out.push(`${earlier.add(diff)}`);
  out.push(`${later.subtract(diff)}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_since_largest_unit_default(): string {
  const out: string[] = [];
  const earlier = Temporal.Instant.from("1976-11-18T15:23:30.123456789Z");
  const later = Temporal.Instant.from("2019-10-29T10:46:38.271986102Z");
  out.push(`${later.since(earlier, {
  smallestUnit: "hours",
  roundingMode: "halfExpand"
})}`);
  out.push(`${later.since(earlier, {
  smallestUnit: "minutes",
  roundingMode: "halfExpand"
})}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_since_minutes_and_hours(): string {
  const out: string[] = [];
  const feb20 = Temporal.Instant.from("2020-02-01T00:00Z");
  const feb21 = Temporal.Instant.from("2021-02-01T00:00Z");
  out.push(`${feb21.since(feb20, { largestUnit: "hours" })}`);
  out.push(`${feb21.since(feb20, { largestUnit: "minutes" })}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_since_rounding_increments(): string {
  const out: string[] = [];
  const earlier = Temporal.Instant.from("1976-11-18T15:23:30.123456789Z");
  const later = Temporal.Instant.from("2019-10-29T10:46:38.271986102Z");
  const largestUnit = "hours";
  out.push(`${later.since(earlier, {
  largestUnit,
  smallestUnit: "hours",
  roundingIncrement: 3,
  roundingMode: "halfExpand"
})}`);
  out.push(`${later.since(earlier, {
  largestUnit,
  smallestUnit: "minutes",
  roundingIncrement: 30,
  roundingMode: "halfExpand"
})}`);
  out.push(`${later.since(earlier, {
  largestUnit,
  smallestUnit: "seconds",
  roundingIncrement: 15,
  roundingMode: "halfExpand"
})}`);
  out.push(`${later.since(earlier, {
  largestUnit,
  smallestUnit: "milliseconds",
  roundingIncrement: 10,
  roundingMode: "halfExpand"
})}`);
  out.push(`${later.since(earlier, {
  largestUnit,
  smallestUnit: "microseconds",
  roundingIncrement: 10,
  roundingMode: "halfExpand"
})}`);
  out.push(`${later.since(earlier, {
  largestUnit,
  smallestUnit: "nanoseconds",
  roundingIncrement: 10,
  roundingMode: "halfExpand"
})}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_since_subseconds(): string {
  const out: string[] = [];
  const feb20 = Temporal.Instant.from("2020-02-01T00:00Z");
  const latersub = feb20.add({
  hours: 24,
  milliseconds: 250,
  microseconds: 250,
  nanoseconds: 250
});
  const msDiff = latersub.since(feb20, { largestUnit: "milliseconds" });
  out.push(`${msDiff}`);
  const µsDiff = latersub.since(feb20, { largestUnit: "microseconds" });
  out.push(`${µsDiff}`);
  const nsDiff = latersub.since(feb20, { largestUnit: "nanoseconds" });
  out.push(`${nsDiff}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_subtract_argument_string(): string {
  const out: string[] = [];
  const instance = Temporal.Instant.fromEpochMilliseconds(10_000);
  const result = instance.subtract("PT3H");
  out.push(`${result.epochNanoseconds}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_toJSON_fromEpochMilliseconds(): string {
  const out: string[] = [];
  out.push(`${Temporal.Instant.fromEpochMilliseconds(0).toJSON()}`);
  let days_in_ms = 24 * 60 * 60 * 1000;
  out.push(`${Temporal.Instant.fromEpochMilliseconds(365 * days_in_ms - 1).toJSON()}`);
  out.push(`${Temporal.Instant.fromEpochMilliseconds(365 * days_in_ms).toJSON()}`);
  out.push(`${Temporal.Instant.fromEpochMilliseconds(2 * 365 * days_in_ms - 1).toJSON()}`);
  out.push(`${Temporal.Instant.fromEpochMilliseconds(2 * 365 * days_in_ms).toJSON()}`);
  out.push(`${Temporal.Instant.fromEpochMilliseconds((2 * 365 + 58) * days_in_ms).toJSON()}`);
  out.push(`${Temporal.Instant.fromEpochMilliseconds((2 * 365 + 59) * days_in_ms).toJSON()}`);
  out.push(`${Temporal.Instant.fromEpochMilliseconds((15 * 365 + 4) * days_in_ms).toJSON()}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_toString_options_undefined_1() {
  const instant = Temporal.Instant.from("1975-02-02T14:25:36.12345Z");
  return instant.toString();
}

export function Temporal_Instant_prototype_until_add_subtract(): string {
  const out: string[] = [];
  const earlier = Temporal.Instant.from("1969-07-24T16:50:35.123456789Z");
  const later = Temporal.Instant.from("2019-10-29T10:46:38.271986102Z");
  const diff = earlier.until(later);
  out.push(`${later.until(earlier)}`);
  out.push(`${later.since(earlier)}`);
  out.push(`${earlier.add(diff)}`);
  out.push(`${later.subtract(diff)}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_until_invalid_increments(): string {
  const out: string[] = [];
  const earlier = Temporal.Instant.from("1969-07-24T16:50:35.123456789Z");
  const later = Temporal.Instant.from("2019-10-29T10:46:38.271986102Z");
  const largestUnit = "hours";
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "hours",
  roundingIncrement: 11
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "minutes",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "seconds",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "milliseconds",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "microseconds",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "nanoseconds",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "hours",
  roundingIncrement: 24
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "minutes",
  roundingIncrement: 60
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "seconds",
  roundingIncrement: 60
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "milliseconds",
  roundingIncrement: 1000
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "microseconds",
  roundingIncrement: 1000
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = earlier.until(later, {
  largestUnit,
  smallestUnit: "nanoseconds",
  roundingIncrement: 1000
}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Instant_prototype_until_largestunit_default(): string {
  const out: string[] = [];
  const earlier = Temporal.Instant.from("1969-07-24T16:50:35.123456789Z");
  const later = Temporal.Instant.from("2019-10-29T10:46:38.271986102Z");
  out.push(`${earlier.until(later, {
  smallestUnit: "hours",
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  smallestUnit: "minutes",
  roundingMode: "halfExpand"
})}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_until_minutes_and_hours(): string {
  const out: string[] = [];
  const feb20 = Temporal.Instant.from("2020-02-01T00:00Z");
  const feb21 = Temporal.Instant.from("2021-02-01T00:00Z");
  out.push(`${feb20.until(feb21, { largestUnit: "hours" })}`);
  out.push(`${feb20.until(feb21, { largestUnit: "minutes" })}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_until_rounding_increments(): string {
  const out: string[] = [];
  const earlier = Temporal.Instant.from("1969-07-24T16:50:35.123456789Z");
  const later = Temporal.Instant.from("2019-10-29T10:46:38.271986102Z");
  const largestUnit = "hours";
  out.push(`${earlier.until(later, {
  largestUnit,
  smallestUnit: "hours",
  roundingIncrement: 4,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  largestUnit,
  smallestUnit: "minutes",
  roundingIncrement: 30,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  largestUnit,
  smallestUnit: "seconds",
  roundingIncrement: 15,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  largestUnit,
  smallestUnit: "milliseconds",
  roundingIncrement: 10,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  largestUnit,
  smallestUnit: "microseconds",
  roundingIncrement: 10,
  roundingMode: "halfExpand"
})}`);
  out.push(`${earlier.until(later, {
  largestUnit,
  smallestUnit: "nanoseconds",
  roundingIncrement: 10,
  roundingMode: "halfExpand"
})}`);
  return out.join("\n");
}

export function Temporal_Instant_prototype_until_subseconds(): string {
  const out: string[] = [];
  const feb20 = Temporal.Instant.from("2020-02-01T00:00Z");
  const feb21 = Temporal.Instant.from("2021-02-01T00:00Z");
  const latersub = feb20.add({
  hours: 24,
  milliseconds: 250,
  microseconds: 250,
  nanoseconds: 250
});
  const msDiff = feb20.until(latersub, { largestUnit: "milliseconds" });
  out.push(`${msDiff}`);
  const µsDiff = feb20.until(latersub, { largestUnit: "microseconds" });
  out.push(`${µsDiff}`);
  const nsDiff = feb20.until(latersub, { largestUnit: "nanoseconds" });
  out.push(`${nsDiff}`);
  return out.join("\n");
}
