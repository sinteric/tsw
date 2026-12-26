export function Number_EPSILON_1() {
  return Number.EPSILON > 0;
}

export function Number_EPSILON_2() {
  return Number.EPSILON < 0.000001;
}

export function Number_MAX_VALUE_S15_7_3_2_A2_1() {
  const x = Number.MAX_VALUE;
  return Number.MAX_VALUE;
}

export function Number_MAX_VALUE_value_2() {
  return Number.MAX_VALUE > 0;
}

export function Number_MAX_VALUE_value_3() {
  return Number.MAX_VALUE > Number.MAX_SAFE_INTEGER;
}

export function Number_MAX_VALUE_value_4() {
  return Number.MAX_VALUE < Infinity;
}

export function Number_MAX_VALUE_value_5() {
  return Number.MAX_VALUE * 2;
}

export function Number_MAX_VALUE_value_6() {
  return Number.MAX_VALUE;
}

export function Number_MIN_VALUE_S15_7_3_3_A2_1() {
  const x = Number.MIN_VALUE;
  return Number.MIN_VALUE;
}

export function Number_MIN_VALUE_value_2() {
  return Number.MIN_VALUE > 0;
}

export function Number_MIN_VALUE_value_3() {
  return Number.MIN_VALUE < Number.EPSILON;
}

export function Number_MIN_VALUE_value_4() {
  return Number.MIN_VALUE / 2;
}

export function Number_NEGATIVE_INFINITY_S15_7_3_5_A1(): string {
  const out: string[] = [];
  out.push(`${Number.isFinite(Number.NEGATIVE_INFINITY)}`);
  return out.join("\n");
}

export function Number_NEGATIVE_INFINITY_S15_7_3_5_A2_1() {
  return !Number.isFinite(Number.NEGATIVE_INFINITY);
}

export function Number_NEGATIVE_INFINITY_value(): string {
  const out: string[] = [];
  out.push(`${Number.NEGATIVE_INFINITY}`);
  return out.join("\n");
}

export function Number_NaN_1() {
  return Number.NaN;
}

export function Number_POSITIVE_INFINITY_S15_7_3_6_A1(): string {
  const out: string[] = [];
  out.push(`${Number.isFinite(Number.POSITIVE_INFINITY)}`);
  return out.join("\n");
}

export function Number_POSITIVE_INFINITY_S15_7_3_6_A2_1() {
  return !Number.isFinite(Number.POSITIVE_INFINITY);
}

export function Number_POSITIVE_INFINITY_value(): string {
  const out: string[] = [];
  out.push(`${Number.POSITIVE_INFINITY}`);
  return out.join("\n");
}

export function Number_S9_3_A4_1_T1(): string {
  const out: string[] = [];
  out.push(`${toF64(13)}`);
  out.push(`${toF64(-13)}`);
  out.push(`${toF64(1.3)}`);
  out.push(`${toF64(-1.3)}`);
  return out.join("\n");
}

export function Number_S9_3_A4_2_T1_1() {
  return toF64(NaN);
}

export function Number_S9_3_A4_2_T1_3() {
  return toF64(-0);
}

export function Number_S9_3_A4_2_T1_4() {
  return toF64(Number.POSITIVE_INFINITY);
}

export function Number_S9_3_A4_2_T1_5() {
  return toF64(Number.NEGATIVE_INFINITY);
}

export function Number_S9_3_A4_2_T1_6() {
  return toF64(Number.MAX_VALUE);
}

export function Number_S9_3_A4_2_T1_7() {
  return toF64(Number.MIN_VALUE);
}

export function Number_isFinite_finite_numbers(): string {
  const out: string[] = [];
  out.push(`${Number.isFinite(-10)}`);
  out.push(`${Number.isFinite(-0)}`);
  out.push(`${Number.isFinite(0)}`);
  out.push(`${Number.isFinite(10)}`);
  out.push(`${Number.isFinite(1e10)}`);
  out.push(`${Number.isFinite(10.10)}`);
  out.push(`${Number.isFinite(9007199254740991)}`);
  out.push(`${Number.isFinite(-9007199254740991)}`);
  out.push(`${Number.isFinite(Number.MAX_VALUE)}`);
  return out.join("\n");
}

export function Number_isFinite_infinity(): string {
  const out: string[] = [];
  out.push(`${Number.isFinite(Infinity)}`);
  out.push(`${Number.isFinite(-Infinity)}`);
  return out.join("\n");
}

export function Number_isFinite_nan(): string {
  const out: string[] = [];
  out.push(`${Number.isFinite(NaN)}`);
  return out.join("\n");
}

export function Number_isInteger_infinity(): string {
  const out: string[] = [];
  out.push(`${Number.isInteger(Infinity)}`);
  out.push(`${Number.isInteger(-Infinity)}`);
  return out.join("\n");
}

export function Number_isInteger_integers(): string {
  const out: string[] = [];
  out.push(`${Number.isInteger(478)}`);
  out.push(`${Number.isInteger(-0)}`);
  out.push(`${Number.isInteger(0)}`);
  out.push(`${Number.isInteger(-1)}`);
  out.push(`${Number.isInteger(9007199254740991)}`);
  out.push(`${Number.isInteger(-9007199254740991)}`);
  out.push(`${Number.isInteger(9007199254740992)}`);
  out.push(`${Number.isInteger(-9007199254740992)}`);
  return out.join("\n");
}

export function Number_isInteger_nan(): string {
  const out: string[] = [];
  out.push(`${Number.isInteger(NaN)}`);
  return out.join("\n");
}

export function Number_isInteger_non_integers(): string {
  const out: string[] = [];
  out.push(`${Number.isInteger(6.75)}`);
  out.push(`${Number.isInteger(0.000001)}`);
  out.push(`${Number.isInteger(-0.000001)}`);
  out.push(`${Number.isInteger(11e-1)}`);
  return out.join("\n");
}

export function Number_isNaN_nan(): string {
  const out: string[] = [];
  out.push(`${Number.isNaN(NaN)}`);
  return out.join("\n");
}

export function Number_isNaN_not_nan(): string {
  const out: string[] = [];
  out.push(`${Number.isNaN(0)}`);
  out.push(`${Number.isNaN(-0)}`);
  out.push(`${Number.isNaN(1)}`);
  out.push(`${Number.isNaN(-1)}`);
  out.push(`${Number.isNaN(1.1)}`);
  out.push(`${Number.isNaN(1e10)}`);
  out.push(`${Number.isNaN(Infinity)}`);
  out.push(`${Number.isNaN(-Infinity)}`);
  return out.join("\n");
}

export function Number_isSafeInteger_infinity(): string {
  const out: string[] = [];
  out.push(`${Number.isSafeInteger(Infinity)}`);
  out.push(`${Number.isSafeInteger(-Infinity)}`);
  return out.join("\n");
}

export function Number_isSafeInteger_nan(): string {
  const out: string[] = [];
  out.push(`${Number.isSafeInteger(NaN)}`);
  return out.join("\n");
}

export function Number_isSafeInteger_not_integer(): string {
  const out: string[] = [];
  out.push(`${Number.isSafeInteger(1.1)}`);
  out.push(`${Number.isSafeInteger(0.000001)}`);
  out.push(`${Number.isSafeInteger(-0.000001)}`);
  out.push(`${Number.isSafeInteger(11e-1)}`);
  return out.join("\n");
}

export function Number_isSafeInteger_not_safe_integer(): string {
  const out: string[] = [];
  out.push(`${Number.isSafeInteger(9007199254740992)}`);
  out.push(`${Number.isSafeInteger(-9007199254740992)}`);
  return out.join("\n");
}

export function Number_isSafeInteger_safe_integers(): string {
  const out: string[] = [];
  out.push(`${Number.isSafeInteger(1)}`);
  out.push(`${Number.isSafeInteger(-0)}`);
  out.push(`${Number.isSafeInteger(0)}`);
  out.push(`${Number.isSafeInteger(-1)}`);
  out.push(`${Number.isSafeInteger(9007199254740991)}`);
  out.push(`${Number.isSafeInteger(-9007199254740991)}`);
  return out.join("\n");
}

export function Number_prototype_toExponential_nan_1() {
  return NaN.toExponential(toI64(Infinity));
}

export function Number_prototype_toExponential_range_1() {
  return (3).toExponential(0);
}

export function Number_prototype_toExponential_range_3() {
  return (3).toExponential(100);
}

export function Number_prototype_toExponential_return_values(): string {
  const out: string[] = [];
  out.push(`${(123.456).toExponential(0)}`);
  out.push(`${(123.456).toExponential(1)}`);
  out.push(`${(123.456).toExponential(2)}`);
  out.push(`${(123.456).toExponential(3)}`);
  out.push(`${(123.456).toExponential(4)}`);
  out.push(`${(123.456).toExponential(5)}`);
  out.push(`${(123.456).toExponential(6)}`);
  out.push(`${(123.456).toExponential(7)}`);
  out.push(`${(123.456).toExponential(17)}`);
  out.push(`${(123.456).toExponential(20)}`);
  out.push(`${(-123.456).toExponential(0)}`);
  out.push(`${(-123.456).toExponential(1)}`);
  out.push(`${(-123.456).toExponential(2)}`);
  out.push(`${(-123.456).toExponential(3)}`);
  out.push(`${(-123.456).toExponential(4)}`);
  out.push(`${(-123.456).toExponential(5)}`);
  out.push(`${(-123.456).toExponential(6)}`);
  out.push(`${(-123.456).toExponential(7)}`);
  out.push(`${(-123.456).toExponential(17)}`);
  out.push(`${(-123.456).toExponential(20)}`);
  out.push(`${(0.0001).toExponential(0)}`);
  out.push(`${(0.0001).toExponential(1)}`);
  out.push(`${(0.0001).toExponential(2)}`);
  out.push(`${(0.0001).toExponential(3)}`);
  out.push(`${(0.0001).toExponential(4)}`);
  out.push(`${(0.0001).toExponential(16)}`);
  out.push(`${(0.0001).toExponential(17)}`);
  out.push(`${(0.0001).toExponential(18)}`);
  out.push(`${(0.0001).toExponential(19)}`);
  out.push(`${(0.0001).toExponential(20)}`);
  out.push(`${(0.9999).toExponential(0)}`);
  out.push(`${(0.9999).toExponential(1)}`);
  out.push(`${(0.9999).toExponential(2)}`);
  out.push(`${(0.9999).toExponential(3)}`);
  out.push(`${(0.9999).toExponential(4)}`);
  out.push(`${(0.9999).toExponential(16)}`);
  out.push(`${(0.9999).toExponential(17)}`);
  out.push(`${(0.9999).toExponential(18)}`);
  out.push(`${(0.9999).toExponential(19)}`);
  out.push(`${(0.9999).toExponential(20)}`);
  out.push(`${(25).toExponential(0)}`);
  out.push(`${(12345).toExponential(3)}`);
  return out.join("\n");
}

export function Number_prototype_toExponential_this_is_0_fractiondigits_is_0_2() {
  return (0).toExponential(0);
}

export function Number_prototype_toExponential_this_is_0_fractiondigits_is_0_3() {
  return (-0).toExponential(0);
}

export function Number_prototype_toExponential_this_is_0_fractiondigits_is_not_0(): string {
  const out: string[] = [];
  out.push(`${(0).toExponential(1)}`);
  out.push(`${(0).toExponential(2)}`);
  out.push(`${(0).toExponential(7)}`);
  out.push(`${(0).toExponential(20)}`);
  out.push(`${(-0).toExponential(1)}`);
  out.push(`${(-0).toExponential(2)}`);
  out.push(`${(-0).toExponential(7)}`);
  out.push(`${(-0).toExponential(20)}`);
  out.push(`${(0.0).toExponential(4)}`);
  out.push(`${(-0.0).toExponential(4)}`);
  return out.join("\n");
}

export function Number_prototype_toExponential_tointeger_fractiondigits_7() {
  return (123.456).toExponential(toI64(NaN));
}

export function Number_prototype_toExponential_tointeger_fractiondigits_14() {
  return (0).toExponential();
}

export function Number_prototype_toExponential_undefined_fractiondigits_2() {
  return (123.456).toExponential();
}

export function Number_prototype_toExponential_undefined_fractiondigits_3() {
  return (123.456).toExponential(0);
}

export function Number_prototype_toExponential_undefined_fractiondigits_5() {
  return (1.1e-32).toExponential();
}

export function Number_prototype_toExponential_undefined_fractiondigits_6() {
  return (1.1e-32).toExponential(0);
}

export function Number_prototype_toExponential_undefined_fractiondigits_8() {
  return (100).toExponential();
}

export function Number_prototype_toExponential_undefined_fractiondigits_9() {
  return (100).toExponential(0);
}

export function Number_prototype_toFixed_S15_7_4_5_A1_3_T02_2() {
  return Number.NaN.toFixed(0);
}

export function Number_prototype_toFixed_S15_7_4_5_A1_3_T02_3() {
  return Number.NaN.toFixed(1);
}

export function Number_prototype_toFixed_exactness_1() {
  return (1000000000000000128).toString();
}

export function Number_prototype_toFixed_exactness_2() {
  return (1000000000000000128).toFixed(0);
}

export function Number_prototype_toPrecision_exponential_1() {
  return (10).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_2() {
  return (11).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_3() {
  return (17).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_4() {
  return (19).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_5() {
  return (20).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_6() {
  return (100).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_7() {
  return (1000).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_8() {
  return (10000).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_9() {
  return (100000).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_10() {
  return (100).toPrecision(2);
}

export function Number_prototype_toPrecision_exponential_11() {
  return (1000).toPrecision(2);
}

export function Number_prototype_toPrecision_exponential_12() {
  return (10000).toPrecision(2);
}

export function Number_prototype_toPrecision_exponential_13() {
  return (100000).toPrecision(2);
}

export function Number_prototype_toPrecision_exponential_14() {
  return (1000).toPrecision(3);
}

export function Number_prototype_toPrecision_exponential_15() {
  return (10000).toPrecision(3);
}

export function Number_prototype_toPrecision_exponential_16() {
  return (100000).toPrecision(3);
}

export function Number_prototype_toPrecision_exponential_17() {
  return (42).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_18() {
  return (-42).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_19() {
  return (1.2345e+27).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_20() {
  return (1.2345e+27).toPrecision(2);
}

export function Number_prototype_toPrecision_exponential_21() {
  return (1.2345e+27).toPrecision(3);
}

export function Number_prototype_toPrecision_exponential_22() {
  return (1.2345e+27).toPrecision(4);
}

export function Number_prototype_toPrecision_exponential_23() {
  return (1.2345e+27).toPrecision(5);
}

export function Number_prototype_toPrecision_exponential_24() {
  return (1.2345e+27).toPrecision(6);
}

export function Number_prototype_toPrecision_exponential_25() {
  return (1.2345e+27).toPrecision(7);
}

export function Number_prototype_toPrecision_exponential_26() {
  return (1.2345e+27).toPrecision(16);
}

export function Number_prototype_toPrecision_exponential_27() {
  return (1.2345e+27).toPrecision(17);
}

export function Number_prototype_toPrecision_exponential_28() {
  return (1.2345e+27).toPrecision(18);
}

export function Number_prototype_toPrecision_exponential_29() {
  return (1.2345e+27).toPrecision(19);
}

export function Number_prototype_toPrecision_exponential_30() {
  return (1.2345e+27).toPrecision(20);
}

export function Number_prototype_toPrecision_exponential_31() {
  return (1.2345e+27).toPrecision(21);
}

export function Number_prototype_toPrecision_exponential_32() {
  return (-1.2345e+27).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_33() {
  return (-1.2345e+27).toPrecision(2);
}

export function Number_prototype_toPrecision_exponential_34() {
  return (-1.2345e+27).toPrecision(3);
}

export function Number_prototype_toPrecision_exponential_35() {
  return (-1.2345e+27).toPrecision(4);
}

export function Number_prototype_toPrecision_exponential_36() {
  return (-1.2345e+27).toPrecision(5);
}

export function Number_prototype_toPrecision_exponential_37() {
  return (-1.2345e+27).toPrecision(6);
}

export function Number_prototype_toPrecision_exponential_38() {
  return (-1.2345e+27).toPrecision(7);
}

export function Number_prototype_toPrecision_exponential_39() {
  return (-1.2345e+27).toPrecision(16);
}

export function Number_prototype_toPrecision_exponential_40() {
  return (-1.2345e+27).toPrecision(17);
}

export function Number_prototype_toPrecision_exponential_41() {
  return (-1.2345e+27).toPrecision(18);
}

export function Number_prototype_toPrecision_exponential_42() {
  return (-1.2345e+27).toPrecision(19);
}

export function Number_prototype_toPrecision_exponential_43() {
  return (-1.2345e+27).toPrecision(20);
}

export function Number_prototype_toPrecision_exponential_44() {
  return (-1.2345e+27).toPrecision(21);
}

export function Number_prototype_toPrecision_exponential_71() {
  return (0.00000001).toPrecision(1);
}

export function Number_prototype_toPrecision_exponential_72() {
  return (-0.00000001).toPrecision(1);
}

export function Number_prototype_toPrecision_nan_5() {
  let calls = 0;
  calls = 0;
  return calls;
}

export function Number_prototype_toPrecision_range_1() {
  return (3).toPrecision(1);
}

export function Number_prototype_toPrecision_range_4() {
  return (3).toPrecision(100);
}

export function Number_prototype_toPrecision_return_values(): string {
  const out: string[] = [];
  out.push(`${(7).toPrecision(1)}`);
  out.push(`${(7).toPrecision(2)}`);
  out.push(`${(7).toPrecision(3)}`);
  out.push(`${(7).toPrecision(19)}`);
  out.push(`${(7).toPrecision(20)}`);
  out.push(`${(7).toPrecision(21)}`);
  out.push(`${(-7).toPrecision(1)}`);
  out.push(`${(-7).toPrecision(2)}`);
  out.push(`${(-7).toPrecision(3)}`);
  out.push(`${(-7).toPrecision(19)}`);
  out.push(`${(-7).toPrecision(20)}`);
  out.push(`${(-7).toPrecision(21)}`);
  out.push(`${(10).toPrecision(2)}`);
  out.push(`${(11).toPrecision(2)}`);
  out.push(`${(17).toPrecision(2)}`);
  out.push(`${(19).toPrecision(2)}`);
  out.push(`${(20).toPrecision(2)}`);
  out.push(`${(-10).toPrecision(2)}`);
  out.push(`${(-11).toPrecision(2)}`);
  out.push(`${(-17).toPrecision(2)}`);
  out.push(`${(-19).toPrecision(2)}`);
  out.push(`${(-20).toPrecision(2)}`);
  out.push(`${(42).toPrecision(2)}`);
  out.push(`${(-42).toPrecision(2)}`);
  out.push(`${(100).toPrecision(3)}`);
  out.push(`${(100).toPrecision(7)}`);
  out.push(`${(1000).toPrecision(7)}`);
  out.push(`${(10000).toPrecision(7)}`);
  out.push(`${(100000).toPrecision(7)}`);
  out.push(`${(0.000001).toPrecision(1)}`);
  out.push(`${(0.000001).toPrecision(2)}`);
  out.push(`${(0.000001).toPrecision(3)}`);
  return out.join("\n");
}

export function Number_prototype_toPrecision_this_is_0_precision_is_1_2() {
  return (-0).toPrecision(1);
}

export function Number_prototype_toPrecision_this_is_0_precision_is_gter_than_1(): string {
  const out: string[] = [];
  out.push(`${(0).toPrecision(2)}`);
  out.push(`${(0).toPrecision(7)}`);
  out.push(`${(0).toPrecision(21)}`);
  out.push(`${(-0).toPrecision(2)}`);
  out.push(`${(-0).toPrecision(7)}`);
  out.push(`${(-0).toPrecision(21)}`);
  return out.join("\n");
}

export function Number_prototype_toString_a_z(): string {
  const out: string[] = [];
  for (let radix = 11; radix <= 36; radix++) {
  for (let i = 10; i < radix; i++) {
    out.push(`${i.toString(radix)}`);
  }
}
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_default_radix(): string {
  const out: string[] = [];
  out.push(`${0..toString()}`);
  out.push(`${1..toString()}`);
  out.push(`${NaN.toString()}`);
  out.push(`${Infinity.toString()}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_10(): string {
  const out: string[] = [];
  out.push(`${0..toString(10)}`);
  out.push(`${1..toString(10)}`);
  out.push(`${NaN.toString(10)}`);
  out.push(`${Infinity.toString(10)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_11(): string {
  const out: string[] = [];
  out.push(`${0..toString(11)}`);
  out.push(`${1..toString(11)}`);
  out.push(`${NaN.toString(11)}`);
  out.push(`${Infinity.toString(11)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_12(): string {
  const out: string[] = [];
  out.push(`${0..toString(12)}`);
  out.push(`${1..toString(12)}`);
  out.push(`${NaN.toString(12)}`);
  out.push(`${Infinity.toString(12)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_13(): string {
  const out: string[] = [];
  out.push(`${0..toString(13)}`);
  out.push(`${1..toString(13)}`);
  out.push(`${NaN.toString(13)}`);
  out.push(`${Infinity.toString(13)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_14(): string {
  const out: string[] = [];
  out.push(`${0..toString(14)}`);
  out.push(`${1..toString(14)}`);
  out.push(`${NaN.toString(14)}`);
  out.push(`${Infinity.toString(14)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_15(): string {
  const out: string[] = [];
  out.push(`${0..toString(15)}`);
  out.push(`${1..toString(15)}`);
  out.push(`${NaN.toString(15)}`);
  out.push(`${Infinity.toString(15)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_16(): string {
  const out: string[] = [];
  out.push(`${0..toString(16)}`);
  out.push(`${1..toString(16)}`);
  out.push(`${NaN.toString(16)}`);
  out.push(`${Infinity.toString(16)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_17(): string {
  const out: string[] = [];
  out.push(`${0..toString(17)}`);
  out.push(`${1..toString(17)}`);
  out.push(`${NaN.toString(17)}`);
  out.push(`${Infinity.toString(17)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_18(): string {
  const out: string[] = [];
  out.push(`${0..toString(18)}`);
  out.push(`${1..toString(18)}`);
  out.push(`${NaN.toString(18)}`);
  out.push(`${Infinity.toString(18)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_19(): string {
  const out: string[] = [];
  out.push(`${0..toString(19)}`);
  out.push(`${1..toString(19)}`);
  out.push(`${NaN.toString(19)}`);
  out.push(`${Infinity.toString(19)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_2(): string {
  const out: string[] = [];
  out.push(`${0..toString(2)}`);
  out.push(`${1..toString(2)}`);
  out.push(`${NaN.toString(2)}`);
  out.push(`${Infinity.toString(2)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_20(): string {
  const out: string[] = [];
  out.push(`${0..toString(20)}`);
  out.push(`${1..toString(20)}`);
  out.push(`${NaN.toString(20)}`);
  out.push(`${Infinity.toString(20)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_21(): string {
  const out: string[] = [];
  out.push(`${0..toString(21)}`);
  out.push(`${1..toString(21)}`);
  out.push(`${NaN.toString(21)}`);
  out.push(`${Infinity.toString(21)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_22(): string {
  const out: string[] = [];
  out.push(`${0..toString(22)}`);
  out.push(`${1..toString(22)}`);
  out.push(`${NaN.toString(22)}`);
  out.push(`${Infinity.toString(22)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_23(): string {
  const out: string[] = [];
  out.push(`${0..toString(23)}`);
  out.push(`${1..toString(23)}`);
  out.push(`${NaN.toString(23)}`);
  out.push(`${Infinity.toString(23)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_24(): string {
  const out: string[] = [];
  out.push(`${0..toString(24)}`);
  out.push(`${1..toString(24)}`);
  out.push(`${NaN.toString(24)}`);
  out.push(`${Infinity.toString(24)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_25(): string {
  const out: string[] = [];
  out.push(`${0..toString(25)}`);
  out.push(`${1..toString(25)}`);
  out.push(`${NaN.toString(25)}`);
  out.push(`${Infinity.toString(25)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_26(): string {
  const out: string[] = [];
  out.push(`${0..toString(26)}`);
  out.push(`${1..toString(26)}`);
  out.push(`${NaN.toString(26)}`);
  out.push(`${Infinity.toString(26)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_27(): string {
  const out: string[] = [];
  out.push(`${0..toString(27)}`);
  out.push(`${1..toString(27)}`);
  out.push(`${NaN.toString(27)}`);
  out.push(`${Infinity.toString(27)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_28(): string {
  const out: string[] = [];
  out.push(`${0..toString(28)}`);
  out.push(`${1..toString(28)}`);
  out.push(`${NaN.toString(28)}`);
  out.push(`${Infinity.toString(28)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_29(): string {
  const out: string[] = [];
  out.push(`${0..toString(29)}`);
  out.push(`${1..toString(29)}`);
  out.push(`${NaN.toString(29)}`);
  out.push(`${Infinity.toString(29)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_3(): string {
  const out: string[] = [];
  out.push(`${0..toString(3)}`);
  out.push(`${1..toString(3)}`);
  out.push(`${NaN.toString(3)}`);
  out.push(`${Infinity.toString(3)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_30(): string {
  const out: string[] = [];
  out.push(`${0..toString(30)}`);
  out.push(`${1..toString(30)}`);
  out.push(`${NaN.toString(30)}`);
  out.push(`${Infinity.toString(30)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_31(): string {
  const out: string[] = [];
  out.push(`${0..toString(31)}`);
  out.push(`${1..toString(31)}`);
  out.push(`${NaN.toString(31)}`);
  out.push(`${Infinity.toString(31)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_32(): string {
  const out: string[] = [];
  out.push(`${0..toString(32)}`);
  out.push(`${1..toString(32)}`);
  out.push(`${NaN.toString(32)}`);
  out.push(`${Infinity.toString(32)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_33(): string {
  const out: string[] = [];
  out.push(`${0..toString(33)}`);
  out.push(`${1..toString(33)}`);
  out.push(`${NaN.toString(33)}`);
  out.push(`${Infinity.toString(33)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_34(): string {
  const out: string[] = [];
  out.push(`${0..toString(34)}`);
  out.push(`${1..toString(34)}`);
  out.push(`${NaN.toString(34)}`);
  out.push(`${Infinity.toString(34)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_35(): string {
  const out: string[] = [];
  out.push(`${0..toString(35)}`);
  out.push(`${1..toString(35)}`);
  out.push(`${NaN.toString(35)}`);
  out.push(`${Infinity.toString(35)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_36(): string {
  const out: string[] = [];
  out.push(`${0..toString(36)}`);
  out.push(`${1..toString(36)}`);
  out.push(`${NaN.toString(36)}`);
  out.push(`${Infinity.toString(36)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_4(): string {
  const out: string[] = [];
  out.push(`${0..toString(4)}`);
  out.push(`${1..toString(4)}`);
  out.push(`${NaN.toString(4)}`);
  out.push(`${Infinity.toString(4)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_5(): string {
  const out: string[] = [];
  out.push(`${0..toString(5)}`);
  out.push(`${1..toString(5)}`);
  out.push(`${NaN.toString(5)}`);
  out.push(`${Infinity.toString(5)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_6(): string {
  const out: string[] = [];
  out.push(`${0..toString(6)}`);
  out.push(`${1..toString(6)}`);
  out.push(`${NaN.toString(6)}`);
  out.push(`${Infinity.toString(6)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_7(): string {
  const out: string[] = [];
  out.push(`${0..toString(7)}`);
  out.push(`${1..toString(7)}`);
  out.push(`${NaN.toString(7)}`);
  out.push(`${Infinity.toString(7)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_8(): string {
  const out: string[] = [];
  out.push(`${0..toString(8)}`);
  out.push(`${1..toString(8)}`);
  out.push(`${NaN.toString(8)}`);
  out.push(`${Infinity.toString(8)}`);
  return out.join("\n");
}

export function Number_prototype_toString_numeric_literal_tostring_radix_9(): string {
  const out: string[] = [];
  out.push(`${0..toString(9)}`);
  out.push(`${1..toString(9)}`);
  out.push(`${NaN.toString(9)}`);
  out.push(`${Infinity.toString(9)}`);
  return out.join("\n");
}

export function staging_Number_15_7_3_7_EPSILON_1() {
  return Number.EPSILON;
}

export function staging_Number_20_1_2_10_MIN_SAFE_INTEGER_1() {
  return Number.MIN_SAFE_INTEGER;
}

export function staging_Number_20_1_2_6_MAX_SAFE_INTEGER_1() {
  return Number.MAX_SAFE_INTEGER;
}

export function staging_Number_20_1_3_2_toExponential_8() {
  let x = 10;
  return x;
}

export function staging_Number_isSafeInteger_01_3() {
  return Number.isSafeInteger(NaN);
}

export function staging_Number_isSafeInteger_01_5() {
  return Number.isSafeInteger(-Infinity);
}

export function staging_Number_isSafeInteger_01_6() {
  return Number.isSafeInteger(-1);
}

export function staging_Number_isSafeInteger_01_8() {
  return Number.isSafeInteger(-0);
}

export function staging_Number_isSafeInteger_01_9() {
  return Number.isSafeInteger(1);
}

export function staging_Number_isSafeInteger_01_10() {
  return Number.isSafeInteger(3.2);
}

export function staging_Number_isSafeInteger_01_11() {
  return Number.isSafeInteger(Math.pow(2, 53) - 2);
}

export function staging_Number_isSafeInteger_01_12() {
  return Number.isSafeInteger(Math.pow(2, 53) - 1);
}

export function staging_Number_isSafeInteger_01_13() {
  return Number.isSafeInteger(Math.pow(2, 53));
}

export function staging_Number_isSafeInteger_01_14() {
  return Number.isSafeInteger(Math.pow(2, 53) + 1);
}

export function staging_Number_isSafeInteger_01_15() {
  return Number.isSafeInteger(Math.pow(2, 53) + 2);
}

export function staging_Number_isSafeInteger_01_16() {
  return Number.isSafeInteger(-Math.pow(2, 53) - 2);
}

export function staging_Number_isSafeInteger_01_17() {
  return Number.isSafeInteger(-Math.pow(2, 53) - 1);
}

export function staging_Number_isSafeInteger_01_18() {
  return Number.isSafeInteger(-Math.pow(2, 53));
}

export function staging_Number_isSafeInteger_01_19() {
  return Number.isSafeInteger(-Math.pow(2, 53) + 1);
}

export function staging_Number_isSafeInteger_01_20() {
  return Number.isSafeInteger(-Math.pow(2, 53) + 2);
}
