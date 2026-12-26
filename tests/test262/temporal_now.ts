export function Temporal_Now_instant_return_value_distinct(): string {
  const out: string[] = [];
  const instant1 = Temporal.Now.instant();
  const instant2 = Temporal.Now.instant();
  out.push(`${instant1}`);
  return out.join("\n");
}

export function Temporal_Now_plainDateISO_timezone_string_datetime(): string {
  const out: string[] = [];
  let timeZone = "2021-08-19T17:30";
  try { const got = Temporal.Now.plainDateISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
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
  try { const got = Temporal.Now.plainDateISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  [
  "2021-08-19T17:30Z",
  "2021-08-19T1730Z",
  "2021-08-19T17:30-07:00",
  "2021-08-19T1730-07:00",
  "2021-08-19T17:30-0700",
  "2021-08-19T1730-0700",
  "2021-08-19T17:30[UTC]",
  "2021-08-19T1730[UTC]",
  "2021-08-19T17:30Z[UTC]",
  "2021-08-19T1730Z[UTC]",
  "2021-08-19T17:30-07:00[UTC]",
  "2021-08-19T1730-07:00[UTC]",
  "2021-08-19T17:30-0700[UTC]",
  "2021-08-19T1730-0700[UTC]",
].forEach((timeZone) => {
  Temporal.Now.plainDateISO(timeZone);
});
  return out.join("\n");
}

export function Temporal_Now_plainDateISO_timezone_string_leap_second(): string {
  const out: string[] = [];
  let timeZone = "2016-12-31T23:59:60+00:00[UTC]";
  Temporal.Now.plainDateISO(timeZone);
  timeZone = "2021-08-19T17:30:45.123456789+23:59[+23:59:60]";
  try { const got = Temporal.Now.plainDateISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Now_plainDateISO_timezone_string_sub_minute_offset(): string {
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
  try { const got = Temporal.Now.plainDateISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Now_plainDateISO_timezone_string_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31T17:45Z",
  "-000000-10-31T17:45+00:00[UTC]",
];
  invalidStrings.forEach((timeZone) => {
  try { const got = Temporal.Now.plainDateISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Now_plainDateTimeISO_timezone_string_datetime(): string {
  const out: string[] = [];
  let timeZone = "2021-08-19T17:30";
  try { const got = Temporal.Now.plainDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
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
  try { const got = Temporal.Now.plainDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  [
  "2021-08-19T17:30Z",
  "2021-08-19T1730Z",
  "2021-08-19T17:30-07:00",
  "2021-08-19T1730-07:00",
  "2021-08-19T17:30-0700",
  "2021-08-19T1730-0700",
  "2021-08-19T17:30[UTC]",
  "2021-08-19T1730[UTC]",
  "2021-08-19T17:30Z[UTC]",
  "2021-08-19T1730Z[UTC]",
  "2021-08-19T17:30-07:00[UTC]",
  "2021-08-19T1730-07:00[UTC]",
  "2021-08-19T17:30-0700[UTC]",
  "2021-08-19T1730-0700[UTC]",
].forEach((timeZone) => {
  Temporal.Now.plainDateTimeISO(timeZone);
});
  return out.join("\n");
}

export function Temporal_Now_plainDateTimeISO_timezone_string_leap_second(): string {
  const out: string[] = [];
  let timeZone = "2016-12-31T23:59:60+00:00[UTC]";
  Temporal.Now.plainDateTimeISO(timeZone);
  timeZone = "2021-08-19T17:30:45.123456789+23:59[+23:59:60]";
  try { const got = Temporal.Now.plainDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Now_plainDateTimeISO_timezone_string_sub_minute_offset(): string {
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
  try { const got = Temporal.Now.plainDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Now_plainDateTimeISO_timezone_string_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31T17:45Z",
  "-000000-10-31T17:45+00:00[UTC]",
];
  invalidStrings.forEach((timeZone) => {
  try { const got = Temporal.Now.plainDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Now_plainTimeISO_timezone_string_datetime(): string {
  const out: string[] = [];
  let timeZone = "2021-08-19T17:30";
  try { const got = Temporal.Now.plainTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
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
  try { const got = Temporal.Now.plainTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  [
  "2021-08-19T17:30Z",
  "2021-08-19T1730Z",
  "2021-08-19T17:30-07:00",
  "2021-08-19T1730-07:00",
  "2021-08-19T17:30-0700",
  "2021-08-19T1730-0700",
  "2021-08-19T17:30[UTC]",
  "2021-08-19T1730[UTC]",
  "2021-08-19T17:30Z[UTC]",
  "2021-08-19T1730Z[UTC]",
  "2021-08-19T17:30-07:00[UTC]",
  "2021-08-19T1730-07:00[UTC]",
  "2021-08-19T17:30-0700[UTC]",
  "2021-08-19T1730-0700[UTC]",
].forEach((timeZone) => {
  Temporal.Now.plainTimeISO(timeZone);
});
  return out.join("\n");
}

export function Temporal_Now_plainTimeISO_timezone_string_leap_second(): string {
  const out: string[] = [];
  let timeZone = "2016-12-31T23:59:60+00:00[UTC]";
  Temporal.Now.plainTimeISO(timeZone);
  timeZone = "2021-08-19T17:30:45.123456789+23:59[+23:59:60]";
  try { const got = Temporal.Now.plainTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Now_plainTimeISO_timezone_string_sub_minute_offset(): string {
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
  try { const got = Temporal.Now.plainTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Now_plainTimeISO_timezone_string_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31T17:45Z",
  "-000000-10-31T17:45+00:00[UTC]",
];
  invalidStrings.forEach((timeZone) => {
  try { const got = Temporal.Now.plainTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Now_zonedDateTimeISO_return_value_3() {
  const zdt = Temporal.Now.zonedDateTimeISO();
  return zdt.timeZoneId;
}

export function Temporal_Now_zonedDateTimeISO_time_zone_undefined_2() {
  const systemTimeZone = Temporal.Now.timeZoneId();
  const resultImplicit = Temporal.Now.zonedDateTimeISO();
  return resultImplicit.timeZoneId;
}

export function Temporal_Now_zonedDateTimeISO_timezone_case_insensitive(): string {
  const out: string[] = [];
  const timeZone = 'UtC';
  const result = Temporal.Now.zonedDateTimeISO(timeZone);
  out.push(`${result.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_Now_zonedDateTimeISO_timezone_string_datetime(): string {
  const out: string[] = [];
  let timeZone = "2021-08-19T17:30";
  try { const got = Temporal.Now.zonedDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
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
  try { const got = Temporal.Now.zonedDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  timeZone = "2021-08-19T17:30Z";
  const result1 = Temporal.Now.zonedDateTimeISO(timeZone);
  out.push(`${result1.timeZoneId}`);
  timeZone = "2021-08-19T17:30-07:00";
  const result2 = Temporal.Now.zonedDateTimeISO(timeZone);
  out.push(`${result2.timeZoneId}`);
  timeZone = "2021-08-19T17:30[UTC]";
  const result3 = Temporal.Now.zonedDateTimeISO(timeZone);
  out.push(`${result3.timeZoneId}`);
  timeZone = "2021-08-19T17:30Z[UTC]";
  const result4 = Temporal.Now.zonedDateTimeISO(timeZone);
  out.push(`${result4.timeZoneId}`);
  timeZone = "2021-08-19T17:30-07:00[UTC]";
  const result5 = Temporal.Now.zonedDateTimeISO(timeZone);
  out.push(`${result5.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_Now_zonedDateTimeISO_timezone_string_leap_second(): string {
  const out: string[] = [];
  let timeZone = "2016-12-31T23:59:60+00:00[UTC]";
  const result = Temporal.Now.zonedDateTimeISO(timeZone);
  out.push(`${result.timeZoneId}`);
  timeZone = "2021-08-19T17:30:45.123456789+23:59[+23:59:60]";
  try { const got = Temporal.Now.zonedDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Now_zonedDateTimeISO_timezone_string_multiple_offsets(): string {
  const out: string[] = [];
  const timeZone = "2021-08-19T17:30:45.123456789-12:12[+01:46]";
  const result = Temporal.Now.zonedDateTimeISO(timeZone);
  out.push(`${result.timeZoneId}`);
  return out.join("\n");
}

export function Temporal_Now_zonedDateTimeISO_timezone_string_sub_minute_offset(): string {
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
  try { const got = Temporal.Now.zonedDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Now_zonedDateTimeISO_timezone_string_year_zero(): string {
  const out: string[] = [];
  const invalidStrings = [
  "-000000-10-31T17:45Z",
  "-000000-10-31T17:45+00:00[UTC]",
];
  invalidStrings.forEach((timeZone) => {
  try { const got = Temporal.Now.zonedDateTimeISO(timeZone); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Now_zonedDateTimeISO_timezone_string(): string {
  const out: string[] = [];
  ["UTC", "+01:30"].forEach((timeZone) => {
  const result = Temporal.Now.zonedDateTimeISO(timeZone);
  out.push(`${result.timeZoneId}`);
});
  return out.join("\n");
}
