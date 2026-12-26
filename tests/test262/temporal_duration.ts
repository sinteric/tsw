export function Temporal_Duration_basic(): string {
  const out: string[] = [];
  out.push(`${new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 0)}`);
  out.push(`${new Temporal.Duration(-5, -5, -5, -5, -5, -5, -5, -5, -5, 0)}`);
  out.push(`${new Temporal.Duration(-0, -0, -0, -0, -0, -0, -0, -0, -0, -0)}`);
  return out.join("\n");
}

export function Temporal_Duration_call_builtin_1(): string {
  const duration = new Temporal.Duration(1, 1);
  return `${duration}`;
}

export function Temporal_Duration_compare_argument_cast_1() {
  return Temporal.Duration.compare("PT12H", new Temporal.Duration());
}

export function Temporal_Duration_compare_argument_cast_2() {
  return Temporal.Duration.compare({ hours: 12 }, new Temporal.Duration());
}

export function Temporal_Duration_compare_argument_cast_4() {
  return Temporal.Duration.compare(new Temporal.Duration(), "PT12H");
}

export function Temporal_Duration_compare_argument_cast_5() {
  return Temporal.Duration.compare(new Temporal.Duration(), { hours: 12 });
}

export function Temporal_Duration_compare_argument_string_fractional_units_rounding_mode(): string {
  const out: string[] = [];
  const expectedPos = new Temporal.Duration(0, 0, 0, 0, 1, 1, 52, 500);
  const expectedNeg = new Temporal.Duration(0, 0, 0, 0, -1, -1, -52, -500);
  out.push(`${Temporal.Duration.compare("PT1.03125H", expectedPos)}`);
  out.push(`${Temporal.Duration.compare("-PT1.03125H", expectedNeg)}`);
  out.push(`${Temporal.Duration.compare(expectedPos, "PT1.03125H")}`);
  out.push(`${Temporal.Duration.compare(expectedNeg, "-PT1.03125H")}`);
  return out.join("\n");
}

export function Temporal_Duration_compare_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const expectedHours = new Temporal.Duration(0, 0, 0, 0, -24, -34, -4, -404, -442, -800);
  const resultHours1 = Temporal.Duration.compare("-PT24.567890123H", expectedHours);
  out.push(`${resultHours1}`);
  const resultHours2 = Temporal.Duration.compare(expectedHours, "-PT24.567890123H");
  out.push(`${resultHours2}`);
  const expectedMinutes = new Temporal.Duration(0, 0, 0, 0, 0, -1440, -34, -73, -407, -380);
  const resultMinutes1 = Temporal.Duration.compare("-PT1440.567890123M", expectedMinutes);
  out.push(`${resultMinutes1}`);
  const resultMinutes2 = Temporal.Duration.compare("-PT1440.567890123M", expectedMinutes);
  out.push(`${resultMinutes2}`);
  return out.join("\n");
}

export function Temporal_Duration_compare_basic(): string {
  const out: string[] = [];
  const td1pos = new Temporal.Duration(0, 0, 0, 0, 5, 5, 5, 5, 5, 5);
  const td2pos = new Temporal.Duration(0, 0, 0, 0, 5, 4, 5, 5, 5, 5);
  const td1neg = new Temporal.Duration(0, 0, 0, 0, -5, -5, -5, -5, -5, -5);
  const td2neg = new Temporal.Duration(0, 0, 0, 0, -5, -4, -5, -5, -5, -5);
  out.push(`${Temporal.Duration.compare(td1pos, td1pos)}`);
  out.push(`${Temporal.Duration.compare(td2pos, td1pos)}`);
  out.push(`${Temporal.Duration.compare(td1pos, td2pos)}`);
  out.push(`${Temporal.Duration.compare(td1neg, td1neg)}`);
  out.push(`${Temporal.Duration.compare(td2neg, td1neg)}`);
  out.push(`${Temporal.Duration.compare(td1neg, td2neg)}`);
  out.push(`${Temporal.Duration.compare(td1neg, td2pos)}`);
  out.push(`${Temporal.Duration.compare(td1pos, td2neg)}`);
  const dd1pos = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const dd2pos = new Temporal.Duration(5, 5, 5, 5, 5, 4, 5, 5, 5, 5);
  const dd1neg = new Temporal.Duration(-5, -5, -5, -5, -5, -5, -5, -5, -5, -5);
  const dd2neg = new Temporal.Duration(-5, -5, -5, -5, -5, -4, -5, -5, -5, -5);
  const relativeTo = Temporal.PlainDate.from("2017-01-01");
  try { const got = Temporal.Duration.compare(dd1pos, dd2pos); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${Temporal.Duration.compare(dd1pos, dd1pos, { relativeTo })}`);
  out.push(`${Temporal.Duration.compare(dd2pos, dd1pos, { relativeTo })}`);
  out.push(`${Temporal.Duration.compare(dd1pos, dd2pos, { relativeTo })}`);
  out.push(`${Temporal.Duration.compare(dd1neg, dd1neg, { relativeTo })}`);
  out.push(`${Temporal.Duration.compare(dd2neg, dd1neg, { relativeTo })}`);
  out.push(`${Temporal.Duration.compare(dd1neg, dd2neg, { relativeTo })}`);
  out.push(`${Temporal.Duration.compare(dd1neg, dd2pos, { relativeTo })}`);
  out.push(`${Temporal.Duration.compare(dd1pos, dd2neg, { relativeTo })}`);
  return out.join("\n");
}

export function Temporal_Duration_compare_calendar_possibly_required(): string {
  const out: string[] = [];
  const duration1a = new Temporal.Duration(1);
  const duration1b = new Temporal.Duration(1, 0, 0, 0, 0, 0, 0, 0, 0, 1);
  const duration2a = new Temporal.Duration(0, 12);
  const duration2b = new Temporal.Duration(0, 12, 0, 0, 0, 0, 0, 0, 0, 1);
  const duration3a = new Temporal.Duration(0, 0, 5);
  const duration3b = new Temporal.Duration(0, 0, 5, 0, 0, 0, 0, 0, 0, 1);
  const duration4a = new Temporal.Duration(0, 0, 0, 42);
  const duration4b = new Temporal.Duration(0, 0, 0, 42, 0, 0, 0, 0, 0, 1);
  const relativeTo = new Temporal.PlainDate(2021, 12, 15);
  try { Temporal.Duration.compare(duration1a, duration1b); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${-1}`);
  try { Temporal.Duration.compare(duration2a, duration2b); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${-1}`);
  try { Temporal.Duration.compare(duration3a, duration3b); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${-1}`);
  out.push(`${-1}`);
  out.push(`${-1}`);
  return out.join("\n");
}

export function Temporal_Duration_compare_compare_no_precision_loss(): string {
  const out: string[] = [];
  const days200 = new Temporal.Duration(0, 0, 0, 200);
  const days200oneNanosecond = new Temporal.Duration(0, 0, 0, 200, 0, 0, 0, 0, 0, 1);
  out.push(`${Temporal.Duration.compare(days200, days200oneNanosecond)}`);
  return out.join("\n");
}

export function Temporal_Duration_compare_duration_out_of_range_added_to_relativeto(): string {
  const out: string[] = [];
  const relativeTo = new Temporal.PlainDate(2000, 1, 1);
  const zero = new Temporal.Duration();
  const instance = new Temporal.Duration(0, 0,  1,  toI64(Math.trunc((2 ** 53) / 86_400)));
  try { const got = Temporal.Duration.compare(instance, zero, {relativeTo}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.compare(zero, instance, {relativeTo}); out.push("no"); } catch (e) { out.push("thrown"); }
  const negInstance = new Temporal.Duration(0, 0,  -1,  toI64(-Math.trunc((2 ** 53) / 86_400)));
  try { const got = Temporal.Duration.compare(negInstance, zero, {relativeTo}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.compare(zero, negInstance, {relativeTo}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_compare_exhaustive_1() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(6),
    new Temporal.Duration(5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_2() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(3),
    new Temporal.Duration(4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_3() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(2, 6),
    new Temporal.Duration(2, 5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_4() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 3),
    new Temporal.Duration(4, 4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_5() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(2, 1, 6),
    new Temporal.Duration(2, 1, 5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_6() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 7, 3),
    new Temporal.Duration(4, 7, 4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_7() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(2, 1, 3, 6),
    new Temporal.Duration(2, 1, 3, 5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_8() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 7, 2, 3),
    new Temporal.Duration(4, 7, 2, 4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_9() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(2, 1, 3, 12, 6),
    new Temporal.Duration(2, 1, 3, 12, 5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_10() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 7, 2, 40, 3),
    new Temporal.Duration(4, 7, 2, 40, 4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_11() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(2, 1, 3, 12, 6, 6),
    new Temporal.Duration(2, 1, 3, 12, 6, 5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_12() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 7, 2, 40, 12, 3),
    new Temporal.Duration(4, 7, 2, 40, 12, 4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_13() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(2, 1, 3, 12, 6, 30, 6),
    new Temporal.Duration(2, 1, 3, 12, 6, 30, 5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_14() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 3),
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_15() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(2, 1, 3, 12, 6, 30, 15, 6),
    new Temporal.Duration(2, 1, 3, 12, 6, 30, 15, 5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_16() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 45, 3),
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 45, 4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_17() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(2, 1, 3, 12, 6, 30, 15, 222, 6),
    new Temporal.Duration(2, 1, 3, 12, 6, 30, 15, 222, 5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_18() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 45, 333, 3),
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 45, 333, 4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_19() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(2, 1, 3, 12, 6, 30, 15, 222, 444, 6),
    new Temporal.Duration(2, 1, 3, 12, 6, 30, 15, 222, 444, 5),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_20() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 45, 333, 777, 3),
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 45, 333, 777, 4),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_21() {
  const plainDate = new Temporal.PlainDate(2000, 1, 1);
  return Temporal.Duration.compare(
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 45, 333, 777, 111),
    new Temporal.Duration(4, 7, 2, 40, 12, 15, 45, 333, 777, 111),
    { relativeTo: plainDate }
  );
}

export function Temporal_Duration_compare_exhaustive_43() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 6),
    new Temporal.Duration(0, 0, 0, 5)
  );
}

export function Temporal_Duration_compare_exhaustive_44() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 3),
    new Temporal.Duration(0, 0, 0, 4)
  );
}

export function Temporal_Duration_compare_exhaustive_45() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 12, 6),
    new Temporal.Duration(0, 0, 0, 12, 5)
  );
}

export function Temporal_Duration_compare_exhaustive_46() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 40, 3),
    new Temporal.Duration(0, 0, 0, 40, 4)
  );
}

export function Temporal_Duration_compare_exhaustive_47() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 12, 6, 6),
    new Temporal.Duration(0, 0, 0, 12, 6, 5)
  );
}

export function Temporal_Duration_compare_exhaustive_48() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 40, 12, 3),
    new Temporal.Duration(0, 0, 0, 40, 12, 4)
  );
}

export function Temporal_Duration_compare_exhaustive_49() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 12, 6, 30, 6),
    new Temporal.Duration(0, 0, 0, 12, 6, 30, 5)
  );
}

export function Temporal_Duration_compare_exhaustive_50() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 3),
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 4)
  );
}

export function Temporal_Duration_compare_exhaustive_51() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 12, 6, 30, 15, 6),
    new Temporal.Duration(0, 0, 0, 12, 6, 30, 15, 5)
  );
}

export function Temporal_Duration_compare_exhaustive_52() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 45, 3),
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 45, 4)
  );
}

export function Temporal_Duration_compare_exhaustive_53() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 12, 6, 30, 15, 222, 6),
    new Temporal.Duration(0, 0, 0, 12, 6, 30, 15, 222, 5)
  );
}

export function Temporal_Duration_compare_exhaustive_54() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 45, 333, 3),
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 45, 333, 4)
  );
}

export function Temporal_Duration_compare_exhaustive_55() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 12, 6, 30, 15, 222, 444, 6),
    new Temporal.Duration(0, 0, 0, 12, 6, 30, 15, 222, 444, 5)
  );
}

export function Temporal_Duration_compare_exhaustive_56() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 45, 333, 777, 3),
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 45, 333, 777, 4)
  );
}

export function Temporal_Duration_compare_exhaustive_57() {
  return Temporal.Duration.compare(
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 45, 333, 777, 111),
    new Temporal.Duration(0, 0, 0, 40, 12, 15, 45, 333, 777, 111)
  );
}

export function Temporal_Duration_compare_instances_identical(): string {
  const out: string[] = [];
  const duration1 = new Temporal.Duration(0, 0, 0, 5, 5, 5, 5, 5, 5, 5);
  const duration2 = new Temporal.Duration(0, 0, 0, 5, 5, 5, 5, 5, 5, 5);
  out.push(`${Temporal.Duration.compare(duration1, duration2)}`);
  const dateDuration1 = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const dateDuration2 = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  out.push(`${Temporal.Duration.compare(dateDuration1, dateDuration2)}`);
  const dateDuration3 = new Temporal.Duration(5, 5, 5, 5, 4, 65, 5, 5, 5, 5);
  try { const got = Temporal.Duration.compare(dateDuration1, dateDuration3); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_compare_options_object_1() {
  return Temporal.Duration.compare({ hours: 1 }, { minutes: 60 }, {});
}

export function Temporal_Duration_compare_options_undefined_1(): void {
  const duration1 = new Temporal.Duration(1);
  const duration2 = new Temporal.Duration(0, 12);
  const got = Temporal.Duration.compare(duration1, duration2);
}

export function Temporal_Duration_compare_relativeto_hour(): string {
  const out: string[] = [];
  const oneDay = new Temporal.Duration(0, 0, 0, 1);
  const hours24 = new Temporal.Duration(0, 0, 0, 0, 24);
  out.push(`${Temporal.Duration.compare(oneDay, hours24)}`);
  out.push(`${Temporal.Duration.compare(oneDay, hours24, { relativeTo: Temporal.PlainDate.from("2017-01-01") })}`);
  out.push(`${Temporal.Duration.compare(oneDay, hours24, { relativeTo: "2019-11-03" })}`);
  out.push(`${Temporal.Duration.compare(oneDay, hours24, { relativeTo: { year: 2019, month: 11, day: 3 } })}`);
  return out.join("\n");
}

export function Temporal_Duration_compare_relativeto_month(): string {
  const out: string[] = [];
  const oneMonth = new Temporal.Duration(0, 1);
  const days30 = new Temporal.Duration(0, 0, 0, 30);
  out.push(`${Temporal.Duration.compare(oneMonth, days30, { relativeTo: Temporal.PlainDate.from("2018-04-01") })}`);
  out.push(`${Temporal.Duration.compare(oneMonth, days30, { relativeTo: Temporal.PlainDate.from("2018-03-01") })}`);
  out.push(`${Temporal.Duration.compare(oneMonth, days30, { relativeTo: Temporal.PlainDate.from("2018-02-01") })}`);
  return out.join("\n");
}

export function Temporal_Duration_compare_relativeto_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(0, 0, 0, 0, 0,  5);
  const blankInstance = new Temporal.Duration();
  const validStrings = [
  "-271821-04-20T00:00Z[UTC]",
  "+275760-09-13T00:00Z[UTC]",
  "+275760-09-13T01:00+01:00[+01:00]",
  "+275760-09-13T23:59+23:59[+23:59]",
  "-271821-04-19",
  "-271821-04-19T01:00",
  "+275760-09-13",
  "+275760-09-13T23:00",
];
  for (const relativeTo of validStrings) {
  Temporal.Duration.compare(instance, blankInstance, { relativeTo });
}
  const invalidStrings = [
  "-271821-04-19T23:00-01:00[-01:00]",
  "-271821-04-19T00:01-23:59[-23:59]",
  "-271821-04-19T23:59:59.999999999Z[UTC]",
  "-271821-04-19T23:00-00:59[-00:59]",
  "-271821-04-19T00:00:00-23:59[-23:59]",
  "+275760-09-13T00:00:00.000000001Z[UTC]",
  "+275760-09-13T01:00+00:59[+00:59]",
  "+275760-09-14T00:00+23:59[+23:59]",
  "-271821-04-18",
  "-271821-04-18T23:00",
  "+275760-09-14",
  "+275760-09-14T01:00",
];
  for (const relativeTo of invalidStrings) {
  try { const got = Temporal.Duration.compare(instance, blankInstance, { relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Duration_compare_relativeto_string_wrong_offset(): string {
  const out: string[] = [];
  const duration1 = new Temporal.Duration(0, 0, 0, 31);
  const duration2 = new Temporal.Duration(0, 1);
  try { const got = Temporal.Duration.compare(duration1, duration2, { relativeTo: "2000-01-01T00:00+05:30[UTC]" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.compare(duration1, duration2, { relativeTo: "1971-01-01T00:00+02:00[-00:44]" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_compare_relativeto_undefined_throw_on_calendar_units(): string {
  const out: string[] = [];
  const oneYear = new Temporal.Duration(1);
  const oneMonth = new Temporal.Duration(0, 1);
  const oneWeek = new Temporal.Duration(0, 0, 1);
  const oneDay = new Temporal.Duration(0, 0, 0, 1);
  const twoDays = new Temporal.Duration(0, 0, 0, 2);
  out.push(`${Temporal.Duration.compare(oneDay, twoDays)}`);
  try { const got = Temporal.Duration.compare(oneWeek, oneDay); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.compare(oneDay, oneWeek); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.compare(oneMonth, oneDay); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.compare(oneDay, oneMonth); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.compare(oneYear, oneDay); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.compare(oneDay, oneYear); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_compare_relativeto_year(): string {
  const out: string[] = [];
  const oneYear = new Temporal.Duration(1);
  const days365 = new Temporal.Duration(0, 0, 0, 365);
  out.push(`${Temporal.Duration.compare(oneYear, days365, { relativeTo: Temporal.PlainDate.from("2017-01-01") })}`);
  out.push(`${Temporal.Duration.compare(oneYear, days365, { relativeTo: Temporal.PlainDate.from("2016-01-01") })}`);
  return out.join("\n");
}

export function Temporal_Duration_compare_year_zero(): string {
  const out: string[] = [];
  const duration1 = new Temporal.Duration(1);
  const duration2 = new Temporal.Duration(2);
  const bad = "-000000-11-01";
  try { const got = Temporal.Duration.compare(duration1, duration2, { relativeTo: bad }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_constructor(): string {
  const out: string[] = [];
  try { const got = new Temporal.Duration(); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_from_argument_duration(): string {
  const out: string[] = [];
  const orig = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 987, 654, 321);
  const result = Temporal.Duration.from(orig);
  out.push(`${result}`);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_from_argument_object_invalid_1(): void {
  const got = Temporal.Duration.from({});
}

export function Temporal_Duration_from_argument_propertybag(): string {
  const out: string[] = [];
  out.push(`${Temporal.Duration.from({
  years: 0,
  months: 0,
  weeks: 0,
  days: 0,
  hours: 0,
  minutes: 0,
  seconds: 0,
  milliseconds: 0,
  microseconds: 0,
  nanoseconds: 0
})}`);
  out.push(`${Temporal.Duration.from({
  years: 1,
  months: 2,
  weeks: 3,
  days: 4,
  hours: 5,
  minutes: 6,
  seconds: 7,
  milliseconds: 8,
  microseconds: 9,
  nanoseconds: 10
})}`);
  out.push(`${Temporal.Duration.from({
  years: -1,
  months: -2,
  weeks: -3,
  days: -4,
  hours: -5,
  minutes: -6,
  seconds: -7,
  milliseconds: -8,
  microseconds: -9,
  nanoseconds: -10
})}`);
  return out.join("\n");
}

export function Temporal_Duration_from_argument_string_fractional_units_rounding_mode(): string {
  const out: string[] = [];
  const resultPosHours = Temporal.Duration.from("PT1.03125H");
  out.push(`${resultPosHours}`);
  const resultNegHours = Temporal.Duration.from("-PT1.03125H");
  out.push(`${resultNegHours}`);
  const resultPosMinutes = Temporal.Duration.from('PT3.125M');
  out.push(`${resultPosMinutes}`);
  const resultNegMinutes = Temporal.Duration.from('-PT3,025M');
  out.push(`${resultNegMinutes}`);
  const resultPosSeconds = Temporal.Duration.from("PT46H66M71.50040904S");
  out.push(`${resultPosSeconds}`);
  const resultNegSeconds = Temporal.Duration.from("-PT46H66M71.50040904S");
  out.push(`${resultNegSeconds}`);
  const resultPosSecondsWithDate = Temporal.Duration.from('P11Y22M33W44D' + 'T55H66M77.987654321S');
  out.push(`${resultPosSecondsWithDate}`);
  const resultNegSecondsWithDate = Temporal.Duration.from('-P11Y22M33W44D' + 'T55H66M77.987654321S');
  out.push(`${resultNegSecondsWithDate}`);
  return out.join("\n");
}

export function Temporal_Duration_from_argument_string_fractional_with_zero_subparts(): string {
  const out: string[] = [];
  const invalid = [
  "PT0.1H0M",

  "PT0.1H0.0M",

  "PT0.1H0S",

  "PT0.1H0.0S",

  "PT0.1M0S",

  "PT0.1M0.0S",
];
  for (let string of invalid) {
  try { const got = Temporal.Duration.from(string); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Duration_from_argument_string_invalid(): string {
  const out: string[] = [];
  const tests = [
  "P1Y1M1W1DT1H1M1.123456789123S",
  "P0.5Y",
  "P1Y0,5M",
  "P1Y1M0.5W",
  "P1Y1M1W0,5D",
  "P1Y1M1W1DT0.5H5S",
  "P1Y1M1W1DT1.5H0,5M",
  "P1Y1M1W1DT1H0.5M0.5S",
  "P",
  "PT",
  "P1DT",
  "-P",
  "-PT",
  "+P",
  "+PT",
  "P1Y1M1W1DT1H1M1.01Sjunk",
  "P-1Y1M",
  "P1Y-1M",
  "P2H",
  "P2.5M",
  "P2,5M",
  "P2S",
  "PT2.H3M",
  "PT2,H3M",
  "PT2.H3S",
  "PT2,H3S",
  "PT2.H0.5M",
  "PT2,H0,5M",
  "PT2.H0.5S",
  "PT2,H0,5S",
  "PT2H3.2M3S",
  "PT2H3,2M3S",
  "PT2H3.2M0.3S",
  "PT2H3,2M0,3S",
  "PT.1H",
  "PT,1H",
  "PT.1M",
  "PT,1M",
  "PT.1S",
  "PT,1S",
  "",
  "P1M2M",
];
  for (const input of tests) {
  try { const got = Temporal.Duration.from(input); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Duration_from_argument_string_is_infinity(): string {
  const out: string[] = [];
  const inf = "9".repeat(1000);
  try { const got = Temporal.Duration.from(`P${inf}Y`); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.from(`P${inf}M`); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.from(`P${inf}W`); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.from(`P${inf}D`); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.from(`PT${inf}H`); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.from(`PT${inf}M`); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = Temporal.Duration.from(`PT${inf}S`); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_from_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const resultHours = Temporal.Duration.from("-PT24.567890123H");
  out.push(`${resultHours}`);
  const resultMinutes = Temporal.Duration.from("-PT1440.567890123M");
  out.push(`${resultMinutes}`);
  return out.join("\n");
}

export function Temporal_Duration_from_argument_string(): string {
  const out: string[] = [];
  out.push(`${Temporal.Duration.from("P1D")}`);
  out.push(`${Temporal.Duration.from("p1y1m1dt1h1m1s")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1.1S")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1.12S")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1.123S")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1.1234S")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1.12345S")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1.123456S")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1.1234567S")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1.12345678S")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1.123456789S")}`);
  out.push(`${Temporal.Duration.from("P1Y1M1W1DT1H1M1,12S")}`);
  out.push(`${Temporal.Duration.from("P1DT0.5M")}`);
  out.push(`${Temporal.Duration.from("P1DT0,5H")}`);
  out.push(`${Temporal.Duration.from("+P1D")}`);
  out.push(`${Temporal.Duration.from("-P1D")}`);
  out.push(`${Temporal.Duration.from("-P1Y1M1W1DT1H1M1.123456789S")}`);
  out.push(`${Temporal.Duration.from("PT100M")}`);
  return out.join("\n");
}

export function Temporal_Duration_from_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  const result = Temporal.Duration.from(blank);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_from_string_with_skipped_units(): string {
  const out: string[] = [];
  const d1 = Temporal.Duration.from("P3Y4W");
  out.push(`${d1}`);
  const d2 = Temporal.Duration.from("P3Y4D");
  out.push(`${d2}`);
  const d3 = Temporal.Duration.from("P3M4D");
  out.push(`${d3}`);
  const d4 = Temporal.Duration.from("PT3H4.123456789S");
  out.push(`${d4}`);
  return out.join("\n");
}

export function Temporal_Duration_infinity_throws_rangeerror_1(): void {
  const got = new Temporal.Duration(toI64(Infinity));
}

export function Temporal_Duration_infinity_throws_rangeerror_2(): void {
  const got = new Temporal.Duration(0, toI64(Infinity));
}

export function Temporal_Duration_infinity_throws_rangeerror_3(): void {
  const got = new Temporal.Duration(0, 0, toI64(Infinity));
}

export function Temporal_Duration_infinity_throws_rangeerror_4(): void {
  const got = new Temporal.Duration(0, 0, 0, toI64(Infinity));
}

export function Temporal_Duration_infinity_throws_rangeerror_5(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_Duration_infinity_throws_rangeerror_6(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_Duration_infinity_throws_rangeerror_7(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_Duration_infinity_throws_rangeerror_8(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_Duration_infinity_throws_rangeerror_9(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_Duration_infinity_throws_rangeerror_10(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, toI64(Infinity));
}

export function Temporal_Duration_large_number_1(): void {
  const got = new Temporal.Duration(toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_2(): void {
  const got = new Temporal.Duration(0, toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_3(): void {
  const got = new Temporal.Duration(0, 0, toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_4(): void {
  const got = new Temporal.Duration(0, 0, 0, toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_5(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_6(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_7(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_8(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_9(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_10(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, toI64(Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_11(): void {
  const got = new Temporal.Duration(toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_12(): void {
  const got = new Temporal.Duration(0, toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_13(): void {
  const got = new Temporal.Duration(0, 0, toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_14(): void {
  const got = new Temporal.Duration(0, 0, 0, toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_15(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_16(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_17(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_18(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_19(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_large_number_20(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, toI64(-Number.MAX_VALUE));
}

export function Temporal_Duration_lower_limit(): string {
  const out: string[] = [];
  out.push(`${new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 0)}`);
  return out.join("\n");
}

export function Temporal_Duration_max_1(): string {
  const max = new Temporal.Duration(4294967295, 4294967295, 4294967295, 104249991374, 7, 36, 31, 999, 999, 999);
  return `${max}`;
}

export function Temporal_Duration_max_2(): string {
  const min = new Temporal.Duration(-4294967295, -4294967295, -4294967295, -104249991374, -7, -36, -31, -999, -999, -999);
  return `${min}`;
}

export function Temporal_Duration_mixed(): string {
  const out: string[] = [];
  try { const got = new Temporal.Duration(-1, 1, 1, 1, 1, 1, 1, 1, 1, 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(1, -1, 1, 1, 1, 1, 1, 1, 1, 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(1, 1, -1, 1, 1, 1, 1, 1, 1, 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(1, 1, 1, -1, 1, 1, 1, 1, 1, 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(1, 1, 1, 1, -1, 1, 1, 1, 1, 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(1, 1, 1, 1, 1, -1, 1, 1, 1, 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(1, 1, 1, 1, 1, 1, -1, 1, 1, 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(1, 1, 1, 1, 1, 1, 1, -1, 1, 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(1, 1, 1, 1, 1, 1, 1, 1, -1, 1); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(1, 1, 1, 1, 1, 1, 1, 1, 1, -1); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_1(): void {
  const got = new Temporal.Duration(toI64(-Infinity));
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_2(): void {
  const got = new Temporal.Duration(0, toI64(-Infinity));
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_3(): void {
  const got = new Temporal.Duration(0, 0, toI64(-Infinity));
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_4(): void {
  const got = new Temporal.Duration(0, 0, 0, toI64(-Infinity));
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_5(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_6(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_7(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_8(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_9(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_Duration_negative_infinity_throws_rangeerror_10(): void {
  const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, toI64(-Infinity));
}

export function Temporal_Duration_out_of_range(): string {
  const out: string[] = [];
  try { const got = new Temporal.Duration(4294967296); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(-4294967296); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 4294967296); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, -4294967296); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 4294967296); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, -4294967296); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 104249991375); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 104249991374, 24); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, -104249991375); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, -104249991374, -24); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 2501999792984); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 2501999792983, 60); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, -2501999792984); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, -2501999792983, -60); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 150119987579017); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 150119987579016, 60); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, -150119987579017); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, -150119987579016, -60); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 9007199254740992); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 9007199254740991, 1000); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 9007199254740991, 999, 1000); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 9007199254740991, 999, 999, 1000); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, -9007199254740992); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, -9007199254740991, -1000); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, -9007199254740991, -999, -1000); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, -9007199254740991, -999, -999, -1000); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 8998192055486252, 9007199254740991 , 0, 0); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, -8998192055486252, -9007199254740991, 0, 0); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 9007190247541738, 0, 9007199254740991, 0); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, -9007190247541738, 0, -9007199254740991, 0); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, 9007199245733793, 0, 0, 9007199254740991); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = new Temporal.Duration(0, 0, 0, 0, 0, 0, -9007199245733793, 0, 0, -9007199254740991); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_abs_basic_1(): string {
  let d1 = new Temporal.Duration();
  return `${d1.abs()}`;
}

export function Temporal_Duration_prototype_abs_basic_2(): string {
  let d2 = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  return `${d2.abs()}`;
}

export function Temporal_Duration_prototype_abs_basic_4(): string {
  let d4 = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  return `${d4.abs()}`;
}

export function Temporal_Duration_prototype_abs_basic_5(): string {
  let d5 = new Temporal.Duration(1, 0, 3, 0, 5, 0, 7, 0, 9, 0);
  return `${d5.abs()}`;
}

export function Temporal_Duration_prototype_abs_basic_6(): string {
  let d6 = new Temporal.Duration(0, 2, 0, 4, 0, 6, 0, 8, 0, 10);
  return `${d6.abs()}`;
}

export function Temporal_Duration_prototype_add_argument_invalid_property_1(): void {
  const instance = new Temporal.Duration(0, 0, 0, 1, 2, 3, 4, 987, 654, 321);
  const got = instance.add({});
}

export function Temporal_Duration_prototype_add_argument_mixed_sign(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(0, 0, 0, 1, 2, 3, 4, 987, 654, 321);
  try { const got = instance.add({ hours: 1, minutes: -30 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_add_argument_not_object_4(): void {
  const instance = new Temporal.Duration(0, 0, 0, 1, 2, 3, 4, 987, 654, 321);
  const got = instance.add("");
}

export function Temporal_Duration_prototype_add_argument_string_fractional_units_rounding_mode(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.add("PT1.03125H")}`);
  out.push(`${blank.add("-PT1.03125H")}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_add_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration();
  const resultHours = instance.add("-PT24.567890123H");
  out.push(`${resultHours}`);
  const resultMinutes = instance.add("-PT1440.567890123M");
  out.push(`${resultMinutes}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_add_argument_string(): string {
  const out: string[] = [];
  const duration = Temporal.Duration.from({ days: 1, minutes: 5 });
  const result = duration.add("P2DT5M");
  out.push(`${result}`);
  try { const got = duration.add("2DT5M"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_add_balance_negative_result(): string {
  const out: string[] = [];
  const duration1 = new Temporal.Duration(0, 0, 0, 0, -60);
  const duration2 = new Temporal.Duration(0, 0, 0, -1);
  const result = duration1.add(duration2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_add_balance_negative_time_units(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(0, 0, 0, 0, 1, 1, 1, 1, 1, 1);
  const result1 = duration.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -2));
  out.push(`${result1}`);
  const result2 = duration.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -2));
  out.push(`${result2}`);
  const result3 = duration.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -2));
  out.push(`${result3}`);
  const result4 = duration.add(new Temporal.Duration(0, 0, 0, 0, 0, 0, -2));
  out.push(`${result4}`);
  const result5 = duration.add(new Temporal.Duration(0, 0, 0, 0, 0, -2));
  out.push(`${result5}`);
  const result6 = duration.add(new Temporal.Duration(0, 0, 0, 0, -2));
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_add_basic_1(): string {
  const duration1 = Temporal.Duration.from({ days: 1, minutes: 5 });
  return `${duration1.add({ days: 2, minutes: 5 })}`;
}

export function Temporal_Duration_prototype_add_basic_2(): string {
  const duration1 = Temporal.Duration.from({ days: 1, minutes: 5 });
  return `${duration1.add({ hours: 12, seconds: 30 })}`;
}

export function Temporal_Duration_prototype_add_basic_3(): string {
  return `${Temporal.Duration.from("P3DT10M").add({ days: -2, minutes: -5 })}`;
}

export function Temporal_Duration_prototype_add_basic_4(): string {
  return `${Temporal.Duration.from("P1DT12H5M30S").add({ hours: -12, seconds: -30 })}`;
}

export function Temporal_Duration_prototype_add_basic_5(): string {
  const duration2 = Temporal.Duration.from("P50DT50H50M50.500500500S");
  return `${duration2.add(duration2)}`;
}

export function Temporal_Duration_prototype_add_basic_6(): string {
  const duration3 = Temporal.Duration.from({ hours: -1, seconds: -60 });
  return `${duration3.add({ minutes: 122 })}`;
}

export function Temporal_Duration_prototype_add_basic_7(): string {
  const duration4 = Temporal.Duration.from({ hours: -1, seconds: -3721 });
  return `${duration4.add({ minutes: 61, nanoseconds: 3722000000001 })}`;
}

export function Temporal_Duration_prototype_add_blank_duration(): string {
  const out: string[] = [];
  const blank1 = new Temporal.Duration();
  const blank2 = new Temporal.Duration();
  const result = blank1.add(blank2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_add_no_calendar_units(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  const withYears = new Temporal.Duration(1);
  try { const got = withYears.add(blank); out.push("no"); } catch (e) { out.push("thrown"); }
  const withMonths = new Temporal.Duration(0, 1);
  try { const got = withMonths.add(blank); out.push("no"); } catch (e) { out.push("thrown"); }
  const withWeeks = new Temporal.Duration(0, 0, 1);
  try { const got = withWeeks.add(blank); out.push("no"); } catch (e) { out.push("thrown"); }
  const ok = new Temporal.Duration(0, 0, 0, 1);
  try { const got = ok.add(withYears); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.add(withMonths); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.add(withWeeks); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.add({ years: 1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.add({ months: 1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.add({ weeks: 1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.add('P1Y'); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.add('P1M'); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.add('P1W'); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_add_precision_exact_mathematical_values(): string {
  const out: string[] = [];
  let duration1 = Temporal.Duration.from({microseconds: Number.MAX_SAFE_INTEGER + 1, nanoseconds: 0});
  let duration2 = Temporal.Duration.from({microseconds: 1, nanoseconds: 1000});
  out.push(`${duration1.add(duration2)}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_add_result_out_of_range_2(): string {
  const out: string[] = [];
  const duration = Temporal.Duration.from({days: 104249991374});
  try { const got = duration.add(duration); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_blank_basic(): string {
  const out: string[] = [];
  out.push(`${Temporal.Duration.from("P3DT1H").blank}`);
  out.push(`${Temporal.Duration.from("-PT2H20M30S").blank}`);
  out.push(`${Temporal.Duration.from("PT0S").blank}`);
  const zero = Temporal.Duration.from({
  years: 0,
  months: 0,
  weeks: 0,
  days: 0,
  hours: 0,
  minutes: 0,
  seconds: 0,
  milliseconds: 0,
  microseconds: 0,
  nanoseconds: 0
});
  out.push(`${zero.blank}`);
  out.push(`${new Temporal.Duration().blank}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_days_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.days}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.days}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_days_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.days}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_hours_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.hours}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.hours}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_hours_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.hours}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_microseconds_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.microseconds}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.microseconds}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_microseconds_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.microseconds}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_milliseconds_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.milliseconds}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.milliseconds}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_milliseconds_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.milliseconds}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_minutes_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.minutes}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.minutes}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_minutes_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.minutes}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_months_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.months}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.months}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_months_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.months}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_nanoseconds_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.nanoseconds}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_nanoseconds_nanoseconds(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.nanoseconds}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.nanoseconds}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_negated_basic_1(): string {
  let d1 = new Temporal.Duration();
  return `${d1.negated()}`;
}

export function Temporal_Duration_prototype_negated_basic_2(): string {
  let d2 = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  return `${d2.negated()}`;
}

export function Temporal_Duration_prototype_negated_basic_4(): string {
  let d4 = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  return `${d4.negated()}`;
}

export function Temporal_Duration_prototype_negated_basic_6(): string {
  let d6 = new Temporal.Duration(1, 0, 3, 0, 5, 0, 7, 0, 9, 0);
  return `${d6.negated()}`;
}

export function Temporal_Duration_prototype_negated_basic_7(): string {
  let d7 = new Temporal.Duration(-1, 0, -3, 0, -5, 0, -7, 0, -9, 0);
  return `${d7.negated()}`;
}

export function Temporal_Duration_prototype_negated_basic_8(): string {
  let d8 = new Temporal.Duration(0, -2, 0, -4, 0, -6, 0, -8, 0, -10);
  return `${d8.negated()}`;
}

export function Temporal_Duration_prototype_round_balance_negative_result(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(0, 0, 0, 0, -60);
  const result = duration.round({ largestUnit: "days" });
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_balance_subseconds(): string {
  const out: string[] = [];
  const pos = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 999, 999999, 999999999);
  out.push(`${pos.round({ largestUnit: "seconds" })}`);
  const neg = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -999, -999999, -999999999);
  out.push(`${neg.round({ largestUnit: "seconds" })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_balances_days_up_to_both_years_and_months(): string {
  const out: string[] = [];
  const twoYears = new Temporal.Duration(0, 11, 0, 396, 0, 0, 0, 0, 0, 0);
  out.push(`${twoYears.round({
    largestUnit: "years",
    relativeTo: new Temporal.PlainDate(2017, 1, 1)
})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_balances_up_to_next_unit_after_rounding(): string {
  const out: string[] = [];
  const almostWeek = new Temporal.Duration(0, 0, 0, 6, 20, 0, 0, 0, 0, 0);
  out.push(`${almostWeek.round({
    largestUnit: "weeks",
    smallestUnit: "days",
    relativeTo: new Temporal.PlainDate(2020, 1, 1)
})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_balances_up_to_weeks(): string {
  const out: string[] = [];
  const oneMonthOneDay = new Temporal.Duration(0, 1, 0, 1, 0, 0, 0, 0, 0, 0);
  const oneYearOneMonthOneDay = new Temporal.Duration(1, 1, 0, 1, 0, 0, 0, 0, 0, 0);
  const severalWeeksInDays = new Temporal.Duration(0, 0, 0, 29, 0, 0, 0, 0, 0, 0);
  const relativeTo = new Temporal.PlainDate(2024, 1, 1);
  try { const got = oneMonthOneDay.round({
        relativeTo,
        smallestUnit: 'weeks',
        roundingIncrement: 99,
        roundingMode: 'ceil'
}); out.push("no"); } catch (e) { out.push("thrown"); }
  out.push(`${oneMonthOneDay.round({
    relativeTo,
    largestUnit: 'weeks',
    smallestUnit: 'weeks',
    roundingIncrement: 99,
    roundingMode: 'ceil'
})}`);
  out.push(`${oneMonthOneDay.round({
    relativeTo,
    largestUnit: 'weeks',
    smallestUnit: 'weeks',
    roundingIncrement: 6,
    roundingMode: 'ceil'
})}`);
  out.push(`${oneYearOneMonthOneDay.round({
    relativeTo,
    largestUnit: 'weeks',
    smallestUnit: 'weeks',
    roundingIncrement: 99,
    roundingMode: 'ceil'
})}`);
  out.push(`${oneYearOneMonthOneDay.round({
    relativeTo,
    largestUnit: 'weeks',
    smallestUnit: 'weeks',
    roundingIncrement: 57,
    roundingMode: 'ceil'
})}`);
  out.push(`${severalWeeksInDays.round({
    relativeTo,
    largestUnit: 'weeks',
    smallestUnit: 'weeks',
    roundingIncrement: 5,
    roundingMode: 'ceil'
})}`);
  out.push(`${severalWeeksInDays.round({
    relativeTo,
    largestUnit: 'weeks',
    smallestUnit: 'weeks',
    roundingIncrement: 8,
    roundingMode: 'ceil'
})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_bubble_time_unit(): string {
  const out: string[] = [];
  const relativeTo = new Temporal.PlainDate(2025, 6, 14);
  {
  const duration = new Temporal.Duration(0, 0, 0, 0,  14);
  const result = duration.round({
    relativeTo,
    smallestUnit: "hours",
    roundingIncrement: 12,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, 0,  1415);
  const result = duration.round({
    relativeTo,
    smallestUnit: "minutes",
    roundingIncrement: 30,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, 0, 0,  86375);
  const result = duration.round({
    relativeTo,
    smallestUnit: "seconds",
    roundingIncrement: 30,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0,  86399_650);
  const result = duration.round({
    relativeTo,
    smallestUnit: "milliseconds",
    roundingIncrement: 500,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0,  86399_999_650);
  const result = duration.round({
    relativeTo,
    smallestUnit: "microseconds",
    roundingIncrement: 500,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0,  86399_999_999_650);
  const result = duration.round({
    relativeTo,
    smallestUnit: "nanoseconds",
    roundingIncrement: 500,
    roundingMode: "ceil"
  });
  out.push(`${result}`);
}
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_calendar_possibly_required_1(): void {
  const duration1 = new Temporal.Duration(1);
  const pd = new Temporal.PlainDate(2021, 12, 15);
  duration1.round({ relativeTo: pd });
}

export function Temporal_Duration_prototype_round_calendar_possibly_required_6(): void {
  const duration2 = new Temporal.Duration(0, 12);
  const pd = new Temporal.PlainDate(2021, 12, 15);
  duration2.round({ relativeTo: pd });
}

export function Temporal_Duration_prototype_round_calendar_possibly_required_11(): void {
  const duration3 = new Temporal.Duration(0, 0, 5);
  const pd = new Temporal.PlainDate(2021, 12, 15);
  duration3.round({ relativeTo: pd });
}

export function Temporal_Duration_prototype_round_calendar_possibly_required_16(): void {
  const duration4 = new Temporal.Duration(0, 0, 0, 42);
  const pd = new Temporal.PlainDate(2021, 12, 15);
  duration4.round({ relativeTo: pd });
}

export function Temporal_Duration_prototype_round_days_24_hours(): string {
  const out: string[] = [];
  const hours25 = new Temporal.Duration(0, 0, 0, 0, 25, 0, 0, 0, 0, 0);
  out.push(`${hours25.round({ largestUnit: "days" })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_does_not_balance_up_to_weeks_if_largest_unit_is_larger_than_weeks(): string {
  const out: string[] = [];
  const monthAlmostWeek = new Temporal.Duration(0, 1, 0, 6, 20, 0, 0, 0, 0, 0);
  out.push(`${monthAlmostWeek.round({
    smallestUnit: "days",
    relativeTo: new Temporal.PlainDate(2020, 1, 1)
})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_durations_do_not_balance_beyond_largest_unit(): string {
  const out: string[] = [];
  const fortyDays = new Temporal.Duration(0, 0, 0, 40, 0, 0, 0, 0, 0, 0);
  const one85Minutes = new Temporal.Duration(0, 0, 0, 0, 185, 0, 0, 0, 0, 0);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  out.push(`${fortyDays.round({
    smallestUnit: "seconds",
    relativeTo
})}`);
  out.push(`${one85Minutes.round({
    smallestUnit: "seconds",
})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_end_of_month_round_up(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(0, 11);
  const relativeTo = new Temporal.PlainDate(2023, 5, 31);
  const result = instance.round({ relativeTo, smallestUnit: "months", roundingMode: "ceil" });
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_half_expand_is_default(): string {
  const out: string[] = [];
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  out.push(`${d.round({
    smallestUnit: "years",
    relativeTo
})}`);
  out.push(`${d.negated().round({
    smallestUnit: "years",
    relativeTo
})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_invalid_increments(): string {
  const out: string[] = [];
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = Temporal.PlainDate.from("2020-01-01");
  try { const got = d.round({
  relativeTo,
  smallestUnit: "hours",
  roundingIncrement: 11
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "minutes",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "seconds",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "milliseconds",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "microseconds",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "nanoseconds",
  roundingIncrement: 29
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "hours",
  roundingIncrement: 24
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "minutes",
  roundingIncrement: 60
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "seconds",
  roundingIncrement: 60
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "milliseconds",
  roundingIncrement: 1000
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "microseconds",
  roundingIncrement: 1000
}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({
  relativeTo,
  smallestUnit: "nanoseconds",
  roundingIncrement: 1000
}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_largestunit_invalid_string(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(0, 0, 0, 0, 12, 34, 56, 123, 987, 500);
  try { const got = duration.round({ largestUnit: "microsecond" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_largestunit_smallestunit_default(): string {
  const out: string[] = [];
  const relativeTo = Temporal.PlainDate.from("2020-01-01");
  const almostYear = Temporal.Duration.from({ days: 364 });
  out.push(`${almostYear.round({ smallestUnit: "years", relativeTo })}`);
  const almostMonth = Temporal.Duration.from({ days: 27 });
  out.push(`${almostMonth.round({ smallestUnit: "months", relativeTo })}`);
  const almostWeek = Temporal.Duration.from({ days: 6 });
  out.push(`${almostWeek.round({ smallestUnit: "weeks", relativeTo })}`);
  const almostDay = Temporal.Duration.from({ seconds: 86399 });
  out.push(`${almostDay.round({ smallestUnit: "days" })}`);
  const almostHour = Temporal.Duration.from({ seconds: 3599 });
  out.push(`${almostHour.round({ smallestUnit: "hours" })}`);
  const almostMinute = Temporal.Duration.from({ seconds: 59 });
  out.push(`${almostMinute.round({ smallestUnit: "minutes" })}`);
  const almostSecond = Temporal.Duration.from({ nanoseconds: 999999999 });
  out.push(`${almostSecond.round({ smallestUnit: "seconds" })}`);
  const almostMillisecond = Temporal.Duration.from({ nanoseconds: 999999 });
  out.push(`${almostMillisecond.round({ smallestUnit: "milliseconds" })}`);
  const almostMicrosecond = Temporal.Duration.from({ nanoseconds: 999 });
  out.push(`${almostMicrosecond.round({ smallestUnit: "microseconds" })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_largestunit_undefined_2(): string {
  const duration1 = new Temporal.Duration(0, 0, 0, 0, 1, 120, 1, 123, 456, 789);
  const implicit1 = duration1.round({ smallestUnit: "nanosecond" });
  return `${implicit1}`;
}

export function Temporal_Duration_prototype_round_largestunit_undefined_4(): string {
  const duration2 = new Temporal.Duration(0, 0, 0, 0, 0, 120, 1, 123, 456, 789);
  const implicit2 = duration2.round({ smallestUnit: "nanosecond" });
  return `${implicit2}`;
}

export function Temporal_Duration_prototype_round_out_of_range_when_converting_from_normalized_duration(): string {
  const out: string[] = [];
  const ms = new Temporal.Duration(0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER,  488, 0, 0);
  try { const got = ms.round({
  largestUnit: "nanoseconds",
  roundingIncrement: 1,
}); out.push("no"); } catch (e) { out.push("thrown"); }
  const us = new Temporal.Duration(0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER, 0,  475_712, 0);
  try { const got = ms.round({
  largestUnit: "nanoseconds",
  roundingIncrement: 1,
}); out.push("no"); } catch (e) { out.push("thrown"); }
  const ns = new Temporal.Duration(0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER, 0, 0,  463_129_088);
  try { const got = ns.round({
  largestUnit: "nanoseconds",
  roundingIncrement: 1,
}); out.push("no"); } catch (e) { out.push("thrown"); }
  const msMin = new Temporal.Duration(0, 0, 0, 0, 0, 0,  -Number.MAX_SAFE_INTEGER,  -487, 0, 0);
  try { const got = msMin.round({
  largestUnit: "nanoseconds",
  roundingIncrement: 1,
}); out.push("no"); } catch (e) { out.push("thrown"); }
  const usMin = new Temporal.Duration(0, 0, 0, 0, 0, 0,  -Number.MAX_SAFE_INTEGER, 0,  -475_711, 0);
  try { const got = usMin.round({
  largestUnit: "nanoseconds",
  roundingIncrement: 1,
}); out.push("no"); } catch (e) { out.push("thrown"); }
  const nsMin = new Temporal.Duration(0, 0, 0, 0, 0, 0,  -Number.MAX_SAFE_INTEGER, 0, 0,  -463_129_088);
  try { const got = nsMin.round({
  largestUnit: "nanoseconds",
  roundingIncrement: 1,
}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_precision_exact_in_round_duration(): string {
  const out: string[] = [];
  {
  let duration = Temporal.Duration.from({
    hours: 100_000,
    nanoseconds: 5,
  });

  let rounded = duration.round({smallestUnit: "hours", roundingMode: "ceil"});

  out.push(`${rounded}`);
}
  {
  let duration = Temporal.Duration.from({
    days: 1000,
    nanoseconds: 5,
  });

  let rounded = duration.round({smallestUnit: "days", roundingMode: "ceil"});

  out.push(`${rounded}`);
}
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_balances_down_differently_depending_on_relative_date(): string {
  const out: string[] = [];
  const oneYear = new Temporal.Duration(1, 0, 0, 0, 0, 0, 0, 0, 0, 0);
  out.push(`${oneYear.round({
    largestUnit: "days",
    relativeTo: new Temporal.PlainDate(2019, 1, 1)
})}`);
  out.push(`${oneYear.round({
    largestUnit: "days",
    relativeTo: new Temporal.PlainDate(2019, 7, 1)
})}`);
  const minusYear = new Temporal.Duration(-1, 0, 0, 0, 0, 0, 0, 0, 0, 0);
  out.push(`${minusYear.round({
    largestUnit: "days",
    relativeTo: new Temporal.PlainDate(2020, 1, 1)
})}`);
  out.push(`${minusYear.round({
    largestUnit: "days",
    relativeTo: new Temporal.PlainDate(2020, 7, 1)
})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_balances_up_differently_depending_on_relative_date(): string {
  const out: string[] = [];
  const fortyDays = new Temporal.Duration(0, 0, 0, 40, 0, 0, 0, 0, 0, 0);
  out.push(`${fortyDays.round({
    largestUnit: "years",
    relativeTo: new Temporal.PlainDate(2020, 1, 1)
})}`);
  out.push(`${fortyDays.round({
    largestUnit: "years",
    relativeTo: new Temporal.PlainDate(2020, 2, 1)
})}`);
  out.push(`${fortyDays.round({
    largestUnit: "years",
    relativeTo: new Temporal.PlainDate(2020, 3, 1)
})}`);
  out.push(`${fortyDays.round({
    largestUnit: "years",
    relativeTo: new Temporal.PlainDate(2020, 4, 1)
})}`);
  const minusForty = new Temporal.Duration(0, 0, 0, -40, 0, 0, 0, 0, 0, 0);
  out.push(`${minusForty.round({
    largestUnit: "years",
    relativeTo: new Temporal.PlainDate(2020, 1, 1)
})}`);
  out.push(`${minusForty.round({
    largestUnit: "years",
    relativeTo: new Temporal.PlainDate(2020, 2, 1)
})}`);
  out.push(`${minusForty.round({
    largestUnit: "years",
    relativeTo: new Temporal.PlainDate(2020, 3, 1)
})}`);
  out.push(`${minusForty.round({
    largestUnit: "years",
    relativeTo: new Temporal.PlainDate(2020, 4, 1)
})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_casts_relative_date_to_plain_date(): string {
  const out: string[] = [];
  const hours25 = new Temporal.Duration(0, 0, 0, 0, 25, 0, 0, 0, 0, 0);
  out.push(`${hours25.round({ largestUnit: "days",
                                               relativeTo: "2019-11-02"
                                             })}`);
  out.push(`${hours25.round({ largestUnit: "days",
                                               relativeTo: {
                                                   year: 2019,
                                                   month: 11,
                                                   day: 2
                                               }})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_date_limits_1(): string {
  const instance = new Temporal.Duration(0);
  let relativeTo = '-271821-04-19';
  const result1 = instance.round({ largestUnit: "years", relativeTo });
  return `${result1}`;
}

export function Temporal_Duration_prototype_round_relativeto_date_limits_2(): string {
  const instance = new Temporal.Duration(0);
  let relativeTo = '-271821-04-19';
  relativeTo = "-271821-04-20T00:00+00:00[UTC]";
  const result2 = instance.round({ largestUnit: "years", relativeTo });
  return `${result2}`;
}

export function Temporal_Duration_prototype_round_relativeto_date_limits_3(): string {
  const instance = new Temporal.Duration(0);
  let relativeTo = '-271821-04-19';
  relativeTo = "-271821-04-20T00:00+00:00[UTC]";
  relativeTo = "+275760-09-13";
  const result3 = instance.round({ largestUnit: "years", relativeTo });
  return `${result3}`;
}

export function Temporal_Duration_prototype_round_relativeto_date_limits_4(): string {
  const instance = new Temporal.Duration(0);
  let relativeTo = '-271821-04-19';
  relativeTo = "-271821-04-20T00:00+00:00[UTC]";
  relativeTo = "+275760-09-13";
  relativeTo = "+275760-09-12T23:59:60+00:00[UTC]";
  const result4 = instance.round({ largestUnit: "years", relativeTo });
  return `${result4}`;
}

export function Temporal_Duration_prototype_round_relativeto_days_24_hours_relative_to_plain_date(): string {
  const out: string[] = [];
  const hours25 = new Temporal.Duration(0, 0, 0, 0, 25, 0, 0, 0, 0, 0);
  const relativeTo = new Temporal.PlainDate(2017, 1, 1);
  out.push(`${hours25.round({ largestUnit: "days", relativeTo })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_duration_out_of_range_added_to_relative_date(): string {
  const out: string[] = [];
  const relativeTo = new Temporal.PlainDate(2000, 1, 1);
  {
  const instance = new Temporal.Duration(0, 0, 0,  500_000_000);
  try { const got = instance.round({relativeTo, smallestUnit: "years"}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = instance.round({relativeTo, smallestUnit: "months"}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = instance.round({relativeTo, smallestUnit: "weeks"}); out.push("no"); } catch (e) { out.push("thrown"); }

  const negInstance = new Temporal.Duration(0, 0, 0,  -500_000_000);
  try { const got = negInstance.round({relativeTo, smallestUnit: "years"}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = negInstance.round({relativeTo, smallestUnit: "months"}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = negInstance.round({relativeTo, smallestUnit: "weeks"}); out.push("no"); } catch (e) { out.push("thrown"); }
}
  {
  const instance = new Temporal.Duration(0, 0,  1,  toI64(Math.trunc((2 ** 53) / 86_400)));
  try { const got = instance.round({relativeTo, largestUnit: "days"}); out.push("no"); } catch (e) { out.push("thrown"); }

  const negInstance = new Temporal.Duration(0, 0,  -1,  toI64(-Math.trunc((2 ** 53) / 86_400)));
  try { const got = instance.round({relativeTo, largestUnit: "days"}); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_leap_second_1(): string {
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  let relativeTo = "2016-12-31T23:59:60";
  const result1 = instance.round({ largestUnit: "years", relativeTo });
  return `${result1}`;
}

export function Temporal_Duration_prototype_round_relativeto_leap_second_2(): string {
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  let relativeTo = "2016-12-31T23:59:60";
  relativeTo = "2016-12-31T23:59:60+00:00[UTC]";
  const result2 = instance.round({ largestUnit: "years", relativeTo });
  return `${result2}`;
}

export function Temporal_Duration_prototype_round_relativeto_not_required_to_round_non_calendar_units(): string {
  const out: string[] = [];
  const d2 = new Temporal.Duration(0, 0, 0, 5, 5, 5, 5, 5, 5, 5);
  out.push(`${d2.round("days")}`);
  out.push(`${d2.round("hours")}`);
  out.push(`${d2.round("minutes")}`);
  out.push(`${d2.round("seconds")}`);
  out.push(`${d2.round("milliseconds")}`);
  out.push(`${d2.round("microseconds")}`);
  out.push(`${d2.round("nanoseconds")}`);
  out.push(`${d2.round({ smallestUnit: "days" })}`);
  out.push(`${d2.round({ smallestUnit: "hours" })}`);
  out.push(`${d2.round({ smallestUnit: "minutes" })}`);
  out.push(`${d2.round({ smallestUnit: "seconds" })}`);
  out.push(`${d2.round({ smallestUnit: "milliseconds" })}`);
  out.push(`${d2.round({ smallestUnit: "microseconds" })}`);
  out.push(`${d2.round({ smallestUnit: "nanoseconds" })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_plaindate_large_time_component_out_of_range(): string {
  const out: string[] = [];
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  [Number.MIN_SAFE_INTEGER, Number.MAX_SAFE_INTEGER].forEach((seconds) => {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, seconds);
  try { const got = d.round({ smallestUnit: "year", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ smallestUnit: "month", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ smallestUnit: "week", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_propertybag_no_time_units(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  let relativeTo = { year: 2000, month: 1, day: 1 };
  const result = instance.round({ largestUnit: "years", relativeTo });
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_required_for_rounding_durations_with_calendar_units(): string {
  const out: string[] = [];
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  try { const got = d.round({ largestUnit: "years" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ largestUnit: "months" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ largestUnit: "weeks" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ largestUnit: "days" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ largestUnit: "hours" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ largestUnit: "minutes" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ largestUnit: "seconds" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ largestUnit: "milliseconds" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ largestUnit: "microseconds" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.round({ largestUnit: "nanoseconds" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_required_to_round_calendar_units(): string {
  const out: string[] = [];
  const d2 = new Temporal.Duration(0, 0, 0, 5, 5, 5, 5, 5, 5, 5);
  try { const got = d2.round("years"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.round("months"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.round("weeks"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.round({ smallestUnit: "years" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.round({ smallestUnit: "months" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.round({ smallestUnit: "weeks" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_rounding_date(): string {
  const out: string[] = [];
  const days = new Temporal.Duration(0, 0, 0, 45, 0, 0, 0, 0, 0, 0);
  const yearAndHalf = new Temporal.Duration(0, 0, 0, 547, 12, 0, 0, 0, 0, 0);
  out.push(`${days.round({
    relativeTo: new Temporal.PlainDate(2019, 1, 1),
    smallestUnit: "months"})}`);
  out.push(`${days.negated().round({
    relativeTo: new Temporal.PlainDate(2019, 2, 15),
    smallestUnit: "months"})}`);
  out.push(`${yearAndHalf.round({
    relativeTo: new Temporal.PlainDate(2018, 1, 1),
    smallestUnit: "years"})}`);
  out.push(`${yearAndHalf.round({
    relativeTo: new Temporal.PlainDate(2018, 7, 1),
    smallestUnit: "years"})}`);
  out.push(`${yearAndHalf.round({
    relativeTo: new Temporal.PlainDate(2019, 1, 1),
    smallestUnit: "years"})}`);
  out.push(`${yearAndHalf.round({
    relativeTo: new Temporal.PlainDate(2020, 1, 1),
    smallestUnit: "years"})}`);
  out.push(`${yearAndHalf.round({
    relativeTo: new Temporal.PlainDate(2020, 7, 1),
    smallestUnit: "years"})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_rounding_near_minimum_date(): string {
  const out: string[] = [];
  const relativeTo = new Temporal.PlainDate(-271821, 5, 19);
  const duration = new Temporal.Duration(0, 0, 0, 0, -23);
  const result = duration.round({
  largestUnit: "year",
  smallestUnit: "day",
  roundingMode: "expand",
  relativeTo,
});
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_string_limits(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(0, 0, 0, 0, 0,  5);
  const blankInstance = new Temporal.Duration();
  const validStrings = [
  "-271821-04-20T00:00Z[UTC]",
  "+275760-09-13",
  "+275760-09-13T23:00",
];
  for (const relativeTo of validStrings) {
  instance.round({ smallestUnit: "minutes", relativeTo });
  blankInstance.round({ smallestUnit: "minutes", relativeTo });
}
  const validStringsThatFailAfterEarlyReturn = [
  "+275760-09-13T00:00Z[UTC]",
  "+275760-09-13T01:00+01:00[+01:00]",
  "+275760-09-13T23:59+23:59[+23:59]",
  "-271821-04-19",
  "-271821-04-19T01:00",
];
  for (const relativeTo of validStringsThatFailAfterEarlyReturn) {
  blankInstance.round({ smallestUnit: "minutes", relativeTo });
  try { const got = instance.round({ smallestUnit: "minutes", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
}
  const invalidStrings = [
  "-271821-04-19T23:00-01:00[-01:00]",
  "-271821-04-19T00:01-23:59[-23:59]",
  "-271821-04-19T23:59:59.999999999Z[UTC]",
  "-271821-04-19T23:00-00:59[-00:59]",
  "-271821-04-19T00:00:00-23:59[-23:59]",
  "+275760-09-13T00:00:00.000000001Z[UTC]",
  "+275760-09-13T01:00+00:59[+00:59]",
  "+275760-09-14T00:00+23:59[+23:59]",
  "-271821-04-18",
  "-271821-04-18T23:00",
  "+275760-09-14",
  "+275760-09-14T01:00",
];
  for (const relativeTo of invalidStrings) {
  try { const got = instance.round({ smallestUnit: "minutes", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = blankInstance.round({ smallestUnit: "minutes", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_relativeto_string_wrong_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  const relativeTo = "2000-01-01T00:00+05:30[UTC]";
  try { const got = instance.round({ largestUnit: "years", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
  const instance2 = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  try { const got = instance2.round({
  smallestUnit: "seconds",
  relativeTo: "1971-01-01T00:00+02:00[-00:44]"
}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_result_out_of_range(): string {
  const out: string[] = [];
  const duration = Temporal.Duration.from({
  seconds: Number.MAX_SAFE_INTEGER,
  nanoseconds: 999_999_999,
});
  try { const got = duration.round({smallestUnit: "seconds"}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_round_and_balance_calendar_units_with_increment_disallowed(): string {
  const out: string[] = [];
  const relativeTo = new Temporal.PlainDate(2024, 1, 1);
  const months = Temporal.Duration.from({ months: 9 });
  out.push(`${months.round({
  relativeTo,
  smallestUnit: "months",
  roundingIncrement: 8,
  roundingMode: "ceil",
})}`);
  out.push(`${months.round({
  relativeTo,
  largestUnit: "years",
  smallestUnit: "months",
})}`);
  try { const got = months.round({
  relativeTo,
  largestUnit: "years",
  smallestUnit: "months",
  roundingIncrement: 8,
  roundingMode: "ceil",
}); out.push("no"); } catch (e) { out.push("thrown"); }
  const weeks = Temporal.Duration.from({ weeks: 7 });
  out.push(`${weeks.round({
  relativeTo,
  smallestUnit: "weeks",
  roundingIncrement: 6,
  roundingMode: "ceil",
})}`);
  out.push(`${weeks.round({
  relativeTo,
  largestUnit: "months",
  smallestUnit: "weeks",
})}`);
  try { const got = weeks.round({
  relativeTo,
  largestUnit: "months",
  smallestUnit: "weeks",
  roundingIncrement: 6,
  roundingMode: "ceil",
}); out.push("no"); } catch (e) { out.push("thrown"); }
  const days = Temporal.Duration.from({ days: 31 });
  out.push(`${days.round({
  relativeTo,
  smallestUnit: "days",
  roundingIncrement: 30,
  roundingMode: "ceil",
})}`);
  out.push(`${days.round({
  relativeTo,
  largestUnit: "weeks",
  smallestUnit: "days",
})}`);
  try { const got = days.round({
  relativeTo,
  largestUnit: "weeks",
  smallestUnit: "days",
  roundingIncrement: 30,
  roundingMode: "ceil",
}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_round_cross_unit_boundary(): string {
  const out: string[] = [];
  const relativeTo = new Temporal.PlainDate(2022, 1, 1);
  const roundingMode = "expand";
  {
  const duration = new Temporal.Duration(1, 11, 0, 24);
  const result = duration.round({ smallestUnit: "months", roundingMode, relativeTo });
  out.push(`${result}`);
}
  {
  const duration = new Temporal.Duration(-1, -11, 0, -24);
  const result = duration.round({ smallestUnit: "months", roundingMode, relativeTo });
  out.push(`${result}`);
}
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, 1, 59, 59, 900);
  const result = duration.round({ smallestUnit: "seconds", roundingMode });
  out.push(`${result}`);
}
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, -1, -59, -59, -900);
  const result = duration.round({ smallestUnit: "seconds", roundingMode });
  out.push(`${result}`);
}
  {
  const duration = new Temporal.Duration(0, 11, 0, 24);
  const result = duration.round({ smallestUnit: "months", roundingMode, relativeTo });
  out.push(`${result}`);
}
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_round_negative_result(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(0, 0, 0, 0, -60);
  const result = duration.round({ smallestUnit: "days" });
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_rounding_increment_relativeto_1(): string {
  return `${new Temporal.Duration(0, 1, 0, 30).round({
  smallestUnit: "months",
  roundingIncrement: 2,
  relativeTo: new Temporal.PlainDate(1970, 3, 1)
})}`;
}

export function Temporal_Duration_prototype_round_rounding_increment_relativeto_2(): string {
  return `${new Temporal.Duration(0, 1, 0, 30).round({
  smallestUnit: "months",
  roundingIncrement: 2,
  relativeTo: new Temporal.PlainDate(1970, 7, 31)
})}`;
}

export function Temporal_Duration_prototype_round_rounding_window(): string {
  const out: string[] = [];
  let d = new Temporal.Duration(1, 0, 0, 0, 1);
  let relativeTo = new Temporal.PlainDate(2020, 2, 29);
  out.push(`${d.round({ smallestUnit: 'years', relativeTo })}`);
  d = new Temporal.Duration(0, 1, 0, 0, 10);
  relativeTo = new Temporal.PlainDate(2020, 1, 31);
  out.push(`${d.round({ smallestUnit: 'months', roundingMode: 'expand', relativeTo })}`);
  d = new Temporal.Duration(2345, 0, 0, 0, 12);
  relativeTo = new Temporal.PlainDate(2020, 2, 29)
  out.push(`${d.round({ smallestUnit: 'years', roundingMode: 'expand', relativeTo })}`);
  d = new Temporal.Duration(1);
  relativeTo = new Temporal.PlainDate(2020, 2, 29)
  out.push(`${d.round({ smallestUnit: 'months', relativeTo })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_roundingincrement_undefined_2(): string {
  const duration = new Temporal.Duration(0, 0, 0, 4, 12, 34, 56, 987, 654, 321);
  const implicit = duration.round({ smallestUnit: 'second' });
  return `${implicit}`;
}

export function Temporal_Duration_prototype_round_roundingmode_undefined_2(): string {
  const duration = new Temporal.Duration(0, 0, 0, 0, 12, 34, 56, 123, 987, 500);
  const implicit1 = duration.round({ smallestUnit: "microsecond" });
  return `${implicit1}`;
}

export function Temporal_Duration_prototype_round_roundingmode_undefined_4(): string {
  const duration = new Temporal.Duration(0, 0, 0, 0, 12, 34, 56, 123, 987, 500);
  const implicit2 = duration.round({ smallestUnit: "millisecond" });
  return `${implicit2}`;
}

export function Temporal_Duration_prototype_round_roundingmode_undefined_6(): string {
  const duration = new Temporal.Duration(0, 0, 0, 0, 12, 34, 56, 123, 987, 500);
  const implicit3 = duration.round({ smallestUnit: "second" });
  return `${implicit3}`;
}

export function Temporal_Duration_prototype_round_singular_units_1(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  largestUnit: "year",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_2(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  smallestUnit: "year",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_3(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  largestUnit: "month",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_4(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  smallestUnit: "month",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_5(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  largestUnit: "day",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_6(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  smallestUnit: "day",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_7(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  largestUnit: "hour",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_8(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  smallestUnit: "hour",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_9(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  largestUnit: "minute",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_10(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  smallestUnit: "minute",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_11(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  largestUnit: "second",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_12(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  smallestUnit: "second",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_13(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  largestUnit: "millisecond",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_14(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  smallestUnit: "millisecond",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_15(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  largestUnit: "microsecond",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_16(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  smallestUnit: "microsecond",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_singular_units_18(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  smallestUnit: "nanosecond",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_round_smallestunit_undefined_2(): string {
  const duration = new Temporal.Duration(0, 0, 0, 0, 1, 2, 3, 123, 456, 789);
  const implicit1 = duration.round({ largestUnit: "day" });
  return `${implicit1}`;
}

export function Temporal_Duration_prototype_round_succeeds_with_largest_unit_auto(): string {
  const out: string[] = [];
  const hours25 = new Temporal.Duration(0, 0, 0, 0, 25, 0, 0, 0, 0, 0);
  out.push(`${hours25.round({ largestUnit: "auto" })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_throws_on_wrong_offset_for_zoned_date_time_relative_to(): string {
  const out: string[] = [];
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  try { const got = d.round({
  smallestUnit: "seconds",
  relativeTo: "1971-01-01T00:00+02:00[-00:44:30]"
}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_round_year_zero(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  let relativeTo = "-000000-11-04T00:00";
  try { instance.round({ largestUnit: "years", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_seconds_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.seconds}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.seconds}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_seconds_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.seconds}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_sign_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.sign}`);
  const smallInstance = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 1);
  out.push(`${smallInstance.sign}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.sign}`);
  const smallNegInstance = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -1);
  out.push(`${smallNegInstance.sign}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_sign_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.sign}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_argument_invalid_property_1(): void {
  const instance = new Temporal.Duration(0, 0, 0, 1, 2, 3, 4, 987, 654, 321);
  const got = instance.subtract({});
}

export function Temporal_Duration_prototype_subtract_argument_mixed_sign(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(0, 0, 0, 1, 2, 3, 4, 987, 654, 321);
  try { const got = instance.subtract({ hours: 1, minutes: -30 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_argument_not_object_4(): void {
  const instance = new Temporal.Duration(0, 0, 0, 1, 2, 3, 4, 987, 654, 321);
  const got = instance.subtract("");
}

export function Temporal_Duration_prototype_subtract_argument_string_fractional_units_rounding_mode(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.subtract("PT1.03125H")}`);
  out.push(`${blank.subtract("-PT1.03125H")}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_argument_string_negative_fractional_units(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration();
  const resultHours = instance.subtract("-PT24.567890123H");
  out.push(`${resultHours}`);
  const resultMinutes = instance.subtract("-PT1440.567890123M");
  out.push(`${resultMinutes}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_argument_string(): string {
  const out: string[] = [];
  const duration = Temporal.Duration.from({ days: 3, hours: 1, minutes: 10 });
  const result = duration.subtract('P1DT5M');
  out.push(`${result}`);
  try { const got = duration.subtract("2DT5M"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_balance_negative_result(): string {
  const out: string[] = [];
  const duration1 = new Temporal.Duration(0, 0, 0, 0, -60);
  const duration2 = new Temporal.Duration(0, 0, 0, -1);
  const result = duration1.subtract(duration2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_balance_negative_time_units(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(0, 0, 0, 0, 1, 1, 1, 1, 1, 1);
  const result1 = duration.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 2));
  out.push(`${result1}`);
  const result2 = duration.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 2));
  out.push(`${result2}`);
  const result3 = duration.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 2));
  out.push(`${result3}`);
  const result4 = duration.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 0, 2));
  out.push(`${result4}`);
  const result5 = duration.subtract(new Temporal.Duration(0, 0, 0, 0, 0, 2));
  out.push(`${result5}`);
  const result6 = duration.subtract(new Temporal.Duration(0, 0, 0, 0, 2));
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_basic_1(): string {
  const duration = Temporal.Duration.from({ days: 3, hours: 1, minutes: 10 });
  return `${duration.subtract({ days: 1, minutes: 5 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_2(): string {
  const duration = Temporal.Duration.from({ days: 3, hours: 1, minutes: 10 });
  return `${duration.subtract(duration)}`;
}

export function Temporal_Duration_prototype_subtract_basic_3(): string {
  const duration = Temporal.Duration.from({ days: 3, hours: 1, minutes: 10 });
  return `${duration.subtract({ days: 3 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_4(): string {
  const duration = Temporal.Duration.from({ days: 3, hours: 1, minutes: 10 });
  return `${duration.subtract({ minutes: 10 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_5(): string {
  const duration = Temporal.Duration.from({ days: 3, hours: 1, minutes: 10 });
  return `${duration.subtract({ minutes: 15 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_6(): string {
  const duration = Temporal.Duration.from({ days: 3, hours: 1, minutes: 10 });
  return `${duration.subtract({ seconds: 30 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_7(): string {
  return `${Temporal.Duration.from('P2DT1H5M').subtract({ days: -1, minutes: -5 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_8(): string {
  return `${new Temporal.Duration().subtract({ days: -3, hours: -1, minutes: -10 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_9(): string {
  return `${Temporal.Duration.from('PT1H10M').subtract({ days: -3 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_10(): string {
  return `${Temporal.Duration.from('P3DT1H').subtract({ minutes: -10 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_11(): string {
  return `${Temporal.Duration.from('P3DT55M').subtract({ minutes: -15 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_12(): string {
  return `${Temporal.Duration.from('P3DT1H9M30S').subtract({ seconds: -30 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_13(): string {
  const d = Temporal.Duration.from({
  minutes: 100,
  seconds: 100,
  milliseconds: 2000,
  microseconds: 2000,
  nanoseconds: 2000
});
  const less = Temporal.Duration.from({
  minutes: 10,
  seconds: 10,
  milliseconds: 500,
  microseconds: 500,
  nanoseconds: 500
});
  return `${d.subtract(less)}`;
}

export function Temporal_Duration_prototype_subtract_basic_14(): string {
  const tenDays = Temporal.Duration.from('P10D');
  return `${tenDays.subtract({ days: 15 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_15(): string {
  const tenMinutes = Temporal.Duration.from('PT10M');
  return `${tenMinutes.subtract({ minutes: 15 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_16(): string {
  const d1 = Temporal.Duration.from({ hours: 1, seconds: 60 });
  return `${d1.subtract({ minutes: 122 })}`;
}

export function Temporal_Duration_prototype_subtract_basic_17(): string {
  const d2 = Temporal.Duration.from({ hours: 1, seconds: 3721 });
  return `${d2.subtract({ minutes: 61, nanoseconds: 3722000000001 })}`;
}

export function Temporal_Duration_prototype_subtract_blank_duration(): string {
  const out: string[] = [];
  const blank1 = new Temporal.Duration();
  const blank2 = new Temporal.Duration();
  const result = blank1.subtract(blank2);
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_no_calendar_units(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  const withYears = new Temporal.Duration(1);
  try { const got = withYears.subtract(blank); out.push("no"); } catch (e) { out.push("thrown"); }
  const withMonths = new Temporal.Duration(0, 1);
  try { const got = withMonths.subtract(blank); out.push("no"); } catch (e) { out.push("thrown"); }
  const withWeeks = new Temporal.Duration(0, 0, 1);
  try { const got = withWeeks.subtract(blank); out.push("no"); } catch (e) { out.push("thrown"); }
  const ok = new Temporal.Duration(0, 0, 0, 1);
  try { const got = ok.subtract(withYears); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.subtract(withMonths); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.subtract(withWeeks); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.subtract({ years: 1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.subtract({ months: 1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.subtract({ weeks: 1 }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.subtract('P1Y'); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.subtract('P1M'); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = ok.subtract('P1W'); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_precision_exact_mathematical_values(): string {
  const out: string[] = [];
  let duration1 = Temporal.Duration.from({microseconds: Number.MAX_SAFE_INTEGER + 1, nanoseconds: 0});
  let duration2 = Temporal.Duration.from({microseconds: -1, nanoseconds: -1000});
  out.push(`${duration1.subtract(duration2)}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_subtract_result_out_of_range_2(): string {
  const out: string[] = [];
  const duration1 = Temporal.Duration.from({days: 104249991374});
  const duration2 = Temporal.Duration.from({days: -104249991374});
  try { const got = duration1.subtract(duration2); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_toJSON_balance_subseconds(): string {
  const out: string[] = [];
  const pos = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 999, 999999, 999999999);
  out.push(`${pos.toJSON()}`);
  const neg = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -999, -999999, -999999999);
  out.push(`${neg.toJSON()}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toJSON_basic(): string {
  const out: string[] = [];
  let d = new Temporal.Duration();
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1234567890);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1234567890);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1, 2);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1, -2);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 2);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0,-2);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 1234567890);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0,-1234567890);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1, 2, 3);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1, -2, -3);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 3);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, -3);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1, 0, 3);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1, 0, -3);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 2, 3);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, -2, -3);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 1234567890);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, -1234567890);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1, 2, 3, 4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1, -2, -3, -4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 1234567890);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, -1234567890);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, -4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1, 0, 0, 4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1, 0, 0, -4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 2, 0, 4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, -2, 0, -4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 3, 4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, -3, -4);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 5);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, -5);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1, 0, 0, 0, 5);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1, 0, 0, 0, -5);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 2, 0, 0, 5);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, -2, 0, 0, -5);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 6);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, -6);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 5, 6);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, -5, -6);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 3, 0, 0, 6);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, -3, 0, 0, -6);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 4, 0, 6);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, -4, 0, -6);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, -7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 5, 0, 7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, -5, 0, -7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 6, 7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, -6, -7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 5, 6, 7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, -5, -6, -7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1, 0, 0, 0, 5, 6, 7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1, 0, 0, 0, -5, -6, -7);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 8);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -8);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 80);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -80);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 87);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -87);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 876);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -876);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 876543);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -876543);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 9);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -9);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 90);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -90);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 98);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -98);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 900);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -900);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 987);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -987);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 987654);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -987654);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 987654321);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -987654321);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 1);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -1);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 10);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -10);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 12);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -12);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 100);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -100);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 123);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -123);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 123456);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -123456);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 123456789);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -123456789);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, 1234567891);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -1234567891);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 4, 3, 2, 1);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, -4, -3, -2, -1);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 4, 3, 2, 90001);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, -4, -3, -2, -90001);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 4, 3, 2, 90080001);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(0, 0, 0, 0, 0, 0, -4, -3, -2, -90080001);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 1);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -1);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(1234, 2345, 3456, 4567, 5678, 6789, 7890, 890, 901, 123);
  out.push(`${d.toJSON()}`);
  d = new Temporal.Duration(-1234, -2345, -3456, -4567, -5678, -6789, -7890, -890, -901, -123);
  out.push(`${d.toJSON()}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toJSON_large_with_small_units(): string {
  const out: string[] = [];
  out.push(`${new Temporal.Duration(1, 0, 0, 0, 0, 0, 0, 0, 0, 1).toJSON()}`);
  out.push(`${new Temporal.Duration(0, 1, 0, 0, 0, 0, 0, 0, 1).toJSON()}`);
  out.push(`${new Temporal.Duration(0, 0, 1, 0, 0, 0, 0, 1).toJSON()}`);
  out.push(`${new Temporal.Duration(0, 0, 0, 1, 0, 0, 1).toJSON()}`);
  out.push(`${new Temporal.Duration(0, 0, 0, 0, 1, 1).toJSON()}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toJSON_max_value_1() {
  const maxYMW = Math.pow(2, 32) - 1;
  return new Temporal.Duration(toI64(maxYMW)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_2() {
  const maxYMW = Math.pow(2, 32) - 1;
  return new Temporal.Duration(toI64(-maxYMW)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_3() {
  const maxYMW = Math.pow(2, 32) - 1;
  return new Temporal.Duration(0, toI64(maxYMW)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_4() {
  const maxYMW = Math.pow(2, 32) - 1;
  return new Temporal.Duration(0, toI64(-maxYMW)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_5() {
  const maxYMW = Math.pow(2, 32) - 1;
  return new Temporal.Duration(0, 0, toI64(maxYMW)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_6() {
  const maxYMW = Math.pow(2, 32) - 1;
  return new Temporal.Duration(0, 0, toI64(-maxYMW)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_7() {
  const maxDays = Math.floor(Number.MAX_SAFE_INTEGER / 86400);
  return new Temporal.Duration(0, 0, 0, toI64(maxDays)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_8() {
  const maxDays = Math.floor(Number.MAX_SAFE_INTEGER / 86400);
  return new Temporal.Duration(0, 0, 0, toI64(-maxDays)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_9() {
  const maxHours = Math.floor(Number.MAX_SAFE_INTEGER / 3600);
  return new Temporal.Duration(0, 0, 0, 0, toI64(maxHours)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_10() {
  const maxHours = Math.floor(Number.MAX_SAFE_INTEGER / 3600);
  return new Temporal.Duration(0, 0, 0, 0, toI64(-maxHours)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_11() {
  const maxMinutes = Math.floor(Number.MAX_SAFE_INTEGER / 60);
  return new Temporal.Duration(0, 0, 0, 0, 0, toI64(maxMinutes)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_12() {
  const maxMinutes = Math.floor(Number.MAX_SAFE_INTEGER / 60);
  return new Temporal.Duration(0, 0, 0, 0, 0, toI64(-maxMinutes)).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_13() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, maxSecs).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_14() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, -maxSecs).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_15() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, maxSecs).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_16() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -maxSecs).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_17() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0,  maxSecs).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_18() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, -maxSecs).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_19() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, maxSecs).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_20() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0, 0, -maxSecs).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_21() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, maxSecs, 999).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_22() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, -maxSecs, -999).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_23() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, maxSecs, 999, 999).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_24() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, -maxSecs, -999, -999).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_25() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, maxSecs, 999, 999, 999).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_26() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  return new Temporal.Duration(0, 0, 0, 0, 0, 0, -maxSecs, -999, -999, -999).toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_27() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  const balanceMaxSecondsMilliseconds = new Temporal.Duration(
  0, 0, 0, 0, 0, 0, toI64(maxSecs - Math.floor(maxSecs / 1000)), maxSecs, 0, 0);
  return balanceMaxSecondsMilliseconds.toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_28() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  const balanceMinSecondsMilliseconds = new Temporal.Duration(
  0, 0, 0, 0, 0, 0, toI64(-(maxSecs - Math.floor(maxSecs / 1000))), -maxSecs, 0, 0);
  return balanceMinSecondsMilliseconds.toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_29() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  const balanceMaxSecondsMicroseconds = new Temporal.Duration(
  0, 0, 0, 0, 0, 0, toI64(maxSecs - Math.floor(maxSecs / 1000000)), 0, maxSecs, 0);
  return balanceMaxSecondsMicroseconds.toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_30() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  const balanceMinSecondsMicroseconds = new Temporal.Duration(
  0, 0, 0, 0, 0, 0, toI64(-(maxSecs - Math.floor(maxSecs / 1000000))), 0, -maxSecs, 0);
  return balanceMinSecondsMicroseconds.toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_31() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  const balanceMaxSecondsNanoseconds = new Temporal.Duration(
  0, 0, 0, 0, 0, 0, toI64(maxSecs - Math.floor(maxSecs / 1000000000)), 0, 0, maxSecs);
  return balanceMaxSecondsNanoseconds.toJSON();
}

export function Temporal_Duration_prototype_toJSON_max_value_32() {
  const maxSecs = Number.MAX_SAFE_INTEGER;
  const balanceMinSecondsNanoseconds = new Temporal.Duration(
  0, 0, 0, 0, 0, 0, toI64(-(maxSecs - Math.floor(maxSecs / 1000000000))), 0, 0, -maxSecs);
  return balanceMinSecondsNanoseconds.toJSON();
}

export function Temporal_Duration_prototype_toJSON_negative_components(): string {
  const out: string[] = [];
  const d = new Temporal.Duration(-1, -1, -1, -1, -1, -1, -1, -1, -1, -1);
  const expected = "-P1Y1M1W1DT1H1M1.001001001S";
  out.push(`${d.toJSON()}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_balance_subseconds(): string {
  const out: string[] = [];
  const pos = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 999, 999999, 999999999);
  out.push(`${pos.toString()}`);
  const neg = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -999, -999999, -999999999);
  out.push(`${neg.toString()}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_balance(): string {
  const out: string[] = [];
  out.push(`${Temporal.Duration.from({ milliseconds: 3500 }).toString()}`);
  out.push(`${Temporal.Duration.from({ microseconds: 3500 }).toString()}`);
  out.push(`${Temporal.Duration.from({ nanoseconds: 3500 }).toString()}`);
  out.push(`${new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 1111, 1111, 1111).toString()}`);
  out.push(`${Temporal.Duration.from({ seconds: 120, milliseconds: 3500 }).toString()}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_blank_duration_precision_2() {
  const blank = new Temporal.Duration();
  return blank.toString({ fractionalSecondDigits: 0 });
}

export function Temporal_Duration_prototype_toString_blank_duration_precision_3() {
  const blank = new Temporal.Duration();
  return blank.toString({ fractionalSecondDigits: 2 });
}

export function Temporal_Duration_prototype_toString_blank_duration_precision_4() {
  const blank = new Temporal.Duration();
  return blank.toString({ fractionalSecondDigits: 9 });
}

export function Temporal_Duration_prototype_toString_blank_duration_precision_5() {
  const blank = new Temporal.Duration();
  return blank.toString({ smallestUnit: "seconds" });
}

export function Temporal_Duration_prototype_toString_blank_duration_precision_6() {
  const blank = new Temporal.Duration();
  return blank.toString({ smallestUnit: "milliseconds" });
}

export function Temporal_Duration_prototype_toString_blank_duration_precision_7() {
  const blank = new Temporal.Duration();
  return blank.toString({ smallestUnit: "microseconds" });
}

export function Temporal_Duration_prototype_toString_blank_duration_precision_8() {
  const blank = new Temporal.Duration();
  return blank.toString({ smallestUnit: "nanoseconds" });
}

export function Temporal_Duration_prototype_toString_fractionalseconddigits_exact_number_of_digits(): string {
  const out: string[] = [];
  const threeYears = new Temporal.Duration(3);
  out.push(`${threeYears.toString({ fractionalSecondDigits: 0 })}`);
  out.push(`${threeYears.toString({ smallestUnit: 'seconds' })}`);
  out.push(`${threeYears.toString({ smallestUnit: 'milliseconds' })}`);
  out.push(`${threeYears.toString({ fractionalSecondDigits: 5 })}`);
  const halfHour = new Temporal.Duration(0, 0, 0, 0, 0, 30);
  out.push(`${halfHour.toString({ fractionalSecondDigits: 0 })}`);
  out.push(`${halfHour.toString({ smallestUnit: 'seconds' })}`);
  out.push(`${halfHour.toString({ smallestUnit: 'milliseconds' })}`);
  out.push(`${halfHour.toString({ fractionalSecondDigits: 5 })}`);
  const hundredMs = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 100);
  out.push(`${hundredMs.toString({ fractionalSecondDigits: 0 })}`);
  out.push(`${hundredMs.toString({ smallestUnit: 'seconds' })}`);
  out.push(`${hundredMs.toString({ smallestUnit: 'milliseconds' })}`);
  out.push(`${hundredMs.toString({ fractionalSecondDigits: 5 })}`);
  const zero = new Temporal.Duration();
  out.push(`${zero.toString({ fractionalSecondDigits: 0 })}`);
  out.push(`${zero.toString({ smallestUnit: 'seconds' })}`);
  out.push(`${zero.toString({ smallestUnit: 'milliseconds' })}`);
  out.push(`${zero.toString({ fractionalSecondDigits: 5 })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_fractionalseconddigits_number(): string {
  const out: string[] = [];
  const wholeSeconds = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7);
  const subSeconds = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 987, 650);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 0 })}`);
  out.push(`${wholeSeconds.toString({ fractionalSecondDigits: 2 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 2 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 3 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 6 })}`);
  out.push(`${wholeSeconds.toString({ fractionalSecondDigits: 7 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 7 })}`);
  out.push(`${subSeconds.toString({ fractionalSecondDigits: 9 })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_fractionalseconddigits_out_of_range_2(): void {
  const duration = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 987, 650, 0);
  const got = duration.toString({ fractionalSecondDigits: -1 });
}

export function Temporal_Duration_prototype_toString_fractionalseconddigits_out_of_range_3(): void {
  const duration = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 987, 650, 0);
  const got = duration.toString({ fractionalSecondDigits: 10 });
}

export function Temporal_Duration_prototype_toString_large_with_small_units(): string {
  const out: string[] = [];
  out.push(`${new Temporal.Duration(1, 0, 0, 0, 0, 0, 0, 0, 0, 1).toString()}`);
  out.push(`${new Temporal.Duration(0, 1, 0, 0, 0, 0, 0, 0, 1).toString()}`);
  out.push(`${new Temporal.Duration(0, 0, 1, 0, 0, 0, 0, 1).toString()}`);
  out.push(`${new Temporal.Duration(0, 0, 0, 1, 0, 0, 1).toString()}`);
  out.push(`${new Temporal.Duration(0, 0, 0, 0, 1, 1).toString()}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_max_value(): string {
  const out: string[] = [];
  {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER, 0, 0,  999_999_999);
  out.push(`${d.toString()}`);
}
  {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER,  2000);
  out.push(`${d.toString()}`);
}
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_negative_components(): string {
  const out: string[] = [];
  out.push(`${new Temporal.Duration(-1, -1, -1, -1, -1, -1, -1, -1, -1, -1).toString()}`);
  out.push(`${Temporal.Duration.from({ milliseconds: -250 }).toString()}`);
  out.push(`${Temporal.Duration.from({ milliseconds: -3500 }).toString()}`);
  out.push(`${Temporal.Duration.from({ microseconds: -250 }).toString()}`);
  out.push(`${Temporal.Duration.from({ microseconds: -3500 }).toString()}`);
  out.push(`${Temporal.Duration.from({ nanoseconds: -250 }).toString()}`);
  out.push(`${Temporal.Duration.from({ nanoseconds: -3500 }).toString()}`);
  out.push(`${new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -1111, -1111, -1111).toString()}`);
  out.push(`${Temporal.Duration.from({ seconds: -120, milliseconds: -3500 }).toString()}`);
  out.push(`${Temporal.Duration.from({ weeks: -1, days: -1 }).toString()}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_no_precision_loss(): string {
  const out: string[] = [];
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0,
                                Number.MAX_SAFE_INTEGER,
                                Number.MAX_SAFE_INTEGER, 0);
  out.push(`${d.toString()}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_options_object_1() {
  const instance = new Temporal.Duration(0, 0, 0, 0, 1);
  const result1 = instance.toString({});
  return result1;
}

export function Temporal_Duration_prototype_toString_options_undefined_2() {
  const duration = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 987, 650, 0);
  const implicit = duration.toString();
  return implicit;
}

export function Temporal_Duration_prototype_toString_round_cross_unit_boundary(): string {
  const out: string[] = [];
  const roundingMode = "expand";
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, 1, 59, 59, 900);
  out.push(`${duration.toString({ fractionalSecondDigits: 0, roundingMode })}`);
}
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, -1, -59, -59, -900);
  out.push(`${duration.toString({ fractionalSecondDigits: 0, roundingMode })}`);
}
  {
  const duration = new Temporal.Duration(1, 11, 0, 30, 23, 59, 59, 999, 999, 999);
  out.push(`${duration.toString({ fractionalSecondDigits: 8, roundingMode })}`);
}
  {
  const duration = new Temporal.Duration(-1, -11, 0, -30, -23, -59, -59, -999, -999, -999);
  out.push(`${duration.toString({ fractionalSecondDigits: 8, roundingMode })}`);
}
  {
  const duration = new Temporal.Duration(0, 0, 0, 0, 0, 0, 59, 900);
  out.push(`${duration.toString({ fractionalSecondDigits: 0, roundingMode })}`);
}
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_roundingmode_ceil(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 123, 987, 500);
  const result1 = duration.toString({ smallestUnit: "microsecond", roundingMode: "ceil" });
  out.push(`${result1}`);
  const result2 = duration.toString({ fractionalSecondDigits: 6, roundingMode: "ceil" });
  out.push(`${result2}`);
  const result3 = duration.toString({ smallestUnit: "millisecond", roundingMode: "ceil" });
  out.push(`${result3}`);
  const result4 = duration.toString({ fractionalSecondDigits: 3, roundingMode: "ceil" });
  out.push(`${result4}`);
  const result5 = duration.toString({ smallestUnit: "second", roundingMode: "ceil" });
  out.push(`${result5}`);
  const result6 = duration.toString({ fractionalSecondDigits: 0, roundingMode: "ceil" });
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_roundingmode_floor(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 123, 987, 500);
  const result1 = duration.toString({ smallestUnit: "microsecond", roundingMode: "floor" });
  out.push(`${result1}`);
  const result2 = duration.toString({ fractionalSecondDigits: 6, roundingMode: "floor" });
  out.push(`${result2}`);
  const result3 = duration.toString({ smallestUnit: "millisecond", roundingMode: "floor" });
  out.push(`${result3}`);
  const result4 = duration.toString({ fractionalSecondDigits: 3, roundingMode: "floor" });
  out.push(`${result4}`);
  const result5 = duration.toString({ smallestUnit: "second", roundingMode: "floor" });
  out.push(`${result5}`);
  const result6 = duration.toString({ fractionalSecondDigits: 0, roundingMode: "floor" });
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_roundingmode_halfExpand(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 123, 987, 500);
  const result1 = duration.toString({ smallestUnit: "microsecond", roundingMode: "halfExpand" });
  out.push(`${result1}`);
  const result2 = duration.toString({ fractionalSecondDigits: 6, roundingMode: "halfExpand" });
  out.push(`${result2}`);
  const result3 = duration.toString({ smallestUnit: "millisecond", roundingMode: "halfExpand" });
  out.push(`${result3}`);
  const result4 = duration.toString({ fractionalSecondDigits: 3, roundingMode: "halfExpand" });
  out.push(`${result4}`);
  const result5 = duration.toString({ smallestUnit: "second", roundingMode: "halfExpand" });
  out.push(`${result5}`);
  const result6 = duration.toString({ fractionalSecondDigits: 0, roundingMode: "halfExpand" });
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_roundingmode_trunc(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 123, 987, 500);
  const result1 = duration.toString({ smallestUnit: "microsecond", roundingMode: "trunc" });
  out.push(`${result1}`);
  const result2 = duration.toString({ fractionalSecondDigits: 6, roundingMode: "trunc" });
  out.push(`${result2}`);
  const result3 = duration.toString({ smallestUnit: "millisecond", roundingMode: "trunc" });
  out.push(`${result3}`);
  const result4 = duration.toString({ fractionalSecondDigits: 3, roundingMode: "trunc" });
  out.push(`${result4}`);
  const result5 = duration.toString({ smallestUnit: "second", roundingMode: "trunc" });
  out.push(`${result5}`);
  const result6 = duration.toString({ fractionalSecondDigits: 0, roundingMode: "trunc" });
  out.push(`${result6}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_toString_roundingmode_undefined_2() {
  const duration = new Temporal.Duration(0, 0, 0, 0, 12, 34, 56, 123, 987, 500);
  const implicit1 = duration.toString({ smallestUnit: "microsecond" });
  return implicit1;
}

export function Temporal_Duration_prototype_toString_roundingmode_undefined_4() {
  const duration = new Temporal.Duration(0, 0, 0, 0, 12, 34, 56, 123, 987, 500);
  const implicit2 = duration.toString({ smallestUnit: "millisecond" });
  return implicit2;
}

export function Temporal_Duration_prototype_toString_roundingmode_undefined_6() {
  const duration = new Temporal.Duration(0, 0, 0, 0, 12, 34, 56, 123, 987, 500);
  const implicit3 = duration.toString({ smallestUnit: "second" });
  return implicit3;
}

export function Temporal_Duration_prototype_toString_smallestunit_undefined_2() {
  const duration = new Temporal.Duration(0, 0, 0, 0, 12, 34, 56, 123, 987, 500);
  const implicit1 = duration.toString({ fractionalSecondDigits: 6 });
  return implicit1;
}

export function Temporal_Duration_prototype_toString_smallestunit_undefined_4() {
  const duration = new Temporal.Duration(0, 0, 0, 0, 12, 34, 56, 123, 987, 500);
  const implicit2 = duration.toString({ fractionalSecondDigits: 3 });
  return implicit2;
}

export function Temporal_Duration_prototype_toString_total_of_duration_time_units_out_of_range(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(0, 0, 0, 1, 0, 0, toI64(2**53 - 1 - (24*60*60)), 0, 0, 999_999_999);
  try { const got = duration.toString({ roundingMode: "ceil", fractionalSecondDigits: 7 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_balance_negative_result(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(0, 0, 0, 0, -60);
  const result = duration.total({ unit: "days" });
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_balance_subseconds(): string {
  const out: string[] = [];
  const pos = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 999, 999999, 999999999);
  out.push(`${pos.total("seconds")}`);
  const neg = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, -999, -999999, -999999999);
  out.push(`${neg.total("seconds")}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_balances_days_up_to_both_years_and_months(): string {
  const out: string[] = [];
  const twoYears = new Temporal.Duration(0, 11, 0, 396, 0, 0, 0, 0, 0, 0);
  out.push(`${twoYears.total({
  unit: "years",
  relativeTo: new Temporal.PlainDate(2017, 1, 1)
})}`);
  const twoYearsNegative = new Temporal.Duration(0, -11, 0, -396, 0, 0, 0, 0, 0, 0);
  out.push(`${twoYearsNegative.total({
  unit: "years",
  relativeTo: new Temporal.PlainDate(2017, 1, 1)
})}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_calendar_possibly_required(): string {
  const out: string[] = [];
  const yearInstance = new Temporal.Duration(1999);
  const monthInstance = new Temporal.Duration(0, 49);
  const weekInstance = new Temporal.Duration(0, 0, 1);
  const dayInstance = new Temporal.Duration(0, 0, 0, 42);
  let relativeTo = new Temporal.PlainDate(2021, 12, 15);
  try { yearInstance.total({ unit: "days" }); out.push("no"); } catch (e) { out.push("thrown"); }
  const yearResult = yearInstance.total({ unit: "days", relativeTo });
  out.push(`${yearResult}`);
  try { monthInstance.total({ unit: "days" }); out.push("no"); } catch (e) { out.push("thrown"); }
  const monthResult = monthInstance.total({ unit: "days", relativeTo });
  out.push(`${monthResult}`);
  try { weekInstance.total({ unit: "days" }); out.push("no"); } catch (e) { out.push("thrown"); }
  const weekResult = weekInstance.total({ unit: "days", relativeTo });
  out.push(`${weekResult}`);
  const dayResultWithoutRelative = dayInstance.total({ unit: "days" });
  const dayResultWithRelative = dayInstance.total({ unit: "days", relativeTo });
  out.push(`${dayResultWithoutRelative}`);
  out.push(`${dayResultWithRelative}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_no_dst_day_length_1() {
  const oneDay = new Temporal.Duration(0, 0, 0, 1);
  return oneDay.total("hours");
}

export function Temporal_Duration_prototype_total_no_dst_day_length_2() {
  const hours48 = new Temporal.Duration(0, 0, 0, 0, 48);
  return hours48.total({ unit: "days" });
}

export function Temporal_Duration_prototype_total_no_dst_day_length_3() {
  const oneDay = new Temporal.Duration(0, 0, 0, 1);
  const plainRelativeTo = new Temporal.PlainDate(2017, 1, 1);
  return oneDay.total({ unit: "hours", relativeTo: plainRelativeTo });
}

export function Temporal_Duration_prototype_total_no_dst_day_length_4() {
  const hours48 = new Temporal.Duration(0, 0, 0, 0, 48);
  const plainRelativeTo = new Temporal.PlainDate(2017, 1, 1);
  return hours48.total({ unit: "days", relativeTo: plainRelativeTo });
}

export function Temporal_Duration_prototype_total_no_precision_loss_for_small_units(): string {
  const out: string[] = [];
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 2, 31, 0);
  out.push(`${d.total({ unit: "seconds" })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_precision_exact_mathematical_values_1_1() {
  const expected = 4000.0000000000005;
  return expected;
}

export function Temporal_Duration_prototype_total_precision_exact_mathematical_values_1_4() {
  let duration = Temporal.Duration.from({
  hours: 4000,
  nanoseconds: 1,
});
  let total = duration.total({unit: "hours"});
  const expected = 4000.0000000000005;
  return total;
}

export function Temporal_Duration_prototype_total_precision_exact_mathematical_values_2_1() {
  const expected = 4000.9999999999995;
  return expected;
}

export function Temporal_Duration_prototype_total_precision_exact_mathematical_values_2_4() {
  let duration = Temporal.Duration.from({
  hours: 4000,
  minutes: 59,
  seconds: 59,
  milliseconds: 999,
  microseconds: 999,
  nanoseconds: 999,
});
  let total = duration.total({unit: "hours"});
  const expected = 4000.9999999999995;
  return total;
}

export function Temporal_Duration_prototype_total_precision_exact_mathematical_values_6_1() {
  const nsPerHour = 3600_000_000_000;
  const fractionDigits = Math.log10(nsPerHour) + Math.log10(100_000_000_000) - Math.log10(36);
  return fractionDigits;
}

export function Temporal_Duration_prototype_total_relativeto_calendar_units_depend_on_relative_date(): string {
  const out: string[] = [];
  const fortyDays = new Temporal.Duration(0, 0, 0, 40, 0, 0, 0, 0, 0, 0);
  const negativeFortyDays = new Temporal.Duration(0, 0, 0, -40, 0, 0, 0, 0, 0, 0);
  out.push(`${fortyDays.total({
  unit: "months",
  relativeTo: new Temporal.PlainDate(2020, 2, 1)
}).toPrecision(16)}`);
  out.push(`${fortyDays.total({
  unit: "months",
  relativeTo: new Temporal.PlainDate(2020, 1, 1)
}).toPrecision(16)}`);
  out.push(`${negativeFortyDays.total({
  unit: "months",
  relativeTo: new Temporal.PlainDate(2020, 3, 1)
}).toPrecision(16)}`);
  out.push(`${negativeFortyDays.total({
  unit: "months",
  relativeTo: new Temporal.PlainDate(2020, 4, 1)
}).toPrecision(16)}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_relativeto_date_limits_1() {
  const instance = new Temporal.Duration(0);
  let relativeTo = '-271821-04-19';
  const result1 = instance.total({ unit: "days", relativeTo });
  return result1;
}

export function Temporal_Duration_prototype_total_relativeto_date_limits_2() {
  const instance = new Temporal.Duration(0);
  let relativeTo = '-271821-04-19';
  relativeTo = "-271821-04-20T00:00+00:00[UTC]";
  const result2 = instance.total({ unit: "days", relativeTo });
  return result2;
}

export function Temporal_Duration_prototype_total_relativeto_date_limits_3() {
  const instance = new Temporal.Duration(0);
  let relativeTo = '-271821-04-19';
  relativeTo = "-271821-04-20T00:00+00:00[UTC]";
  relativeTo = "+275760-09-13";
  const result3 = instance.total({ unit: "days", relativeTo });
  return result3;
}

export function Temporal_Duration_prototype_total_relativeto_date_limits_4() {
  const instance = new Temporal.Duration(0);
  let relativeTo = '-271821-04-19';
  relativeTo = "-271821-04-20T00:00+00:00[UTC]";
  relativeTo = "+275760-09-13";
  relativeTo = "+275760-09-12T00:00:00+00:00[UTC]";
  const result4 = instance.total({ unit: "days", relativeTo });
  return result4;
}

export function Temporal_Duration_prototype_total_relativeto_date_limits_5(): void {
  const instance = new Temporal.Duration(0);
  let relativeTo = '-271821-04-19';
  relativeTo = "-271821-04-20T00:00+00:00[UTC]";
  relativeTo = "+275760-09-13";
  relativeTo = "+275760-09-12T00:00:00+00:00[UTC]";
  relativeTo = "+275760-09-12T00:00:01+00:00[UTC]";
  const got = instance.total({ unit: "days", relativeTo });
}

export function Temporal_Duration_prototype_total_relativeto_duration_out_of_range_added_to_relative_date(): string {
  const out: string[] = [];
  const relativeTo = new Temporal.PlainDate(2000, 1, 1);
  {
  const instance = new Temporal.Duration(0, 0, 0,  500_000_000);
  try { const got = instance.total({relativeTo, unit: "years"}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = instance.total({relativeTo, unit: "months"}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = instance.total({relativeTo, unit: "weeks"}); out.push("no"); } catch (e) { out.push("thrown"); }

  const negInstance = new Temporal.Duration(0, 0, 0,  -500_000_000);
  try { const got = negInstance.total({relativeTo, unit: "years"}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = negInstance.total({relativeTo, unit: "months"}); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = negInstance.total({relativeTo, unit: "weeks"}); out.push("no"); } catch (e) { out.push("thrown"); }
}
  {
  const instance = new Temporal.Duration(0, 0,  1,  toI64(Math.trunc((2 ** 53) / 86_400)));
  try { const got = instance.total({relativeTo, unit: "days"}); out.push("no"); } catch (e) { out.push("thrown"); }

  const negInstance = new Temporal.Duration(0, 0,  -1,  toI64(-Math.trunc((2 ** 53) / 86_400)));
  try { const got = instance.total({relativeTo, unit: "days"}); out.push("no"); } catch (e) { out.push("thrown"); }
}
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_relativeto_fixed_length_units_ignore_relative_date(): string {
  const out: string[] = [];
  const d2 = new Temporal.Duration(0, 0, 0, 5, 5, 5, 5, 5, 5, 5);
  const d2Nanoseconds = d2.days * 24 * 3600000000000 + d2.hours * 3600000000000 + d2.minutes * 60000000000 + d2.seconds * 1000000000 + d2.milliseconds * 1000000 + d2.microseconds * 1000 + d2.nanoseconds;
  const totalD2 = {
  days: d2Nanoseconds / (24 * 3600000000000),
  hours: d2Nanoseconds / 3600000000000,
  minutes: d2Nanoseconds / 60000000000,
  seconds: d2Nanoseconds / 1000000000,
  milliseconds: d2Nanoseconds / 1000000,
  microseconds: d2Nanoseconds / 1000,
  nanoseconds: d2Nanoseconds
};
  out.push(`${Math.abs(d2.total({ unit: "days" }) - totalD2.days) < Number.EPSILON}`);
  out.push(`${Math.abs(d2.total({ unit: "hours" }) - totalD2.hours) < Number.EPSILON}`);
  out.push(`${Math.abs(d2.total({ unit: "minutes" }) - totalD2.minutes) < Number.EPSILON}`);
  out.push(`${Math.abs(d2.total({ unit: "seconds" }) - totalD2.seconds) < Number.EPSILON}`);
  out.push(`${Math.abs(d2.total({ unit: "milliseconds" }) - totalD2.milliseconds) < Number.EPSILON}`);
  out.push(`${Math.abs(d2.total({ unit: "microseconds" }) - totalD2.microseconds) < Number.EPSILON}`);
  out.push(`${d2.total({ unit: "nanoseconds" })}`);
  const negativeD2 = d2.negated();
  out.push(`${Math.abs(negativeD2.total({ unit: "days" }) - -totalD2.days) < Number.EPSILON}`);
  out.push(`${Math.abs(negativeD2.total({ unit: "hours" }) - -totalD2.hours) < Number.EPSILON}`);
  out.push(`${Math.abs(negativeD2.total({ unit: "minutes" }) - -totalD2.minutes) < Number.EPSILON}`);
  out.push(`${Math.abs(negativeD2.total({ unit: "seconds" }) - -totalD2.seconds) < Number.EPSILON}`);
  out.push(`${Math.abs(negativeD2.total({ unit: "milliseconds" }) - -totalD2.milliseconds) < Number.EPSILON}`);
  out.push(`${Math.abs(negativeD2.total({ unit: "microseconds" }) - -totalD2.microseconds) < Number.EPSILON}`);
  out.push(`${negativeD2.total({ unit: "nanoseconds" })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_relativeto_leap_second_1() {
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  let relativeTo = "2016-12-31T23:59:60";
  const result1 = instance.total({ unit: "days", relativeTo });
  return result1;
}

export function Temporal_Duration_prototype_total_relativeto_leap_second_2() {
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  let relativeTo = "2016-12-31T23:59:60";
  relativeTo = "2016-12-31T23:59:60+00:00[UTC]";
  const result2 = instance.total({ unit: "days", relativeTo });
  return result2;
}

export function Temporal_Duration_prototype_total_relativeto_plaindate_large_time_component_out_of_range(): string {
  const out: string[] = [];
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  [Number.MIN_SAFE_INTEGER, Number.MAX_SAFE_INTEGER].forEach((seconds) => {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, seconds);
  try { const got = d.total({ unit: "year", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "month", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "week", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
});
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_relativeto_propertybag_no_time_units(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  let relativeTo = { year: 2000, month: 1, day: 1 };
  const result = instance.total({ unit: "days", relativeTo });
  out.push(`${result}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_relativeto_string_wrong_offset(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  const relativeTo = "2000-01-01T00:00+05:30[UTC]";
  try { const got = instance.total({ unit: "days", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
  const instance2 = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 2, 31, 0);
  try { const got = instance2.total({
  unit: "months",
  relativeTo: "1971-01-01T00:00+02:00[-00:44]"
}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_relativeto_undefined_throw_on_calendar_units_2() {
  const oneDay = new Temporal.Duration(0, 0, 0, 1);
  return oneDay.total("days");
}

export function Temporal_Duration_prototype_total_relativeto_undefined_throw_on_calendar_units_4(): void {
  const oneWeek = new Temporal.Duration(0, 0, 1);
  const got = oneWeek.total("days");
}

export function Temporal_Duration_prototype_total_relativeto_undefined_throw_on_calendar_units_6(): void {
  const oneMonth = new Temporal.Duration(0, 1);
  const got = oneMonth.total("days");
}

export function Temporal_Duration_prototype_total_relativeto_undefined_throw_on_calendar_units_8(): void {
  const oneYear = new Temporal.Duration(1);
  const got = oneYear.total("days");
}

export function Temporal_Duration_prototype_total_relativeto_unit_weeks_balances_hours_into_days(): string {
  const out: string[] = [];
  const almostWeek = new Temporal.Duration(0, 0, 0, 6, 20, 0, 0, 0, 0, 0);
  const almostWeekNegative = new Temporal.Duration(0, 0, 0, -6, -20, 0, 0, 0, 0, 0);
  const totalWeeks = almostWeek.total({
  unit: "weeks",
  relativeTo: new Temporal.PlainDate(2020, 1, 1)
});
  out.push(`${Math.abs(totalWeeks - (6 + 20 / 24) / 7) < Number.EPSILON}`);
  const totalWeeksNegative = almostWeekNegative.total({
  unit: "weeks",
  relativeTo: new Temporal.PlainDate(2020, 1, 1)
});
  out.push(`${Math.abs(totalWeeksNegative - -((6 + 20 / 24) / 7)) < Number.EPSILON}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_rounding_window(): string {
  const out: string[] = [];
  let d = new Temporal.Duration(1, 0, 0, 0, 1);
  let relativeTo = new Temporal.PlainDate(2020, 2, 29);
  out.push(`${d.total({ unit: 'years', relativeTo })}`);
  d = new Temporal.Duration(0, 1, 0, 0, 10);
  relativeTo = new Temporal.PlainDate(2020, 1, 31);
  out.push(`${d.total({ unit: 'months', relativeTo })}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_rounds_calendar_units_in_durations_without_calendar_units(): string {
  const out: string[] = [];
  const d2 = new Temporal.Duration(0, 0, 0, 5, 5, 5, 5, 5, 5, 5);
  try { const got = d2.total({ unit: "years" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.total({ unit: "months" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.total({ unit: "weeks" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.total("years"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.total("months"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d2.total("weeks"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_rounds_durations_with_calendar_units(): string {
  const out: string[] = [];
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  try { const got = d.total({ unit: "years" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "months" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "weeks" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "days" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "hours" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "minutes" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "seconds" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "milliseconds" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "microseconds" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total({ unit: "nanoseconds" }); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("years"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("months"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("weeks"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("days"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("hours"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("minutes"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("seconds"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("milliseconds"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("microseconds"); out.push("no"); } catch (e) { out.push("thrown"); }
  try { const got = d.total("nanoseconds"); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_throws_on_wrong_offset_for_zoneddatetime_relativeto(): string {
  const out: string[] = [];
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 2, 31, 0);
  try { const got = d.total({
  unit: "months",
  relativeTo: "1971-01-01T00:00+02:00[-00:44:30]"
}); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_unit_invalid_string(): string {
  const out: string[] = [];
  const duration = new Temporal.Duration(0, 0, 0, 1);
  try { const got = duration.total({ unit: "microsecond" }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_total_year_zero(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 0, 0, 0, 24);
  let relativeTo = "-000000-11-04T00:00";
  try { instance.total({ unit: "days", relativeTo }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_valueOf_basic_2(): void {
  const d1 = Temporal.Duration.from("P3DT1H");
  const got = Temporal.Duration.compare(d1, d1) < 0;
}

export function Temporal_Duration_prototype_valueOf_basic_3(): void {
  const d1 = Temporal.Duration.from("P3DT1H");
  const got = Temporal.Duration.compare(d1, d1) <= 0;
}

export function Temporal_Duration_prototype_valueOf_basic_4(): void {
  const d1 = Temporal.Duration.from("P3DT1H");
  const got = Temporal.Duration.compare(d1, d1) > 0;
}

export function Temporal_Duration_prototype_valueOf_basic_5(): void {
  const d1 = Temporal.Duration.from("P3DT1H");
  const got = Temporal.Duration.compare(d1, d1) >= 0;
}

export function Temporal_Duration_prototype_valueOf_basic_6() {
  const d1 = Temporal.Duration.from("P3DT1H");
  return Temporal.Duration.compare(d1, d1) === 0;
}

export function Temporal_Duration_prototype_valueOf_basic_7() {
  const d1 = Temporal.Duration.from("P3DT1H");
  const d2 = Temporal.Duration.from("P3DT1H");
  return Temporal.Duration.compare(d1, d2) === 0;
}

export function Temporal_Duration_prototype_valueOf_basic_8() {
  const d1 = Temporal.Duration.from("P3DT1H");
  return Temporal.Duration.compare(d1, d1) !== 0;
}

export function Temporal_Duration_prototype_valueOf_basic_9() {
  const d1 = Temporal.Duration.from("P3DT1H");
  const d2 = Temporal.Duration.from("P3DT1H");
  return Temporal.Duration.compare(d1, d2) !== 0;
}

export function Temporal_Duration_prototype_weeks_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.weeks}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.weeks}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_weeks_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.weeks}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_with_argument_invalid_property_1(): void {
  const instance = new Temporal.Duration(0, 0, 0, 1, 2, 3, 4, 987, 654, 321);
  const got = instance.with({});
}

export function Temporal_Duration_prototype_with_argument_mixed_sign(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(0, 0, 0, 1, 2, 3, 4, 987, 654, 321);
  try { const got = instance.with({ hours: 1, minutes: -30 }); out.push("no"); } catch (e) { out.push("thrown"); }
  return out.join("\n");
}

export function Temporal_Duration_prototype_with_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  for (const val of [-1, 0, 1]) {
  let result = blank.with({ years: val });
  out.push(`${result}`);
  result = blank.with({ months: val });
  out.push(`${result}`);
  result = blank.with({ weeks: val });
  out.push(`${result}`);
  result = blank.with({ days: val });
  out.push(`${result}`);
  result = blank.with({ hours: val });
  out.push(`${result}`);
  result = blank.with({ minutes: val });
  out.push(`${result}`);
  result = blank.with({ seconds: val });
  out.push(`${result}`);
  result = blank.with({ milliseconds: val });
  out.push(`${result}`);
  result = blank.with({ microseconds: val });
  out.push(`${result}`);
  result = blank.with({ nanoseconds: val });
  out.push(`${result}`);
}
  return out.join("\n");
}

export function Temporal_Duration_prototype_with_sign_replace(): string {
  const out: string[] = [];
  const d = Temporal.Duration.from({ years: 5, days: 1 });
  out.push(`${d.sign}`);
  const d2 = d.with({ years: -1, days: 0, minutes: -1 });
  out.push(`${d2.sign}`);
  out.push(`${d2}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_years_basic(): string {
  const out: string[] = [];
  const instance = new Temporal.Duration(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
  out.push(`${instance.years}`);
  const negInstance = new Temporal.Duration(-1, -2, -3, -4, -5, -6, -7, -8, -9, -10);
  out.push(`${negInstance.years}`);
  return out.join("\n");
}

export function Temporal_Duration_prototype_years_blank_duration(): string {
  const out: string[] = [];
  const blank = new Temporal.Duration();
  out.push(`${blank.years}`);
  return out.join("\n");
}
