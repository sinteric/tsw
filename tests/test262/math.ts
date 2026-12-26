export function Math_E_value_2() {
  return Math.E;
}

export function Math_LN10_value_2() {
  return Math.LN10;
}

export function Math_LN2_value_2() {
  return Math.LN2;
}

export function Math_LOG10E_value_2() {
  return Math.LOG10E;
}

export function Math_LOG2E_value_2() {
  return Math.LOG2E;
}

export function Math_PI_value_2() {
  return Math.PI;
}

export function Math_SQRT1_2_value_2() {
  return Math.SQRT1_2;
}

export function Math_SQRT2_value_2() {
  return Math.SQRT2;
}

export function Math_abs_S15_8_2_1_A1(): string {
  const out: string[] = [];
  out.push(`${Math.abs(NaN)}`);
  return out.join("\n");
}

export function Math_abs_S15_8_2_1_A2(): string {
  const out: string[] = [];
  out.push(`${Math.abs(-0)}`);
  return out.join("\n");
}

export function Math_abs_S15_8_2_1_A3(): string {
  const out: string[] = [];
  const x = -Infinity;
  out.push(`${Math.abs(x)}`);
  return out.join("\n");
}

export function Math_abs_absolute_value(): string {
  const out: string[] = [];
  out.push(`${Math.abs(-42)}`);
  out.push(`${Math.abs(42)}`);
  out.push(`${Math.abs(-0.000001)}`);
  out.push(`${Math.abs(0.000001)}`);
  out.push(`${Math.abs(-1e-17)}`);
  out.push(`${Math.abs(1e-17)}`);
  out.push(`${Math.abs(-9007199254740991)}`);
  out.push(`${Math.abs(9007199254740991)}`);
  return out.join("\n");
}

export function Math_acos_S15_8_2_2_A1(): string {
  const out: string[] = [];
  out.push(`${Math.acos(NaN)}`);
  return out.join("\n");
}

export function Math_acos_S15_8_2_2_A2(): string {
  const out: string[] = [];
  out.push(`${Math.acos(1.000000000000001)}`);
  out.push(`${Math.acos(2)}`);
  out.push(`${Math.acos(Infinity)}`);
  return out.join("\n");
}

export function Math_acos_S15_8_2_2_A3(): string {
  const out: string[] = [];
  out.push(`${Math.acos(-1.000000000000001)}`);
  out.push(`${Math.acos(-2)}`);
  out.push(`${Math.acos(-Infinity)}`);
  return out.join("\n");
}

export function Math_acos_S15_8_2_2_A4(): string {
  const out: string[] = [];
  out.push(`${Math.acos(1)}`);
  return out.join("\n");
}

export function Math_acosh_arg_is_infinity(): string {
  const out: string[] = [];
  out.push(`${Math.acosh(Infinity)}`);
  return out.join("\n");
}

export function Math_acosh_nan_returns(): string {
  const out: string[] = [];
  out.push(`${Math.acosh(NaN)}`);
  out.push(`${Math.acosh(0.999999)}`);
  out.push(`${Math.acosh(0)}`);
  out.push(`${Math.acosh(-1)}`);
  out.push(`${Math.acosh(-Infinity)}`);
  return out.join("\n");
}

export function Math_asin_S15_8_2_3_A1(): string {
  const out: string[] = [];
  out.push(`${Math.asin(NaN)}`);
  return out.join("\n");
}

export function Math_asin_S15_8_2_3_A2(): string {
  const out: string[] = [];
  out.push(`${Math.asin(1.000000000000001)}`);
  out.push(`${Math.asin(2)}`);
  out.push(`${Math.asin(Infinity)}`);
  return out.join("\n");
}

export function Math_asin_S15_8_2_3_A3(): string {
  const out: string[] = [];
  out.push(`${Math.asin(-1.000000000000001)}`);
  out.push(`${Math.asin(-2)}`);
  out.push(`${Math.asin(-Infinity)}`);
  return out.join("\n");
}

export function Math_asin_S15_8_2_3_A4(): string {
  const out: string[] = [];
  out.push(`${Math.asin(0)}`);
  return out.join("\n");
}

export function Math_asin_S15_8_2_3_A5(): string {
  const out: string[] = [];
  out.push(`${Math.asin(-0)}`);
  return out.join("\n");
}

export function Math_asinh_asinh_specialVals(): string {
  const out: string[] = [];
  out.push(`${Math.asinh(NaN)}`);
  out.push(`${Math.asinh(Number.NEGATIVE_INFINITY)}`);
  out.push(`${Math.asinh(Number.POSITIVE_INFINITY)}`);
  out.push(`${1 / Math.asinh(-0)}`);
  out.push(`${1 / Math.asinh(0)}`);
  return out.join("\n");
}

export function Math_atan_S15_8_2_4_A1(): string {
  const out: string[] = [];
  out.push(`${Math.atan(NaN)}`);
  return out.join("\n");
}

export function Math_atan_S15_8_2_4_A2(): string {
  const out: string[] = [];
  out.push(`${Math.atan(0)}`);
  return out.join("\n");
}

export function Math_atan_S15_8_2_4_A3(): string {
  const out: string[] = [];
  out.push(`${Math.atan(-0)}`);
  return out.join("\n");
}

export function Math_atan2_S15_8_2_5_A5(): string {
  const out: string[] = [];
  out.push(`${Math.atan2(0, 0)}`);
  return out.join("\n");
}

export function Math_atan2_S15_8_2_5_A9(): string {
  const out: string[] = [];
  out.push(`${Math.atan2(-0, 0)}`);
  return out.join("\n");
}

export function Math_atanh_atanh_specialVals_1() {
  return Math.atanh(-1.9);
}

export function Math_atanh_atanh_specialVals_2() {
  return Math.atanh(NaN);
}

export function Math_atanh_atanh_specialVals_3() {
  return Math.atanh(-10);
}

export function Math_atanh_atanh_specialVals_4() {
  return Math.atanh(-Infinity);
}

export function Math_atanh_atanh_specialVals_5() {
  return Math.atanh(1.9);
}

export function Math_atanh_atanh_specialVals_6() {
  return Math.atanh(10);
}

export function Math_atanh_atanh_specialVals_7() {
  return Math.atanh(Number.POSITIVE_INFINITY);
}

export function Math_atanh_atanh_specialVals_8() {
  return Math.atanh(-1);
}

export function Math_atanh_atanh_specialVals_10() {
  return 1 / Math.atanh(-0);
}

export function Math_atanh_atanh_specialVals_11() {
  return 1 / Math.atanh(0);
}

export function Math_cbrt_cbrt_specialValues(): string {
  const out: string[] = [];
  out.push(`${Math.cbrt(NaN)}`);
  out.push(`${Math.cbrt(Number.NEGATIVE_INFINITY)}`);
  out.push(`${Math.cbrt(Number.POSITIVE_INFINITY)}`);
  out.push(`${1 / Math.cbrt(-0)}`);
  out.push(`${1 / Math.cbrt(0)}`);
  return out.join("\n");
}

export function Math_ceil_S15_8_2_6_A1(): string {
  const out: string[] = [];
  out.push(`${Math.ceil(NaN)}`);
  return out.join("\n");
}

export function Math_ceil_S15_8_2_6_A2(): string {
  const out: string[] = [];
  out.push(`${Math.ceil(0)}`);
  return out.join("\n");
}

export function Math_ceil_S15_8_2_6_A3(): string {
  const out: string[] = [];
  out.push(`${Math.ceil(-0)}`);
  return out.join("\n");
}

export function Math_ceil_S15_8_2_6_A5(): string {
  const out: string[] = [];
  const x = -Infinity;
  out.push(`${Math.ceil(x)}`);
  return out.join("\n");
}

export function Math_ceil_S15_8_2_6_A6(): string {
  const out: string[] = [];
  out.push(`${Math.ceil(-0.000000000000001)}`);
  out.push(`${Math.ceil(-0.999999999999999)}`);
  out.push(`${Math.ceil(-0.5)}`);
  return out.join("\n");
}

export function Math_ceil_S15_8_2_6_A7(): string {
  const out: string[] = [];
  for (let i = -1000; i < 1000; i++)
{
  const x = i / 10.0;
  out.push(`${Math.ceil(x)}`);
}
  return out.join("\n");
}

export function Math_cos_S15_8_2_7_A1(): string {
  const out: string[] = [];
  out.push(`${Math.cos(NaN)}`);
  return out.join("\n");
}

export function Math_cos_S15_8_2_7_A3(): string {
  const out: string[] = [];
  const x = -0;
  out.push(`${Math.cos(x)}`);
  return out.join("\n");
}

export function Math_cos_S15_8_2_7_A4(): string {
  const out: string[] = [];
  out.push(`${Math.cos(Infinity)}`);
  return out.join("\n");
}

export function Math_cos_S15_8_2_7_A5(): string {
  const out: string[] = [];
  out.push(`${Math.cos(-Infinity)}`);
  return out.join("\n");
}

export function Math_cosh_cosh_specialVals(): string {
  const out: string[] = [];
  out.push(`${Math.cosh(NaN)}`);
  out.push(`${Math.cosh(0)}`);
  out.push(`${Math.cosh(-0)}`);
  out.push(`${Math.cosh(Number.NEGATIVE_INFINITY)}`);
  out.push(`${Math.cosh(Number.POSITIVE_INFINITY)}`);
  return out.join("\n");
}

export function Math_exp_S15_8_2_8_A1(): string {
  const out: string[] = [];
  out.push(`${Math.exp(NaN)}`);
  return out.join("\n");
}

export function Math_exp_S15_8_2_8_A3(): string {
  const out: string[] = [];
  const x = -0;
  out.push(`${Math.exp(x)}`);
  return out.join("\n");
}

export function Math_exp_S15_8_2_8_A5(): string {
  const out: string[] = [];
  out.push(`${Math.exp(-Infinity)}`);
  return out.join("\n");
}

export function Math_expm1_expm1_specialVals(): string {
  const out: string[] = [];
  out.push(`${Math.expm1(NaN)}`);
  out.push(`${Math.expm1(Number.NEGATIVE_INFINITY)}`);
  out.push(`${Math.expm1(Number.POSITIVE_INFINITY)}`);
  out.push(`${1 / Math.expm1(-0)}`);
  out.push(`${1 / Math.expm1(0)}`);
  return out.join("\n");
}

export function Math_floor_S15_8_2_9_A1(): string {
  const out: string[] = [];
  out.push(`${Math.floor(NaN)}`);
  return out.join("\n");
}

export function Math_floor_S15_8_2_9_A2(): string {
  const out: string[] = [];
  out.push(`${Math.floor(0)}`);
  return out.join("\n");
}

export function Math_floor_S15_8_2_9_A3(): string {
  const out: string[] = [];
  out.push(`${Math.floor(-0)}`);
  return out.join("\n");
}

export function Math_floor_S15_8_2_9_A5(): string {
  const out: string[] = [];
  const x = -Infinity;
  out.push(`${Math.floor(x)}`);
  return out.join("\n");
}

export function Math_floor_S15_8_2_9_A6(): string {
  const out: string[] = [];
  out.push(`${Math.floor(0.000000000000001)}`);
  out.push(`${Math.floor(0.999999999999999)}`);
  out.push(`${Math.floor(0.5)}`);
  return out.join("\n");
}

export function Math_floor_S15_8_2_9_A7(): string {
  const out: string[] = [];
  for (let i = -1000; i < 1000; i++)
{
  const x = i / 10.0;

  out.push(`${-Math.ceil(-x)}`);
}
  return out.join("\n");
}

export function Math_hypot_Math_hypot_Infinity(): string {
  const out: string[] = [];
  out.push(`${Math.hypot(3, Infinity)}`);
  return out.join("\n");
}

export function Math_hypot_Math_hypot_InfinityNaN(): string {
  const out: string[] = [];
  out.push(`${Math.hypot(NaN, Infinity)}`);
  return out.join("\n");
}

export function Math_hypot_Math_hypot_NaN(): string {
  const out: string[] = [];
  out.push(`${Math.hypot(NaN, 3)}`);
  return out.join("\n");
}

export function Math_hypot_Math_hypot_NegInfinity(): string {
  const out: string[] = [];
  out.push(`${Math.hypot(3, -Infinity)}`);
  return out.join("\n");
}

export function Math_hypot_Math_hypot_NoArgs(): string {
  const out: string[] = [];
  out.push(`${Math.hypot()}`);
  return out.join("\n");
}

export function Math_hypot_Math_hypot_Success_2(): string {
  const out: string[] = [];
  out.push(`${Math.hypot(3, 4)}`);
  return out.join("\n");
}

export function Math_hypot_Math_hypot_ToNumberErr_2() {
  let counter = 0;
  return counter;
}

export function Math_hypot_Math_hypot_Zero_2(): string {
  const out: string[] = [];
  out.push(`${Math.hypot(0)}`);
  out.push(`${Math.hypot(-0)}`);
  out.push(`${Math.hypot(0, 0)}`);
  out.push(`${Math.hypot(0, -0)}`);
  out.push(`${Math.hypot(-0, 0)}`);
  out.push(`${Math.hypot(-0, -0)}`);
  out.push(`${Math.hypot(0, -0, -0)}`);
  return out.join("\n");
}

export function Math_log_S15_8_2_10_A1(): string {
  const out: string[] = [];
  out.push(`${Math.log(NaN)}`);
  return out.join("\n");
}

export function Math_log_S15_8_2_10_A2(): string {
  const out: string[] = [];
  out.push(`${Math.log(-0.000000000000001)}`);
  out.push(`${Math.log(-1)}`);
  out.push(`${Math.log(-Infinity)}`);
  return out.join("\n");
}

export function Math_log_S15_8_2_10_A4(): string {
  const out: string[] = [];
  out.push(`${Math.log(1)}`);
  return out.join("\n");
}

export function Math_log10_Log10_specialVals_1() {
  return Math.log10(-0);
}

export function Math_log10_Log10_specialVals_3() {
  return Math.log10(-0.9);
}

export function Math_log10_Log10_specialVals_4() {
  return Math.log10(NaN);
}

export function Math_log10_Log10_specialVals_5() {
  return Math.log10(-10);
}

export function Math_log10_Log10_specialVals_8() {
  return Math.log10(Number.POSITIVE_INFINITY);
}

export function Math_log10_Log10_specialVals_9() {
  return Math.log10(1);
}

export function Math_log10_Log10_specialVals_10() {
  return Math.log10(10.00);
}

export function Math_log10_Log10_specialVals_11() {
  return Math.log10(100.00);
}

export function Math_log10_Log10_specialVals_12() {
  return Math.log10(1000.00);
}

export function Math_log1p_specific_results(): string {
  const out: string[] = [];
  out.push(`${Math.log1p(NaN)}`);
  out.push(`${Math.log1p(-1.000001)}`);
  out.push(`${Math.log1p(-2)}`);
  out.push(`${Math.log1p(-Infinity)}`);
  out.push(`${Math.log1p(-1)}`);
  out.push(`${Math.log1p(0)}`);
  out.push(`${Math.log1p(-0)}`);
  out.push(`${Math.log1p(Infinity)}`);
  return out.join("\n");
}

export function Math_log2_log2_basicTests_1() {
  return Math.log2(-0);
}

export function Math_log2_log2_basicTests_3() {
  return Math.log2(-0.9);
}

export function Math_log2_log2_basicTests_4() {
  return Math.log2(NaN);
}

export function Math_log2_log2_basicTests_5() {
  return Math.log2(-10);
}

export function Math_log2_log2_basicTests_6() {
  return Math.log2(-Infinity);
}

export function Math_log2_log2_basicTests_9() {
  return Math.log2(Number.POSITIVE_INFINITY);
}

export function Math_log2_log2_basicTests_10() {
  return Math.log2(1);
}

export function Math_log2_log2_basicTests_11() {
  return Math.log2(2.00);
}

export function Math_log2_log2_basicTests_12() {
  return Math.log2(4.00);
}

export function Math_log2_log2_basicTests_13() {
  return Math.log2(8.00);
}

export function Math_max_Math_max_each_element_coerced_1() {
  let valueOf_calls = 0;
  return valueOf_calls;
}

export function Math_max_S15_8_2_11_A2_1() {
  return Math.max(NaN);
}

export function Math_max_zeros(): string {
  const out: string[] = [];
  out.push(`${Math.max(0, 0)}`);
  out.push(`${Math.max(-0, -0)}`);
  out.push(`${Math.max(0, -0)}`);
  out.push(`${Math.max(-0, 0)}`);
  out.push(`${Math.max(0, 0, -0)}`);
  return out.join("\n");
}

export function Math_min_S15_8_2_12_A2_1() {
  return Math.min(NaN);
}

export function Math_min_zeros(): string {
  const out: string[] = [];
  out.push(`${Math.min(0, 0)}`);
  out.push(`${Math.min(-0, -0)}`);
  out.push(`${Math.min(0, -0)}`);
  out.push(`${Math.min(-0, 0)}`);
  out.push(`${Math.min(0, 0, -0)}`);
  return out.join("\n");
}

export function Math_pow_int32_min_exponent(): string {
  const out: string[] = [];
  const INT32_MIN = -2147483648;
  out.push(`${Math.pow(2, INT32_MIN)}`);
  out.push(`${Math.pow(1, INT32_MIN)}`);
  return out.join("\n");
}

export function Math_round_S15_8_2_15_A1(): string {
  const out: string[] = [];
  out.push(`${Math.round(NaN)}`);
  return out.join("\n");
}

export function Math_round_S15_8_2_15_A2(): string {
  const out: string[] = [];
  out.push(`${Math.round(0)}`);
  return out.join("\n");
}

export function Math_round_S15_8_2_15_A3(): string {
  const out: string[] = [];
  out.push(`${Math.round(-0)}`);
  return out.join("\n");
}

export function Math_round_S15_8_2_15_A5(): string {
  const out: string[] = [];
  const x = -Infinity;
  out.push(`${Math.round(x)}`);
  return out.join("\n");
}

export function Math_round_S15_8_2_15_A7(): string {
  const out: string[] = [];
  out.push(`${1 / Math.round(-0.5)}`);
  out.push(`${1 / Math.round(-0.25)}`);
  out.push(`${1 / Math.round(-0)}`);
  let x = 0;
  x = 0.5 - Number.EPSILON / 4;
  out.push(`${1 / Math.round(x)}`);
  x = -(2 / Number.EPSILON - 1);
  out.push(`${Math.round(x)}`);
  x = -(1.5 / Number.EPSILON - 1);
  out.push(`${Math.round(x)}`);
  x = -(1 / Number.EPSILON + 1);
  out.push(`${Math.round(x)}`);
  x = 1 / Number.EPSILON + 1;
  out.push(`${Math.round(x)}`);
  x = 1.5 / Number.EPSILON - 1;
  out.push(`${Math.round(x)}`);
  x = 2 / Number.EPSILON - 1;
  out.push(`${Math.round(x)}`);
  return out.join("\n");
}

export function Math_sign_sign_specialVals(): string {
  const out: string[] = [];
  out.push(`${Math.sign(NaN)}`);
  out.push(`${Math.sign(-0)}`);
  out.push(`${Math.sign(0)}`);
  out.push(`${Math.sign(-0.000001)}`);
  out.push(`${Math.sign(-1)}`);
  out.push(`${Math.sign(-Infinity)}`);
  out.push(`${Math.sign(0.000001)}`);
  out.push(`${Math.sign(1)}`);
  out.push(`${Math.sign(Infinity)}`);
  return out.join("\n");
}

export function Math_sin_S15_8_2_16_A1(): string {
  const out: string[] = [];
  out.push(`${Math.sin(NaN)}`);
  return out.join("\n");
}

export function Math_sin_S15_8_2_16_A4(): string {
  const out: string[] = [];
  out.push(`${Math.sin(Infinity)}`);
  return out.join("\n");
}

export function Math_sin_S15_8_2_16_A5(): string {
  const out: string[] = [];
  out.push(`${Math.sin(-Infinity)}`);
  return out.join("\n");
}

export function Math_sin_zero(): string {
  const out: string[] = [];
  out.push(`${Math.sin(0)}`);
  out.push(`${Math.sin(-0)}`);
  return out.join("\n");
}

export function Math_sinh_sinh_specialVals(): string {
  const out: string[] = [];
  out.push(`${Math.sinh(NaN)}`);
  out.push(`${Math.sinh(Number.NEGATIVE_INFINITY)}`);
  out.push(`${Math.sinh(Number.POSITIVE_INFINITY)}`);
  out.push(`${1 / Math.sinh(-0)}`);
  out.push(`${1 / Math.sinh(0)}`);
  return out.join("\n");
}

export function Math_sqrt_S15_8_2_17_A1(): string {
  const out: string[] = [];
  out.push(`${Math.sqrt(NaN)}`);
  return out.join("\n");
}

export function Math_sqrt_S15_8_2_17_A2(): string {
  const out: string[] = [];
  out.push(`${Math.sqrt(-0.000000000000001)}`);
  out.push(`${Math.sqrt(-1)}`);
  out.push(`${Math.sqrt(-Infinity)}`);
  return out.join("\n");
}

export function Math_sqrt_S15_8_2_17_A3(): string {
  const out: string[] = [];
  out.push(`${Math.sqrt(0)}`);
  return out.join("\n");
}

export function Math_sqrt_S15_8_2_17_A4(): string {
  const out: string[] = [];
  out.push(`${Math.sqrt(-0)}`);
  return out.join("\n");
}

export function Math_sumPrecise_throws_on_non_number_4() {
  let coercions = 0;
  return coercions;
}

export function Math_sumPrecise_throws_on_non_number_13() {
  let nextCalls = 0;
  return nextCalls;
}

export function Math_sumPrecise_throws_on_non_number_14() {
  let returnCalls = 0;
  return returnCalls;
}

export function Math_tan_S15_8_2_18_A1(): string {
  const out: string[] = [];
  out.push(`${Math.tan(NaN)}`);
  return out.join("\n");
}

export function Math_tan_S15_8_2_18_A2(): string {
  const out: string[] = [];
  out.push(`${Math.tan(0)}`);
  return out.join("\n");
}

export function Math_tan_S15_8_2_18_A3(): string {
  const out: string[] = [];
  out.push(`${Math.tan(-0)}`);
  return out.join("\n");
}

export function Math_tan_S15_8_2_18_A4(): string {
  const out: string[] = [];
  out.push(`${Math.tan(Infinity)}`);
  return out.join("\n");
}

export function Math_tan_S15_8_2_18_A5(): string {
  const out: string[] = [];
  out.push(`${Math.tan(-Infinity)}`);
  return out.join("\n");
}

export function Math_tanh_tanh_specialVals(): string {
  const out: string[] = [];
  out.push(`${Math.tanh(NaN)}`);
  out.push(`${Math.tanh(Number.NEGATIVE_INFINITY)}`);
  out.push(`${Math.tanh(Number.POSITIVE_INFINITY)}`);
  out.push(`${1 / Math.tanh(-0)}`);
  out.push(`${1 / Math.tanh(0)}`);
  return out.join("\n");
}

export function Math_trunc_Math_trunc_Infinity(): string {
  const out: string[] = [];
  out.push(`${Math.trunc(Infinity)}`);
  out.push(`${Math.trunc(-Infinity)}`);
  return out.join("\n");
}

export function Math_trunc_Math_trunc_NaN(): string {
  const out: string[] = [];
  out.push(`${Math.trunc(NaN)}`);
  return out.join("\n");
}

export function Math_trunc_Math_trunc_NegDecimal(): string {
  const out: string[] = [];
  out.push(`${Math.trunc(-.9)}`);
  return out.join("\n");
}

export function Math_trunc_Math_trunc_PosDecimal(): string {
  const out: string[] = [];
  out.push(`${Math.trunc(.9)}`);
  return out.join("\n");
}

export function Math_trunc_Math_trunc_Success(): string {
  const out: string[] = [];
  out.push(`${Math.trunc(4578.584949)}`);
  return out.join("\n");
}

export function Math_trunc_Math_trunc_Zero(): string {
  const out: string[] = [];
  out.push(`${Math.trunc(0)}`);
  return out.join("\n");
}

export function Math_trunc_trunc_sampleTests(): string {
  const out: string[] = [];
  out.push(`${1 / Math.trunc(0.02047410048544407)}`);
  out.push(`${1 / Math.trunc(0.00000000000000001)}`);
  out.push(`${1 / Math.trunc(0.9999999999999999)}`);
  out.push(`${1 / Math.trunc(Number.EPSILON)}`);
  out.push(`${1 / Math.trunc(Number.MIN_VALUE)}`);
  out.push(`${1 / Math.trunc(-0.02047410048544407)}`);
  out.push(`${1 / Math.trunc(-0.00000000000000001)}`);
  out.push(`${1 / Math.trunc(-0.9999999999999999)}`);
  out.push(`${1 / Math.trunc(-Number.EPSILON)}`);
  out.push(`${1 / Math.trunc(-Number.MIN_VALUE)}`);
  out.push(`${Math.trunc(Number.MAX_VALUE)}`);
  out.push(`${Math.trunc(10)}`);
  out.push(`${Math.trunc(3.9)}`);
  out.push(`${Math.trunc(4.9)}`);
  out.push(`${Math.trunc(-Number.MAX_VALUE)}`);
  out.push(`${Math.trunc(-10)}`);
  out.push(`${Math.trunc(-3.9)}`);
  out.push(`${Math.trunc(-4.9)}`);
  return out.join("\n");
}

export function Math_trunc_trunc_specialVals(): string {
  const out: string[] = [];
  out.push(`${Math.trunc(Number.NEGATIVE_INFINITY)}`);
  out.push(`${Math.trunc(Number.POSITIVE_INFINITY)}`);
  out.push(`${1 / Math.trunc(-0)}`);
  out.push(`${1 / Math.trunc(0)}`);
  return out.join("\n");
}

export function staging_Math_acosh_exact_1() {
  return Math.acosh(NaN);
}

export function staging_Math_acosh_exact_3() {
  return Math.acosh(Number.MIN_VALUE);
}

export function staging_Math_acosh_exact_5() {
  return Math.acosh(-0);
}

export function staging_Math_acosh_exact_6() {
  return Math.acosh(-Number.MIN_VALUE);
}

export function staging_Math_acosh_exact_7() {
  return Math.acosh(-1);
}

export function staging_Math_acosh_exact_8() {
  return Math.acosh(-Number.MAX_VALUE);
}

export function staging_Math_acosh_exact_9() {
  return Math.acosh(-Infinity);
}

export function staging_Math_acosh_exact_10() {
  return Math.acosh(1);
}

export function staging_Math_acosh_exact_11() {
  return Math.acosh(Number.POSITIVE_INFINITY);
}

export function staging_Math_asinh_exact_1() {
  return Math.asinh(NaN);
}

export function staging_Math_asinh_exact_3() {
  return Math.asinh(-0);
}

export function staging_Math_asinh_exact_4() {
  return Math.asinh(Infinity);
}

export function staging_Math_asinh_exact_5() {
  return Math.asinh(-Infinity);
}

export function staging_Math_atanh_exact_3() {
  return Math.atanh(-Number.MAX_VALUE);
}

export function staging_Math_atanh_exact_6() {
  return Math.atanh(Number.MAX_VALUE);
}

export function staging_Math_atanh_exact_7() {
  return Math.atanh(Infinity);
}

export function staging_Math_atanh_exact_11() {
  return Math.atanh(-0);
}

export function staging_Math_cbrt_approx_1() {
  return Math.cbrt(1);
}

export function staging_Math_cbrt_approx_2() {
  return Math.cbrt(-1);
}

export function staging_Math_cbrt_exact_1() {
  return Math.cbrt(NaN);
}

export function staging_Math_cbrt_exact_3() {
  return Math.cbrt(-0);
}

export function staging_Math_cbrt_exact_4() {
  return Math.cbrt(Infinity);
}

export function staging_Math_cbrt_exact_5() {
  return Math.cbrt(-Infinity);
}

export function staging_Math_cosh_approx_1() {
  return Math.cosh(1000);
}

export function staging_Math_cosh_approx_2() {
  return Math.cosh(Number.MAX_VALUE);
}

export function staging_Math_cosh_exact_1() {
  return Math.cosh(NaN);
}

export function staging_Math_cosh_exact_3() {
  return Math.cosh(-0);
}

export function staging_Math_cosh_exact_4() {
  return Math.cosh(Infinity);
}

export function staging_Math_cosh_exact_5() {
  return Math.cosh(-Infinity);
}

export function staging_Math_exp_exact_1() {
  return Math.exp(NaN);
}

export function staging_Math_exp_exact_3() {
  return Math.exp(-0);
}

export function staging_Math_exp_exact_4() {
  return Math.exp(Infinity);
}

export function staging_Math_exp_exact_5() {
  return Math.exp(-Infinity);
}

export function staging_Math_exp_exact_6() {
  return Math.exp(1);
}

export function staging_Math_exp_exact_7() {
  return Math.exp(-1);
}

export function staging_Math_expm1_exact_1() {
  return Math.expm1(NaN);
}

export function staging_Math_expm1_exact_3() {
  return Math.expm1(-0);
}

export function staging_Math_expm1_exact_4() {
  return Math.expm1(Infinity);
}

export function staging_Math_expm1_exact_5() {
  return Math.expm1(-Infinity);
}

export function staging_Math_f16round_12() {
  const DBL_MIN = Math.pow(2, -1074);
  return DBL_MIN;
}

export function staging_Math_log10_exact_2() {
  return Math.log10(-1e-10);
}

export function staging_Math_log10_exact_3() {
  return Math.log10(-1e-5);
}

export function staging_Math_log10_exact_4() {
  return Math.log10(-1e-1);
}

export function staging_Math_log10_exact_5() {
  return Math.log10(-Number.MIN_VALUE);
}

export function staging_Math_log10_exact_6() {
  return Math.log10(-Number.MAX_VALUE);
}

export function staging_Math_log10_exact_7() {
  return Math.log10(-Infinity);
}

export function staging_Math_log10_exact_11() {
  return Math.log10(Infinity);
}

export function staging_Math_log1p_exact_1() {
  return Math.log1p(NaN);
}

export function staging_Math_log1p_exact_2() {
  return Math.log1p(-1 - 1e-10);
}

export function staging_Math_log1p_exact_3() {
  return Math.log1p(-1 - 1e-5);
}

export function staging_Math_log1p_exact_4() {
  return Math.log1p(-1 - 1e-1);
}

export function staging_Math_log1p_exact_6() {
  return Math.log1p(-1);
}

export function staging_Math_log1p_exact_8() {
  return Math.log1p(-0);
}

export function staging_Math_log1p_exact_9() {
  return Math.log1p(Infinity);
}

export function staging_Math_log2_exact_2() {
  return Math.log2(-1e-10);
}

export function staging_Math_log2_exact_3() {
  return Math.log2(-1e-5);
}

export function staging_Math_log2_exact_4() {
  return Math.log2(-1e-1);
}

export function staging_Math_log2_exact_5() {
  return Math.log2(-Number.MIN_VALUE);
}

export function staging_Math_log2_exact_6() {
  return Math.log2(-Number.MAX_VALUE);
}

export function staging_Math_log2_exact_11() {
  return Math.log2(Infinity);
}

export function staging_Math_sign_1() {
  return Math.sign(NaN);
}

export function staging_Math_sign_2() {
  return Math.sign(-0);
}

export function staging_Math_sign_4() {
  return Math.sign(-Number.MIN_VALUE);
}

export function staging_Math_sign_5() {
  return Math.sign(-Number.MAX_VALUE);
}

export function staging_Math_sign_6() {
  return Math.sign(-Infinity);
}

export function staging_Math_sign_7() {
  return Math.sign(-1e-300);
}

export function staging_Math_sign_8() {
  return Math.sign(-0x80000000);
}

export function staging_Math_sign_9() {
  return Math.sign(Number.MIN_VALUE);
}

export function staging_Math_sign_10() {
  return Math.sign(Number.MAX_VALUE);
}

export function staging_Math_sign_11() {
  return Math.sign(Infinity);
}

export function staging_Math_sign_13() {
  return Math.sign(0x80000000);
}

export function staging_Math_sign_14() {
  return Math.sign(0xffffffff);
}

export function staging_Math_sinh_approx_1() {
  return Math.sinh(1000);
}

export function staging_Math_sinh_approx_2() {
  return Math.sinh(Number.MAX_VALUE);
}

export function staging_Math_sinh_exact_1() {
  return Math.sinh(NaN);
}

export function staging_Math_sinh_exact_3() {
  return Math.sinh(-0);
}

export function staging_Math_sinh_exact_4() {
  return Math.sinh(Infinity);
}

export function staging_Math_sinh_exact_5() {
  return Math.sinh(-Infinity);
}

export function staging_Math_tanh_approx_1() {
  return Math.tanh(1e300);
}

export function staging_Math_tanh_exact_1() {
  return Math.tanh(NaN);
}

export function staging_Math_tanh_exact_3() {
  return Math.tanh(-0);
}

export function staging_Math_tanh_exact_4() {
  return Math.tanh(Number.POSITIVE_INFINITY);
}

export function staging_Math_tanh_exact_5() {
  return Math.tanh(Number.NEGATIVE_INFINITY);
}

export function staging_Math_trunc_1() {
  return Math.trunc(NaN);
}

export function staging_Math_trunc_2() {
  return Math.trunc(-0);
}

export function staging_Math_trunc_4() {
  return Math.trunc(Infinity);
}

export function staging_Math_trunc_5() {
  return Math.trunc(-Infinity);
}

export function staging_Math_trunc_6() {
  return Math.trunc(Number.MIN_VALUE);
}

export function staging_Math_trunc_9() {
  const MAX_NONINTEGER_VALUE       = 4503599627370495.5;
  const TRUNC_MAX_NONINTEGER_VALUE = 4503599627370495;
  return Math.trunc(MAX_NONINTEGER_VALUE);
}

export function staging_Math_trunc_10() {
  return Math.trunc(Number.MAX_VALUE);
}

export function staging_Math_trunc_11() {
  return Math.trunc(-Number.MIN_VALUE);
}

export function staging_Math_trunc_14() {
  const MAX_NONINTEGER_VALUE       = 4503599627370495.5;
  const TRUNC_MAX_NONINTEGER_VALUE = 4503599627370495;
  return Math.trunc(-MAX_NONINTEGER_VALUE);
}

export function staging_Math_trunc_15() {
  return Math.trunc(-Number.MAX_VALUE);
}

export function staging_Math_trunc_16() {
  return Math.trunc(1e40 + 0.5);
}

export function staging_Math_trunc_17() {
  return Math.trunc(1e300);
}

export function staging_Math_trunc_18() {
  return Math.trunc(-1e300);
}

export function staging_Math_trunc_19() {
  return Math.trunc(1e-300);
}

export function staging_Math_trunc_20() {
  return Math.trunc(-1e-300);
}

export function staging_Math_trunc_22() {
  return Math.trunc(-0.9999);
}
