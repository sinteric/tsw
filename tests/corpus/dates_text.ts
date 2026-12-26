function said(f: () => string): string {
  try {
    return f();
  } catch (e) {
    return e instanceof Error ? e.name : "?";
  }
}

const TEXTS: readonly string[] = [
  "2026-03-01",
  "2026-02-29",
  "2024-02-29",
  "20260301",
  "2026-3-1",
  "2026-03-01T09:00",
  "2026-03-01T0900",
  "2026-03-01t09:00:05.123456789",
  "2026-03-01 09:00:05,5",
  "2026-03-01T09:00:05.1234567891",
  "2026-03-01T24:00",
  "2026-03-01T23:59:60",
  "2026-03-01T09:60",
  "2026-03-01T09",
  "2026-03-01T09:00Z",
  "2026-03-01T09:00z",
  "2026-03-01T09:00+09:00",
  "2026-03-01T09:00+0900",
  "2026-03-01T09:00+09",
  "2026-03-01T09:00-00:00",
  "2026-03-01T09:00+09:00:30.5",
  "2026-03-01T09:00+09:00[Asia/Seoul]",
  "2026-03-01T09:00[Asia/Seoul]",
  "2026-03-01T09:00Z[Asia/Seoul]",
  "2026-03-01T09:00+08:00[Asia/Seoul]",
  "2026-03-01[Asia/Seoul]",
  "2026-03-01T09:00[+09:00]",
  "2026-03-01T09:00[!Asia/Seoul]",
  "2026-03-01T09:00[Asia/Seoul][u-ca=iso8601]",
  "2026-03-01T09:00[u-ca=iso8601]",
  "2026-03-01[u-ca=iso8601]",
  "2026-03-01[!u-ca=iso8601]",
  "2026-03-01[foo=bar]",
  "2026-03-01[!foo=bar]",
  "2026-03-01[u-ca=iso8601][u-ca=iso8601]",
  "2026-03-01T09:00+09:00[Mars/Base]",
  "+002026-03-01",
  "-000001-03-01",
  "-000000-03-01",
  "+000000-03-01",
  "+0026-03-01",
  "12026-03-01",
  "2026-13-01",
  "2026-00-01",
  "2026-12-32",
  "2026-12-00",
  "2026-03",
  "2026",
  "09:00",
  "T09:00",
  "T09",
  "09",
  "0900",
  "T0900",
  "090000.5",
  "09:00:00.5",
  "09:0",
  "9:00",
  "09:00Z",
  "09:00+09:00",
  "09:00[Asia/Seoul]",
  "2026-060",
  "2026-W10-1",
  "1214",
  "T1214",
  "12-14",
  "202612",
  "2026-03-01T",
  "2026-03-01T09:00:",
  "2026-03-01T09:00:00.",
  "2026-03-01T09:0000",
  " 2026-03-01",
  "2026-03-01 ",
  "2026-03-01\u2212",
  "\u22122026-03-01",
  "2026-03-01T09:00\u221205:00",
  "2026-03-01T09:00-05:00",
  "hello",
  "",
  "P1D",
  "P1Y2M3W4DT5H6M7.5S",
  "-P1D",
  "+P1D",
  "p1dt2h",
  "P",
  "PT",
  "P1",
  "P1H",
  "PT1D",
  "P1DT",
  "P1.5D",
  "PT1.5H",
  "PT1.5H30M",
  "PT1,25M",
  "PT0.000000001S",
  "PT0.0000000001S",
  "P1W1D",
  "P1D1W",
  "PT1M1H",
  "P-1D",
  "P1Y1Y",
  "PT99999999999999999999S",
  "P0D",
  "-PT0S",
  "P99999999999D",
  "PT1.999999999H",
  "2026-03-08T02:30[America/New_York]",
  "2026-11-01T01:30[America/New_York]",
  "2026-11-01T01:30-05:00[America/New_York]",
  "2026-11-01T01:30-04:00[America/New_York]",
  "2026-11-01T01:30-06:00[America/New_York]",
  "1900-01-01T00:00-04:56[America/New_York]",
  "1883-01-01T00:00-04:56:02[America/New_York]",
  "1883-01-01T00:00-04:56[America/New_York]",
  "1883-01-01T00:00-04:56:00[America/New_York]",
  "2026-03-01T09:00:00-05:00[america/new_york]",
  "2026-03-01T09:00[UTC]",
  "2026-03-01T09:00[Asia/0]",
  "2026-03-01T09:00[America/0ew_York]",
  "2026-03-01[+09:00]",
  "2026-03-01T09:00Z[UTC]",
  "2026-03-01T09:00+00:00[UTC]",
  "-271821-04-19",
  "-271821-04-18",
  "-271821-04-19T00:00",
  "-271821-04-19T00:00:00.000000001",
  "+275760-09-13",
  "+275760-09-14",
  "+275760-09-13T23:59:59.999999999",
  "-271821-04-20T00:00Z",
  "-271821-04-19T23:59Z",
  "2016-12-31T23:59:60Z",
  "2026-03-01T00:00+23:59",
  "2026-03-01T00:00+24:00",
  "2026-03-01T00:00+09:60"
];
export function reads(n: i64): string {
  let out = "";
  for (const t of TEXTS) {
    out += `${t.split(" ").join("_")} | ${said(() => Temporal.PlainDate.from(t).toString())} | ${said(() => Temporal.PlainTime.from(t).toString())} | ${said(() => Temporal.PlainDateTime.from(t).toString())} | ${said(() => Temporal.Instant.from(t).toString())} | ${said(() => Temporal.ZonedDateTime.from(t).toString())} | ${said(() => Temporal.Duration.from(t).toString())}\n`;
  }
  return out;
}

export function ends(n: i64): string {
  const first = "-271821-04-19";
  const last = "+275760-09-13";
  let out = `${said(() => Temporal.PlainDate.from(first).toString())} ${said(() => Temporal.PlainDate.from(last).toString())} ${said(() => Temporal.PlainDate.from(first).subtract({ days: 1 }).toString())} ${said(() => Temporal.PlainDate.from(last).add({ days: 1 }).toString())}\n`;
  out += `${said(() => Temporal.PlainDate.from(first).until(last).toString())} ${said(() => Temporal.PlainDate.from(first).until(last, { largestUnit: "year" }).toString())} ${said(() => Temporal.PlainDate.from(last).until(first, { largestUnit: "month" }).toString())}\n`;
  out += `${said(() => Temporal.PlainDate.from(first).toPlainDateTime().toString())} ${said(() => Temporal.PlainDate.from(first).toPlainDateTime("00:00:00.000000001").toString())} ${said(() => Temporal.PlainDate.from(last).toPlainDateTime("23:59:59.999999999").toString())} ${said(() => Temporal.PlainDate.from(last).toPlainDateTime("23:59:59.999999999").add({ nanoseconds: 1 }).toString())}\n`;
  out += `${said(() => Temporal.PlainDate.from(first).toZonedDateTime("UTC").toString())} ${said(() => Temporal.PlainDate.from(last).toZonedDateTime("UTC").toString())} ${said(() => Temporal.PlainDate.from(last).toZonedDateTime("+09:00").toString())} ${said(() => Temporal.PlainDate.from(last).toZonedDateTime("-09:00").toString())}\n`;
  out += `${said(() => Temporal.Instant.from("-271821-04-20T00:00Z").toString())} ${said(() => Temporal.Instant.from("-271821-04-20T00:00Z").subtract({ nanoseconds: 1 }).toString())} ${said(() => Temporal.Instant.from("+275760-09-13T00:00Z").toString())} ${said(() => Temporal.Instant.from("+275760-09-13T00:00Z").add({ nanoseconds: 1 }).toString())} ${said(() => Temporal.Instant.from("-271821-04-20T00:00Z").until("+275760-09-13T00:00Z", { largestUnit: "hour" }).toString())} ${said(() => Temporal.Instant.from("-271821-04-20T00:00Z").until("+275760-09-13T00:00Z").toString())}\n`;
  out += `${said(() => new Temporal.PlainDate(2026, 2, 29).toString())} ${said(() => new Temporal.PlainDate(2026, 0, 1).toString())} ${said(() => new Temporal.PlainTime(24).toString())} ${said(() => new Temporal.Duration(1, -1).toString())} ${said(() => Temporal.PlainDate.from({ year: 2026, month: 2, day: 31 }).toString())} ${said(() => Temporal.PlainDate.from({ year: 2026, month: 2, day: 31 }, { overflow: "reject" }).toString())} ${said(() => Temporal.PlainDate.from({ year: 2026, month: -2, day: 31 }).toString())} ${said(() => Temporal.PlainDate.from({ year: 2026, month: 13, day: 1 }).toString())} ${said(() => Temporal.PlainTime.from({ hour: 25, minute: 61, second: 0 }).toString())}\n`;
  out += `${said(() => Temporal.PlainDate.from("2026-01-31").add({ months: 1 }).toString())} ${said(() => Temporal.PlainDate.from("2026-01-31").add({ months: 1 }, { overflow: "reject" }).toString())} ${said(() => Temporal.PlainDate.from("2024-02-29").with({ year: 2025 }).toString())} ${said(() => Temporal.PlainDate.from("2024-02-29").with({ year: 2025 }, { overflow: "reject" }).toString())} ${said(() => Temporal.PlainDate.from("2024-02-29").add({ years: 400000 }).toString())} ${said(() => Temporal.PlainDate.from("2024-02-29").add("PT36H").toString())} ${said(() => Temporal.PlainDate.from("2024-02-29").subtract("P1D").toString())}\n`;
  out += `${said(() => Temporal.Duration.from({ hours: 1, minutes: -1 }).toString())} ${said(() => Temporal.Duration.from({ years: 4294967296 }).toString())} ${said(() => Temporal.Duration.from({ years: 4294967295 }).toString())} ${said(() => Temporal.Duration.from({ seconds: 9007199254740991 }).toString())} ${said(() => Temporal.Duration.from({ seconds: 9007199254740991, milliseconds: 1000 }).toString())} ${said(() => Temporal.Duration.from({ days: 104249991374 }).toString())} ${said(() => Temporal.Duration.from({ days: 104249991375 }).toString())} ${said(() => Temporal.Duration.from({ seconds: 9007199254740991 }).round({ largestUnit: "day" }).toString())} ${said(() => Temporal.Duration.from({ seconds: 9007199254740991 }).add({ seconds: 1 }).toString())} ${said(() => Temporal.Duration.from({ days: 104249991374 }).total("second").toString())} ${said(() => Temporal.PlainDate.from("2020-01-01").add({ days: 104249991374 }).toString())}\n`;
  out += `${said(() => Temporal.Duration.from({ years: 1 }).round("day").toString())} ${said(() => Temporal.Duration.from({ days: 1 }).round({ largestUnit: "month" }).toString())} ${said(() => Temporal.Duration.from({ years: 1 }).add({ days: 1 }).toString())} ${said(() => String(Temporal.Duration.compare({ years: 1 }, { days: 365 })))} ${said(() => String(Temporal.Duration.compare({ hours: 24 }, { days: 1 })))} ${said(() => String(Temporal.Duration.compare({ years: 1 }, { years: 1 })))} ${new Temporal.Duration()} ${Temporal.Duration.from("-P1Y2M3W4DT5H6M7.008009S").nanoseconds} ${Temporal.Duration.from("-P1Y2M3W4DT5H6M7.008009S").microseconds} ${Temporal.Duration.from("PT1.5H")} ${Temporal.Duration.from("PT0.1M")}\n`;
  const zones = ["Asia/Seoul", "Mars/Base", "+09:00", "+0900", "+09", "+09:00:30", "utc", "UTC", "Etc/UTC", "", "2026-01-01T00:00Z", "2026-01-01T00:00+09:00", "2026-01-01T00:00", "2026-01-01", "-002026-01-01T00Z", "2026-01-01T00:00Z[Asia/Seoul]", "2026-01-01T00:00+09:00:30", "+24:00", "GMT", "Asia/Kolkata", "Asia/Calcutta"];
  for (const z of zones) {
    out += `${z} ${said(() => Temporal.PlainDate.from("2026-03-01").toZonedDateTime(z).toString())}\n`;
  }
  const t = Temporal.PlainTime.from("23:59:59.999999999");
  out += `${t.add({ nanoseconds: 1 })} ${t.round("second")} ${t.toString({ smallestUnit: "second", roundingMode: "ceil" })} ${t.toString({ fractionalSecondDigits: 0 })} ${said(() => t.toString({ fractionalSecondDigits: 10 }))} ${t.toString({ fractionalSecondDigits: 9 })} ${said(() => t.round({ smallestUnit: "hour", roundingIncrement: 5 }).toString())} ${said(() => t.round({ smallestUnit: "hour", roundingIncrement: 24 }).toString())} ${t.round({ smallestUnit: "hour", roundingIncrement: 12 })} ${new Temporal.PlainTime()} ${t.toJSON()}\n`;
  const i = Temporal.Instant.fromEpochMilliseconds(-1);
  out += `${i} ${i.epochMilliseconds} ${i.epochNanoseconds} ${i.toString({ timeZone: "Asia/Seoul" })} ${i.toString({ smallestUnit: "minute" })} ${i.round({ smallestUnit: "hour", roundingIncrement: 24 })} ${i.toZonedDateTimeISO("America/New_York")} ${new Temporal.Instant(-1).epochMilliseconds} ${new Temporal.ZonedDateTime(-1, "Asia/Seoul")} ${Temporal.Instant.compare(i, "1970-01-01T00:00Z")} ${i.equals("1969-12-31T23:59:59.999Z")} ${said(() => String(Temporal.Instant.fromEpochMilliseconds(8640000000000001)))} ${said(() => String(Temporal.Instant.fromEpochMilliseconds(8640000000000000)))}\n`;
  return out + String(n);
}
