export function Temporal_Duration_prototype_add_float64_representable_integer_1() {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER, 0);
  const result = d.add({ microseconds: Number.MAX_SAFE_INTEGER - 1 });
  return result.microseconds;
}

export function Temporal_Duration_prototype_add_float64_representable_integer_2() {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER, 0);
  const result = d.add({ microseconds: Number.MAX_SAFE_INTEGER - 1 });
  return result.toString();
}

export function Temporal_Duration_prototype_add_float64_representable_integer_3() {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER, 0);
  const result = d.add({ microseconds: Number.MAX_SAFE_INTEGER - 1 });
  return Temporal.Duration.compare(result.add({ microseconds: 1 }), result);
}

export function Temporal_Duration_prototype_round_float64_representable_integer_1() {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0,  18014398509481,  981, 0);
  const result = d.round({ largestUnit: "microseconds" });
  return result.microseconds;
}

export function Temporal_Duration_prototype_round_float64_representable_integer_2() {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0,  18014398509481,  981, 0);
  const result = d.round({ largestUnit: "microseconds" });
  return result.toString();
}

export function Temporal_Duration_prototype_round_float64_representable_integer_3(): string {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0,  18014398509481,  981, 0);
  const result = d.round({ largestUnit: "microseconds" });
  return `${result.round({ largestUnit: "seconds", smallestUnit: "microseconds", roundingMode: "halfTrunc", roundingIncrement: 8 })}`;
}

export function Temporal_Duration_prototype_round_singular_units_17(): string {
  const d = new Temporal.Duration(5, 5, 5, 5, 5, 5, 5, 5, 5, 5);
  const relativeTo = new Temporal.PlainDate(2020, 1, 1);
  return `${d.round({
  largestUnit: "nanosecond",
  relativeTo
})}`;
}

export function Temporal_Duration_prototype_subtract_float64_representable_integer_1() {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER, 0);
  const result = d.subtract({ microseconds: Number.MIN_SAFE_INTEGER + 1 });
  return result.microseconds;
}

export function Temporal_Duration_prototype_subtract_float64_representable_integer_2() {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER, 0);
  const result = d.subtract({ microseconds: Number.MIN_SAFE_INTEGER + 1 });
  return result.toString();
}

export function Temporal_Duration_prototype_subtract_float64_representable_integer_3() {
  const d = new Temporal.Duration(0, 0, 0, 0, 0, 0, 0, 0,  Number.MAX_SAFE_INTEGER, 0);
  const result = d.subtract({ microseconds: Number.MIN_SAFE_INTEGER + 1 });
  return Temporal.Duration.compare(result.subtract({ microseconds: 1 }), result);
}

export function Temporal_PlainDateTime_prototype_since_float64_representable_integer_1() {
  const dt1 = new Temporal.PlainDateTime(1970, 1, 1);
  const dt2 = new Temporal.PlainDateTime(2554, 7, 21, 23, 34, 33, 709, 551, 616);
  const result = dt1.since(dt2, { largestUnit: "microseconds" });
  return result.microseconds;
}

export function Temporal_PlainDateTime_prototype_since_float64_representable_integer_2() {
  const dt1 = new Temporal.PlainDateTime(1970, 1, 1);
  const dt2 = new Temporal.PlainDateTime(2554, 7, 21, 23, 34, 33, 709, 551, 616);
  const result = dt1.since(dt2, { largestUnit: "microseconds" });
  return result.toString();
}

export function Temporal_PlainDateTime_prototype_since_float64_representable_integer_3() {
  const dt1 = new Temporal.PlainDateTime(1970, 1, 1);
  const dt2 = new Temporal.PlainDateTime(2554, 7, 21, 23, 34, 33, 709, 551, 616);
  const result = dt1.since(dt2, { largestUnit: "microseconds" });
  return Temporal.Duration.compare(result.add({ microseconds: 1 }), result);
}

export function Temporal_PlainDateTime_prototype_until_float64_representable_integer_1() {
  const dt1 = new Temporal.PlainDateTime(1970, 1, 1);
  const dt2 = new Temporal.PlainDateTime(2554, 7, 21, 23, 34, 33, 709, 551, 616);
  const result = dt1.until(dt2, { largestUnit: "microseconds" });
  return result.microseconds;
}

export function Temporal_PlainDateTime_prototype_until_float64_representable_integer_2() {
  const dt1 = new Temporal.PlainDateTime(1970, 1, 1);
  const dt2 = new Temporal.PlainDateTime(2554, 7, 21, 23, 34, 33, 709, 551, 616);
  const result = dt1.until(dt2, { largestUnit: "microseconds" });
  return result.toString();
}

export function Temporal_PlainDateTime_prototype_until_float64_representable_integer_3() {
  const dt1 = new Temporal.PlainDateTime(1970, 1, 1);
  const dt2 = new Temporal.PlainDateTime(2554, 7, 21, 23, 34, 33, 709, 551, 616);
  const result = dt1.until(dt2, { largestUnit: "microseconds" });
  return Temporal.Duration.compare(result.add({ microseconds: 1 }), result);
}
