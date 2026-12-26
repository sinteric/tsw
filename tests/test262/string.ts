export function String_S15_5_1_1_A1_T10_2() {
  let own_str = String(1);
  return own_str;
}

export function String_S15_5_1_1_A1_T10_4() {
  let own_str = String(1);
  own_str = String(-1);
  return own_str;
}

export function String_S15_5_1_1_A1_T11_2() {
  let own_str = String(1 / 0);
  return own_str;
}

export function String_S15_5_1_1_A1_T11_4() {
  let own_str = String(1 / 0);
  own_str = String(-1 / 0);
  return own_str;
}

export function String_S15_5_1_1_A1_T11_6() {
  let own_str = String(1 / 0);
  own_str = String(-1 / 0);
  own_str = String(Infinity);
  return own_str;
}

export function String_S15_5_1_1_A1_T11_8() {
  let own_str = String(1 / 0);
  own_str = String(-1 / 0);
  own_str = String(Infinity);
  own_str = String(-Infinity);
  return own_str;
}

export function String_S15_5_1_1_A1_T11_10() {
  let own_str = String(1 / 0);
  own_str = String(-1 / 0);
  own_str = String(Infinity);
  own_str = String(-Infinity);
  own_str = String(Number.POSITIVE_INFINITY);
  return own_str;
}

export function String_S15_5_1_1_A1_T11_12() {
  let own_str = String(1 / 0);
  own_str = String(-1 / 0);
  own_str = String(Infinity);
  own_str = String(-Infinity);
  own_str = String(Number.POSITIVE_INFINITY);
  own_str = String(Number.NEGATIVE_INFINITY);
  return own_str;
}

export function String_S15_5_1_1_A1_T13_2() {
  let own_str = String(true);
  return own_str;
}

export function String_S15_5_1_1_A1_T13_4() {
  let own_str = String(true);
  own_str = String(false);
  return own_str;
}

export function String_S15_5_1_1_A1_T14_2() {
  let own_str = String(0);
  return own_str;
}

export function String_S15_5_1_1_A1_T14_4() {
  let own_str = String(0);
  own_str = String(-0);
  return own_str;
}

export function String_S15_5_1_1_A1_T15(): string {
  const out: string[] = [];
  const own_obj__str = "caps";
  const own_str = String(own_obj__str);
  out.push(`${own_str}`);
  return out.join("\n");
}

export function String_S15_5_1_1_A1_T16_2() {
  let own_str = String(.12345);
  return own_str;
}

export function String_S15_5_1_1_A1_T16_4() {
  let own_str = String(.12345);
  own_str = String(.012345);
  return own_str;
}

export function String_S15_5_1_1_A1_T16_6() {
  let own_str = String(.12345);
  own_str = String(.012345);
  own_str = String(.0012345);
  return own_str;
}

export function String_S15_5_1_1_A1_T16_8() {
  let own_str = String(.12345);
  own_str = String(.012345);
  own_str = String(.0012345);
  own_str = String(.00000012345);
  return own_str;
}

export function String_S15_5_1_1_A1_T17_2() {
  let own_str = String(1.2345);
  return own_str;
}

export function String_S15_5_1_1_A1_T17_4() {
  let own_str = String(1.2345);
  own_str = String(1.234567890);
  return own_str;
}

export function String_S15_5_1_1_A1_T17_6() {
  let own_str = String(1.2345);
  own_str = String(1.234567890);
  own_str = String(1.234500000000000000000000000);
  return own_str;
}

export function String_S9_8_1_A1_1() {
  return String(NaN);
}

export function String_S9_8_1_A1_2() {
  return String(Number.NaN);
}

export function String_S9_8_1_A10(): string {
  const out: string[] = [];
  out.push(`${String(1.2345)}`);
  out.push(`${String(1.234567890)}`);
  out.push(`${String(0.12345)}`);
  out.push(`${String(.012345)}`);
  out.push(`${String(.0012345)}`);
  out.push(`${String(.00012345)}`);
  out.push(`${String(.000012345)}`);
  out.push(`${String(.0000012345)}`);
  out.push(`${String(.00000012345)}`);
  return out.join("\n");
}

export function String_S9_8_1_A2_2() {
  return String(-0);
}

export function String_S9_8_1_A3(): string {
  const out: string[] = [];
  out.push(`${String(-1234567890)}`);
  out.push(`${"-" + String(-(-1234567890))}`);
  return out.join("\n");
}

export function String_S9_8_1_A4(): string {
  const out: string[] = [];
  out.push(`${String(Infinity)}`);
  out.push(`${String(Number.POSITIVE_INFINITY)}`);
  out.push(`${String(-Infinity)}`);
  out.push(`${String(Number.NEGATIVE_INFINITY)}`);
  return out.join("\n");
}

export function String_S9_8_1_A6_1() {
  return String(1);
}

export function String_S9_8_1_A6_2() {
  return String(10);
}

export function String_S9_8_1_A6_3() {
  return String(100);
}

export function String_S9_8_1_A6_5() {
  return String(1e20);
}

export function String_S9_8_1_A6_6() {
  return String(12345);
}

export function String_S9_8_1_A6_7() {
  return String(12345000);
}

export function String_S9_8_1_A6_8() {
  return String(-1);
}

export function String_S9_8_1_A6_9() {
  return String(-10);
}

export function String_S9_8_1_A6_10() {
  return String(-100);
}

export function String_S9_8_1_A6_12() {
  return String(-1e20);
}

export function String_S9_8_1_A6_13() {
  return String(-12345);
}

export function String_S9_8_1_A6_14() {
  return String(-12345000);
}

export function String_S9_8_1_A6_15() {
  return String(1E20);
}

export function String_S9_8_1_A6_16() {
  return String(-1E20);
}

export function String_S9_8_1_A7(): string {
  const out: string[] = [];
  out.push(`${String(1.0000001)}`);
  out.push(`${String(-1.0000001)}`);
  return out.join("\n");
}

export function String_S9_8_1_A8(): string {
  const out: string[] = [];
  out.push(`${String(0.1)}`);
  out.push(`${String(0.000001)}`);
  out.push(`${String(1e-6)}`);
  out.push(`${String(1E-6)}`);
  out.push(`${String(-0.1)}`);
  out.push(`${String(-0.000001)}`);
  out.push(`${String(-1e-6)}`);
  out.push(`${String(-1E-6)}`);
  return out.join("\n");
}

export function String_S9_8_1_A9_T1_3() {
  return String(1e21);
}

export function String_S9_8_1_A9_T1_4() {
  return String(1.0e22);
}

export function String_S9_8_1_A9_T1_5() {
  return String(1E21);
}

export function String_S9_8_1_A9_T1_6() {
  return String(1.0E22);
}

export function String_S9_8_1_A9_T1_9() {
  return String(-1e21);
}

export function String_S9_8_1_A9_T1_10() {
  return String(-1.0e22);
}

export function String_S9_8_1_A9_T1_11() {
  return String(-1E21);
}

export function String_S9_8_1_A9_T1_12() {
  return String(-1.0E22);
}

export function String_S9_8_1_A9_T2(): string {
  const out: string[] = [];
  out.push(`${String(0.0000001)}`);
  out.push(`${String(0.000000000100000000000)}`);
  out.push(`${String(1e-7)}`);
  out.push(`${String(1.0e-10)}`);
  out.push(`${String(1E-7)}`);
  out.push(`${String(1.0E-10)}`);
  out.push(`${String(-0.0000001)}`);
  out.push(`${String(-0.000000000100000000000)}`);
  out.push(`${String(-1e-7)}`);
  out.push(`${String(-1.0e-10)}`);
  out.push(`${String(-1E-7)}`);
  out.push(`${String(-1.0E-10)}`);
  return out.join("\n");
}

export function String_S9_8_A3_T1(): string {
  const out: string[] = [];
  out.push(`${String(false)}`);
  out.push(`${String(true)}`);
  return out.join("\n");
}

export function String_S9_8_A4_T1_1() {
  const x1 = "abc";
  return String(x1);
}

export function String_fromCharCode_S15_5_3_2_A2(): string {
  const out: string[] = [];
  out.push(`${String.fromCharCode()}`);
  return out.join("\n");
}

export function String_fromCharCode_S15_5_3_2_A3_T1(): string {
  const out: string[] = [];
  out.push(`${String.fromCharCode(65, 66, 66, 65)}`);
  return out.join("\n");
}

export function String_fromCodePoint_arguments_is_empty(): string {
  const out: string[] = [];
  out.push(`${String.fromCodePoint()}`);
  return out.join("\n");
}

export function String_fromCodePoint_number_is_out_of_range_1(): void {
  String.fromCodePoint(-1);
}

export function String_fromCodePoint_number_is_out_of_range_2(): void {
  String.fromCodePoint(1, -1);
}

export function String_fromCodePoint_number_is_out_of_range_3(): void {
  String.fromCodePoint(1114112);
}

export function String_fromCodePoint_number_is_out_of_range_4(): void {
  String.fromCodePoint(toI64(Infinity));
}

export function String_fromCodePoint_return_string_value(): string {
  const out: string[] = [];
  out.push(`${String.fromCodePoint(0)}`);
  out.push(`${String.fromCodePoint(42)}`);
  out.push(`${String.fromCodePoint(65, 90)}`);
  out.push(`${String.fromCodePoint(0x404)}`);
  out.push(`${String.fromCodePoint(0x2F804)}`);
  out.push(`${String.fromCodePoint(194564)}`);
  out.push(`${String.fromCodePoint(0x1D306, 0x61, 0x1D307)}`);
  out.push(`${String.fromCodePoint(1114111)}`);
  return out.join("\n");
}

export function String_prototype_charAt_S15_5_4_4_A1_T4(): string {
  const out: string[] = [];
  out.push(`${"lego".charAt()}`);
  return out.join("\n");
}

export function String_prototype_charAt_S15_5_4_4_A4_T1(): string {
  const out: string[] = [];
  for (let i = 0; i < 6; i++) {
  out.push(`${"ABC\u0041\u0042\u0043".charAt(i)}`);
}
  return out.join("\n");
}

export function String_prototype_charAt_S15_5_4_4_A4_T2(): string {
  const out: string[] = [];
  for (let i = -2; i < 0; i++) {
  out.push(`${"ABC\u0041\u0042\u0043".charAt(i)}`);
}
  return out.join("\n");
}

export function String_prototype_charAt_S15_5_4_4_A4_T3(): string {
  const out: string[] = [];
  for (let i = 6; i < 8; i++) {
  out.push(`${"ABC\u0041\u0042\u0043".charAt(i)}`);
}
  return out.join("\n");
}

export function String_prototype_charAt_S9_4_A1_1() {
  return "abc".charAt(toI64(Number.NaN));
}

export function String_prototype_concat_S15_5_4_6_A1_T4(): string {
  const out: string[] = [];
  out.push(`${"lego".concat()}`);
  return out.join("\n");
}

export function String_prototype_endsWith_String_prototype_endsWith_Fail(): string {
  const out: string[] = [];
  out.push(`${'word'.endsWith('r')}`);
  return out.join("\n");
}

export function String_prototype_endsWith_String_prototype_endsWith_Fail_2(): string {
  const out: string[] = [];
  out.push(`${'word'.endsWith('d', 3)}`);
  return out.join("\n");
}

export function String_prototype_endsWith_String_prototype_endsWith_Success(): string {
  const out: string[] = [];
  out.push(`${'word'.endsWith('d')}`);
  return out.join("\n");
}

export function String_prototype_endsWith_String_prototype_endsWith_Success_2(): string {
  const out: string[] = [];
  out.push(`${'word'.endsWith('d', 4)}`);
  return out.join("\n");
}

export function String_prototype_endsWith_String_prototype_endsWith_Success_3(): string {
  const out: string[] = [];
  out.push(`${'word'.endsWith('d', 25)}`);
  return out.join("\n");
}

export function String_prototype_endsWith_String_prototype_endsWith_Success_4(): string {
  const out: string[] = [];
  out.push(`${'word'.endsWith('r', 3)}`);
  return out.join("\n");
}

export function String_prototype_endsWith_coerced_values_of_position_1() {
  const str = 'The future is cool!';
  return str.endsWith('', toI64(NaN));
}

export function String_prototype_endsWith_return_false_if_search_start_is_less_than_zero(): string {
  const out: string[] = [];
  out.push(`${'web'.endsWith('w', 0)}`);
  out.push(`${'Bob'.endsWith('  Bob')}`);
  return out.join("\n");
}

export function String_prototype_endsWith_return_true_if_searchstring_is_empty_1() {
  const str = 'The future is cool!';
  return str.endsWith('');
}

export function String_prototype_endsWith_return_true_if_searchstring_is_empty_2() {
  const str = 'The future is cool!';
  return str.endsWith('', str.length);
}

export function String_prototype_endsWith_return_true_if_searchstring_is_empty_3() {
  const str = 'The future is cool!';
  return str.endsWith('', toI64(Infinity));
}

export function String_prototype_endsWith_return_true_if_searchstring_is_empty_4() {
  const str = 'The future is cool!';
  return str.endsWith('', -1);
}

export function String_prototype_endsWith_return_true_if_searchstring_is_empty_5() {
  const str = 'The future is cool!';
  return str.endsWith('', toI64(-Infinity));
}

export function String_prototype_endsWith_searchstring_found_with_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.endsWith('The future', 10)}`);
  out.push(`${str.endsWith('future', 10)}`);
  out.push(`${str.endsWith(' is cool!', str.length)}`);
  return out.join("\n");
}

export function String_prototype_endsWith_searchstring_found_without_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.endsWith('cool!')}`);
  out.push(`${str.endsWith('!')}`);
  out.push(`${str.endsWith(str)}`);
  return out.join("\n");
}

export function String_prototype_endsWith_searchstring_not_found_with_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.endsWith('is cool!', str.length - 1)}`);
  out.push(`${str.endsWith('!', 1)}`);
  return out.join("\n");
}

export function String_prototype_endsWith_searchstring_not_found_without_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.endsWith('is Flash!')}`);
  out.push(`${str.endsWith('IS COOL!')}`);
  out.push(`${str.endsWith('The future')}`);
  return out.join("\n");
}

export function String_prototype_includes_String_prototype_includes_FailBadLocation(): string {
  const out: string[] = [];
  out.push(`${'word'.includes('w', 5)}`);
  return out.join("\n");
}

export function String_prototype_includes_String_prototype_includes_FailLocation(): string {
  const out: string[] = [];
  out.push(`${'word'.includes('o', 3)}`);
  return out.join("\n");
}

export function String_prototype_includes_String_prototype_includes_FailMissingLetter(): string {
  const out: string[] = [];
  out.push(`${'word'.includes('a', 0)}`);
  return out.join("\n");
}

export function String_prototype_includes_String_prototype_includes_Success(): string {
  const out: string[] = [];
  out.push(`${'word'.includes('w', 0)}`);
  return out.join("\n");
}

export function String_prototype_includes_String_prototype_includes_SuccessNoLocation(): string {
  const out: string[] = [];
  out.push(`${'word'.includes('w')}`);
  return out.join("\n");
}

export function String_prototype_includes_coerced_values_of_position_1() {
  const str = 'The future is cool!';
  return str.includes('The future', toI64(NaN));
}

export function String_prototype_includes_coerced_values_of_position_8() {
  const str = 'The future is cool!';
  return str.includes('The future', -1);
}

export function String_prototype_includes_return_false_with_out_of_bounds_position_1() {
  const str = 'The future is cool!';
  return str.includes('!', str.length + 1);
}

export function String_prototype_includes_return_false_with_out_of_bounds_position_2() {
  const str = 'The future is cool!';
  return str.includes('!', 100);
}

export function String_prototype_includes_return_false_with_out_of_bounds_position_3() {
  const str = 'The future is cool!';
  return str.includes('!', toI64(Infinity));
}

export function String_prototype_includes_return_false_with_out_of_bounds_position_4() {
  const str = 'The future is cool!';
  return str.includes('!', str.length);
}

export function String_prototype_includes_return_true_if_searchstring_is_empty_1() {
  const str = 'The future is cool!';
  return str.includes('', str.length);
}

export function String_prototype_includes_return_true_if_searchstring_is_empty_2() {
  const str = 'The future is cool!';
  return str.includes('');
}

export function String_prototype_includes_return_true_if_searchstring_is_empty_3() {
  const str = 'The future is cool!';
  return str.includes('', toI64(Infinity));
}

export function String_prototype_includes_searchstring_found_with_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.includes('The future', 0)}`);
  out.push(`${str.includes(' is ', 1)}`);
  out.push(`${str.includes('cool!', 10)}`);
  return out.join("\n");
}

export function String_prototype_includes_searchstring_found_without_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.includes('The future')}`);
  out.push(`${str.includes('is cool!')}`);
  out.push(`${str.includes(str)}`);
  return out.join("\n");
}

export function String_prototype_includes_searchstring_not_found_with_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.includes('The future', 1)}`);
  out.push(`${str.includes(str, 1)}`);
  return out.join("\n");
}

export function String_prototype_includes_searchstring_not_found_without_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.includes('Flash')}`);
  out.push(`${str.includes('FUTURE')}`);
  return out.join("\n");
}

export function String_prototype_indexOf_S15_5_4_7_A2_T1(): string {
  const out: string[] = [];
  out.push(`${"abcd".indexOf("abcdab")}`);
  return out.join("\n");
}

export function String_prototype_indexOf_S15_5_4_7_A2_T2(): string {
  const out: string[] = [];
  out.push(`${"abcd".indexOf("abcdab", 0)}`);
  return out.join("\n");
}

export function String_prototype_indexOf_S15_5_4_7_A2_T3(): string {
  const out: string[] = [];
  out.push(`${"abcd".indexOf("abcdab", 99)}`);
  return out.join("\n");
}

export function String_prototype_indexOf_S15_5_4_7_A2_T4_1() {
  return "abcd".indexOf("abcdab", toI64(NaN));
}

export function String_prototype_indexOf_S15_5_4_7_A3_T1_1() {
  return "$$abcdabcd".indexOf("ab", toI64(NaN));
}

export function String_prototype_indexOf_position_tointeger_1() {
  return "aaaa".indexOf("aa", 0);
}

export function String_prototype_indexOf_position_tointeger_2() {
  return "aaaa".indexOf("aa", 1);
}

export function String_prototype_indexOf_position_tointeger_6() {
  return "aaaa".indexOf("aa", toI64(NaN));
}

export function String_prototype_indexOf_position_tointeger_7() {
  return "aaaa".indexOf("aa", toI64(Infinity));
}

export function String_prototype_indexOf_position_tointeger_18() {
  return "aaaa".indexOf("aa", 2);
}

export function String_prototype_indexOf_searchstring_tostring_1() {
  return "foo".indexOf("");
}

export function String_prototype_indexOf_searchstring_tostring_2() {
  return "own_foo__".indexOf("foo");
}

export function String_prototype_lastIndexOf_not_a_substring(): string {
  const out: string[] = [];
  out.push(`${"abc".lastIndexOf("d")}`);
  return out.join("\n");
}

export function String_prototype_matchAll_flags_nonglobal_throws_1(): void {
  ''.matchAll(/a/g);
}

export function String_prototype_matchAll_flags_nonglobal_throws_2(): void {
  ''.matchAll(/a/ig);
}

export function String_prototype_matchAll_flags_nonglobal_throws_3(): void {
  ''.matchAll(/a/mg);
}

export function String_prototype_matchAll_flags_nonglobal_throws_4(): void {
  ''.matchAll(/a/ug);
}

export function String_prototype_matchAll_regexp_prototype_get_matchAll_throws_1(): void {
  ''.matchAll(/./g);
}

export function String_prototype_matchAll_regexp_prototype_has_no_matchAll_2(): void {
  const str = '/a/g*/b/g';
  str.matchAll(/\w/g);
}

export function String_prototype_padEnd_fill_string_empty(): string {
  const out: string[] = [];
  out.push(`${'abc'.padEnd(5, '')}`);
  return out.join("\n");
}

export function String_prototype_padEnd_fill_string_omitted_1() {
  return 'abc'.padEnd(5);
}

export function String_prototype_padEnd_max_length_not_greater_than_string_3() {
  return 'abc'.padEnd(toI64(NaN), 'def');
}

export function String_prototype_padEnd_max_length_not_greater_than_string_4() {
  return 'abc'.padEnd(toI64(-Infinity), 'def');
}

export function String_prototype_padEnd_max_length_not_greater_than_string_5() {
  return 'abc'.padEnd(0, 'def');
}

export function String_prototype_padEnd_max_length_not_greater_than_string_6() {
  return 'abc'.padEnd(-1, 'def');
}

export function String_prototype_padEnd_max_length_not_greater_than_string_7() {
  return 'abc'.padEnd(3, 'def');
}

export function String_prototype_padEnd_normal_operation_1() {
  return 'abc'.padEnd(7, 'def');
}

export function String_prototype_padEnd_normal_operation_2() {
  return 'abc'.padEnd(5, '*');
}

export function String_prototype_padEnd_normal_operation_3() {
  return 'abc'.padEnd(6, '\uD83D\uDCA9');
}

export function String_prototype_padStart_fill_string_empty(): string {
  const out: string[] = [];
  out.push(`${'abc'.padStart(5, '')}`);
  return out.join("\n");
}

export function String_prototype_padStart_fill_string_omitted_1() {
  return 'abc'.padStart(5);
}

export function String_prototype_padStart_max_length_not_greater_than_string_3() {
  return 'abc'.padStart(toI64(NaN), 'def');
}

export function String_prototype_padStart_max_length_not_greater_than_string_4() {
  return 'abc'.padStart(toI64(-Infinity), 'def');
}

export function String_prototype_padStart_max_length_not_greater_than_string_5() {
  return 'abc'.padStart(0, 'def');
}

export function String_prototype_padStart_max_length_not_greater_than_string_6() {
  return 'abc'.padStart(-1, 'def');
}

export function String_prototype_padStart_max_length_not_greater_than_string_7() {
  return 'abc'.padStart(3, 'def');
}

export function String_prototype_padStart_normal_operation_1() {
  return 'abc'.padStart(7, 'def');
}

export function String_prototype_padStart_normal_operation_2() {
  return 'abc'.padStart(5, '*');
}

export function String_prototype_padStart_normal_operation_3() {
  return 'abc'.padStart(6, '\uD83D\uDCA9');
}

export function String_prototype_repeat_count_coerced_to_zero_returns_empty_string_1() {
  const str = 'ES2015';
  return str.repeat(toI64(NaN));
}

export function String_prototype_repeat_count_is_infinity_throws_1(): void {
  ''.repeat(toI64(Infinity));
}

export function String_prototype_repeat_count_is_zero_returns_empty_string(): string {
  const out: string[] = [];
  out.push(`${'foo'.repeat(0)}`);
  return out.join("\n");
}

export function String_prototype_repeat_count_less_than_zero_throws_1(): void {
  ''.repeat(-1);
}

export function String_prototype_repeat_count_less_than_zero_throws_2(): void {
  ''.repeat(toI64(-Infinity));
}

export function String_prototype_repeat_empty_string_returns_empty(): string {
  const out: string[] = [];
  out.push(`${''.repeat(1)}`);
  out.push(`${''.repeat(3)}`);
  const maxSafe32bitInt = 2147483647;
  out.push(`${''.repeat(maxSafe32bitInt)}`);
  return out.join("\n");
}

export function String_prototype_repeat_repeat_string_n_times(): string {
  const out: string[] = [];
  let str = 'abc';
  out.push(`${str.repeat(1)}`);
  out.push(`${str.repeat(3)}`);
  str = '';
  let i = 0;
  const count = 10000;
  while (i < count) {
  str += '.';
  i++;
}
  out.push(`${'.'.repeat(count)}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T1(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/g;
  out.push(`${own_str.replace(own_re, 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T10(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/;
  out.push(`${own_str.replace(own_re, "$'" + 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T2(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/g;
  out.push(`${own_str.replace(own_re, "$$" + 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T3(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/g;
  out.push(`${own_str.replace(own_re, "$&" + 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T4(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/g;
  out.push(`${own_str.replace(own_re, "$`" + 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T5(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/g;
  out.push(`${own_str.replace(own_re, "$'" + 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T6(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/;
  out.push(`${own_str.replace(own_re, 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T7(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/;
  out.push(`${own_str.replace(own_re, "$$" + 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T8(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/;
  out.push(`${own_str.replace(own_re, "$&" + 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A2_T9(): string {
  const out: string[] = [];
  const own_str = 'She sells seashells by the seashore.';
  const own_re = /sh/;
  out.push(`${own_str.replace(own_re, "$`" + 'sch')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A3_T2(): string {
  const out: string[] = [];
  const own_str = 'uid=31';
  const own_re = /(uid=)(\d+)/;
  out.push(`${own_str.replace(own_re, "$11" + '15')}`);
  return out.join("\n");
}

export function String_prototype_replace_S15_5_4_11_A3_T3(): string {
  const out: string[] = [];
  const own_str = 'uid=31';
  const own_re = /(uid=)(\d+)/;
  out.push(`${own_str.replace(own_re, "$11" + 'A15')}`);
  return out.join("\n");
}

export function String_prototype_replace_cstm_replace_on_string_primitive_1() {
  const searchValue = ",";
  const replaced = "a,b,c".replace(searchValue, "X");
  return replaced;
}

export function String_prototype_replace_regexp_capture_by_index_1() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$0|');
}

export function String_prototype_replace_regexp_capture_by_index_2() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$0|');
}

export function String_prototype_replace_regexp_capture_by_index_3() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, '|$0|');
}

export function String_prototype_replace_regexp_capture_by_index_4() {
  const str = 'foo-x-bar';
  const re1x = /(x)($^)?/;
  return str.replace(re1x, '|$0|');
}

export function String_prototype_replace_regexp_capture_by_index_5() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, '|$0|');
}

export function String_prototype_replace_regexp_capture_by_index_6() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$00|');
}

export function String_prototype_replace_regexp_capture_by_index_7() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$00|');
}

export function String_prototype_replace_regexp_capture_by_index_8() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, '|$00|');
}

export function String_prototype_replace_regexp_capture_by_index_9() {
  const str = 'foo-x-bar';
  const re1x = /(x)($^)?/;
  return str.replace(re1x, '|$00|');
}

export function String_prototype_replace_regexp_capture_by_index_10() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, '|$00|');
}

export function String_prototype_replace_regexp_capture_by_index_11() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$000|');
}

export function String_prototype_replace_regexp_capture_by_index_12() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$000|');
}

export function String_prototype_replace_regexp_capture_by_index_13() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, '|$000|');
}

export function String_prototype_replace_regexp_capture_by_index_14() {
  const str = 'foo-x-bar';
  const re1x = /(x)($^)?/;
  return str.replace(re1x, '|$000|');
}

export function String_prototype_replace_regexp_capture_by_index_15() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, '|$000|');
}

export function String_prototype_replace_regexp_capture_by_index_16() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$1|');
}

export function String_prototype_replace_regexp_capture_by_index_17() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$1|');
}

export function String_prototype_replace_regexp_capture_by_index_18() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, (found, g1) => `|${g1}|`);
}

export function String_prototype_replace_regexp_capture_by_index_19() {
  const str = 'foo-x-bar';
  const re1x = /(x)($^)?/;
  return str.replace(re1x, (found, g1) => `|${g1}|`);
}

export function String_prototype_replace_regexp_capture_by_index_20() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, (found, g1) => `|${g1}|`);
}

export function String_prototype_replace_regexp_capture_by_index_21() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$01|');
}

export function String_prototype_replace_regexp_capture_by_index_22() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$01|');
}

export function String_prototype_replace_regexp_capture_by_index_26() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$010|');
}

export function String_prototype_replace_regexp_capture_by_index_27() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$010|');
}

export function String_prototype_replace_regexp_capture_by_index_28() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, (found, g1) => `|${g1}0|`);
}

export function String_prototype_replace_regexp_capture_by_index_29() {
  const str = 'foo-x-bar';
  const re1x = /(x)($^)?/;
  return str.replace(re1x, (found, g1) => `|${g1}0|`);
}

export function String_prototype_replace_regexp_capture_by_index_30() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, (found, g1) => `|${g1}0|`);
}

export function String_prototype_replace_regexp_capture_by_index_31() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$2|');
}

export function String_prototype_replace_regexp_capture_by_index_32() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$2|');
}

export function String_prototype_replace_regexp_capture_by_index_33() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, '|$2|');
}

export function String_prototype_replace_regexp_capture_by_index_34() {
  const str = 'foo-x-bar';
  const re1x = /(x)($^)?/;
  return str.replace(re1x, (found, g1, g2) => `|${g2 ?? ""}|`);
}

export function String_prototype_replace_regexp_capture_by_index_35() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, (found, g1, g2) => `|${g2}|`);
}

export function String_prototype_replace_regexp_capture_by_index_36() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$02|');
}

export function String_prototype_replace_regexp_capture_by_index_37() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$02|');
}

export function String_prototype_replace_regexp_capture_by_index_38() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, '|$02|');
}

export function String_prototype_replace_regexp_capture_by_index_41() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$020|');
}

export function String_prototype_replace_regexp_capture_by_index_42() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$020|');
}

export function String_prototype_replace_regexp_capture_by_index_43() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, '|$020|');
}

export function String_prototype_replace_regexp_capture_by_index_44() {
  const str = 'foo-x-bar';
  const re1x = /(x)($^)?/;
  return str.replace(re1x, (found, g1, g2) => `|${g2 ?? ""}0|`);
}

export function String_prototype_replace_regexp_capture_by_index_45() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, (found, g1, g2) => `|${g2}0|`);
}

export function String_prototype_replace_regexp_capture_by_index_46() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$10|');
}

export function String_prototype_replace_regexp_capture_by_index_47() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$10|');
}

export function String_prototype_replace_regexp_capture_by_index_50() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, (found, g1, g2, g3, g4, g5, g6, g7, g8, g9, g10) => `|${g10}|`);
}

export function String_prototype_replace_regexp_capture_by_index_51() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$100|');
}

export function String_prototype_replace_regexp_capture_by_index_52() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$100|');
}

export function String_prototype_replace_regexp_capture_by_index_53() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, (found, g1) => `|${g1}00|`);
}

export function String_prototype_replace_regexp_capture_by_index_54() {
  const str = 'foo-x-bar';
  const re1x = /(x)($^)?/;
  return str.replace(re1x, (found, g1) => `|${g1}00|`);
}

export function String_prototype_replace_regexp_capture_by_index_55() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, (found, g1, g2, g3, g4, g5, g6, g7, g8, g9, g10) => `|${g10}0|`);
}

export function String_prototype_replace_regexp_capture_by_index_56() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$20|');
}

export function String_prototype_replace_regexp_capture_by_index_57() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$20|');
}

export function String_prototype_replace_regexp_capture_by_index_58() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, '|$20|');
}

export function String_prototype_replace_regexp_capture_by_index_61() {
  const str = 'foo-x-bar';
  const x = 'x';
  return str.replace(x, '|$200|');
}

export function String_prototype_replace_regexp_capture_by_index_62() {
  const str = 'foo-x-bar';
  const re0 = /x/;
  return str.replace(re0, '|$200|');
}

export function String_prototype_replace_regexp_capture_by_index_63() {
  const str = 'foo-x-bar';
  const re1 = /(x)/;
  return str.replace(re1, '|$200|');
}

export function String_prototype_replace_regexp_capture_by_index_64() {
  const str = 'foo-x-bar';
  const re1x = /(x)($^)?/;
  return str.replace(re1x, (found, g1, g2) => `|${g2 ?? ""}00|`);
}

export function String_prototype_replace_regexp_capture_by_index_65() {
  const str = 'foo-x-bar';
  const re10 = /((((((((((x))))))))))/;
  return str.replace(re10, (found, g1, g2) => `|${g2}00|`);
}

export function String_prototype_replaceAll_cstm_replaceall_on_string_primitive_1() {
  const searchValue = ",";
  const replaced = "a,b,c".replaceAll(searchValue, "X");
  return replaced;
}

export function String_prototype_replaceAll_replaceValue_tostring_abrupt_4() {
  let thisValueCalled = 0;
  return thisValueCalled;
}

export function String_prototype_replaceAll_replaceValue_tostring_abrupt_5() {
  let searchValueCalled = 0;
  return searchValueCalled;
}

export function String_prototype_replaceAll_replaceValue_tostring_abrupt_8() {
  let thisValueCalled = 0;
  thisValueCalled = 0;
  return thisValueCalled;
}

export function String_prototype_replaceAll_replaceValue_tostring_abrupt_9() {
  let searchValueCalled = 0;
  searchValueCalled = 0;
  return searchValueCalled;
}

export function String_prototype_replaceAll_replaceValue_value_replaces_string(): string {
  const out: string[] = [];
  let result = 'aaab a a aac'.replaceAll('aa', 'z');
  out.push(`${result}`);
  result = 'aaab a a aac'.replaceAll('aa', 'a');
  out.push(`${result}`);
  result = 'aaab a a aac'.replaceAll('a', 'a');
  out.push(`${result}`);
  result = 'aaab a a aac'.replaceAll('a', 'z');
  out.push(`${result}`);
  return out.join("\n");
}

export function String_prototype_replaceAll_searchValue_empty_string_this_empty_string(): string {
  const out: string[] = [];
  const result = ''.replaceAll('', 'abc');
  out.push(`${result}`);
  return out.join("\n");
}

export function String_prototype_replaceAll_searchValue_flags_no_g_throws_5() {
  let poisoned = 0;
  return poisoned;
}

export function String_prototype_replaceAll_searchValue_flags_null_undefined_throws_5() {
  let called = 0;
  called = 0;
  return called;
}

export function String_prototype_search_S15_5_4_12_A1_T14(): string {
  const out: string[] = [];
  const own_reg = /77/;
  out.push(`${"ABB\u0041BABAB\u0037\u0037BBAA".search(own_reg)}`);
  return out.join("\n");
}

export function String_prototype_split_call_split_x_instance_is_empty_string_2() {
  const own_string = "";
  const own_split = own_string.split("x");
  return own_split.length;
}

export function String_prototype_startsWith_coerced_values_of_position_1() {
  const str = 'The future is cool!';
  return str.startsWith('The future', toI64(NaN));
}

export function String_prototype_startsWith_out_of_bounds_position_1() {
  const str = 'The future is cool!';
  return str.startsWith('!', str.length);
}

export function String_prototype_startsWith_out_of_bounds_position_2() {
  const str = 'The future is cool!';
  return str.startsWith('!', 100);
}

export function String_prototype_startsWith_out_of_bounds_position_3() {
  const str = 'The future is cool!';
  return str.startsWith('!', toI64(Infinity));
}

export function String_prototype_startsWith_out_of_bounds_position_4() {
  const str = 'The future is cool!';
  return str.startsWith('The future', -1);
}

export function String_prototype_startsWith_out_of_bounds_position_5() {
  const str = 'The future is cool!';
  return str.startsWith('The future', toI64(-Infinity));
}

export function String_prototype_startsWith_return_true_if_searchstring_is_empty_1() {
  const str = 'The future is cool!';
  return str.startsWith('');
}

export function String_prototype_startsWith_return_true_if_searchstring_is_empty_2() {
  const str = 'The future is cool!';
  return str.startsWith('', str.length);
}

export function String_prototype_startsWith_return_true_if_searchstring_is_empty_4() {
  const str = 'The future is cool!';
  return str.startsWith('', toI64(Infinity));
}

export function String_prototype_startsWith_searchstring_found_with_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.startsWith('The future', 0)}`);
  out.push(`${str.startsWith('future', 4)}`);
  out.push(`${str.startsWith(' is cool!', 10)}`);
  return out.join("\n");
}

export function String_prototype_startsWith_searchstring_found_without_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.startsWith('The ')}`);
  out.push(`${str.startsWith('The future')}`);
  out.push(`${str.startsWith(str)}`);
  return out.join("\n");
}

export function String_prototype_startsWith_searchstring_not_found_with_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.startsWith('The future', 1)}`);
  out.push(`${str.startsWith(str, 1)}`);
  return out.join("\n");
}

export function String_prototype_startsWith_searchstring_not_found_without_position(): string {
  const out: string[] = [];
  const str = 'The future is cool!';
  out.push(`${str.startsWith('Flash')}`);
  out.push(`${str.startsWith('THE FUTURE')}`);
  out.push(`${str.startsWith('future is cool!')}`);
  return out.join("\n");
}

export function String_prototype_substr_length_falsey_5() {
  return 'abc'.slice(0, toI64(NaN));
}

export function String_prototype_substr_length_falsey_6() {
  return 'abc'.slice(1, toI64(1 + NaN));
}

export function String_prototype_substr_length_falsey_7() {
  return 'abc'.slice(2, toI64(2 + NaN));
}

export function String_prototype_substr_length_falsey_8() {
  return 'abc'.slice(3, toI64(3 + NaN));
}

export function String_prototype_substr_length_negative_1() {
  return 'abc'.slice(0, -1);
}

export function String_prototype_substr_length_negative_2() {
  return 'abc'.slice(0, -2);
}

export function String_prototype_substr_length_negative_3() {
  return 'abc'.slice(0, -3);
}

export function String_prototype_substr_length_negative_4() {
  return 'abc'.slice(0, -4);
}

export function String_prototype_substr_length_negative_5() {
  return 'abc'.slice(1, 1 + -1);
}

export function String_prototype_substr_length_negative_6() {
  return 'abc'.slice(1, 1 + -2);
}

export function String_prototype_substr_length_negative_7() {
  return 'abc'.slice(1, 1 + -3);
}

export function String_prototype_substr_length_negative_8() {
  return 'abc'.slice(1, 1 + -4);
}

export function String_prototype_substr_length_negative_9() {
  return 'abc'.slice(2, 2 + -1);
}

export function String_prototype_substr_length_negative_10() {
  return 'abc'.slice(2, 2 + -2);
}

export function String_prototype_substr_length_negative_11() {
  return 'abc'.slice(2, 2 + -3);
}

export function String_prototype_substr_length_negative_12() {
  return 'abc'.slice(2, 2 + -4);
}

export function String_prototype_substr_length_negative_13() {
  return 'abc'.slice(3, 3 + -1);
}

export function String_prototype_substr_length_negative_14() {
  return 'abc'.slice(3, 3 + -2);
}

export function String_prototype_substr_length_negative_15() {
  return 'abc'.slice(3, 3 + -3);
}

export function String_prototype_substr_length_negative_16() {
  return 'abc'.slice(3, 3 + -4);
}

export function String_prototype_substr_length_positive_1() {
  return 'abc'.slice(0, 1);
}

export function String_prototype_substr_length_positive_2() {
  return 'abc'.slice(0, 2);
}

export function String_prototype_substr_length_positive_3() {
  return 'abc'.slice(0, 3);
}

export function String_prototype_substr_length_positive_4() {
  return 'abc'.slice(0, 4);
}

export function String_prototype_substr_length_positive_5() {
  return 'abc'.slice(1, 1 + 1);
}

export function String_prototype_substr_length_positive_6() {
  return 'abc'.slice(1, 1 + 2);
}

export function String_prototype_substr_length_positive_7() {
  return 'abc'.slice(1, 1 + 3);
}

export function String_prototype_substr_length_positive_8() {
  return 'abc'.slice(1, 1 + 4);
}

export function String_prototype_substr_length_positive_9() {
  return 'abc'.slice(2, 2 + 1);
}

export function String_prototype_substr_length_positive_10() {
  return 'abc'.slice(2, 2 + 2);
}

export function String_prototype_substr_length_positive_11() {
  return 'abc'.slice(2, 2 + 3);
}

export function String_prototype_substr_length_positive_12() {
  return 'abc'.slice(2, 2 + 4);
}

export function String_prototype_substr_length_positive_13() {
  return 'abc'.slice(3, 3 + 1);
}

export function String_prototype_substr_length_positive_14() {
  return 'abc'.slice(3, 3 + 2);
}

export function String_prototype_substr_length_positive_15() {
  return 'abc'.slice(3, 3 + 3);
}

export function String_prototype_substr_length_positive_16() {
  return 'abc'.slice(3, 3 + 4);
}

export function String_prototype_substr_length_undef_1() {
  return 'abc'.slice(0);
}

export function String_prototype_substr_length_undef_2() {
  return 'abc'.slice(1);
}

export function String_prototype_substr_length_undef_3() {
  return 'abc'.slice(2);
}

export function String_prototype_substr_length_undef_4() {
  return 'abc'.slice(3);
}

export function String_prototype_substr_start_negative_1() {
  return 'abc'.slice(-1);
}

export function String_prototype_substr_start_negative_2() {
  return 'abc'.slice(-2);
}

export function String_prototype_substr_start_negative_3() {
  return 'abc'.slice(-3);
}

export function String_prototype_substr_start_negative_4() {
  return 'abc'.slice(-4);
}

export function String_prototype_substr_start_to_int_err_3() {
  let lengthCallCount = 0;
  return lengthCallCount;
}

export function String_prototype_substr_surrogate_pairs_1() {
  return '\ud834\udf06'.slice(0);
}

export function String_prototype_substr_surrogate_pairs_2() {
  return '\ud834\udf06'.slice(1);
}

export function String_prototype_substr_surrogate_pairs_3() {
  return '\ud834\udf06'.slice(2);
}

export function String_prototype_substr_surrogate_pairs_4() {
  return '\ud834\udf06'.slice(0, 0);
}

export function String_prototype_substr_surrogate_pairs_5() {
  return '\ud834\udf06'.slice(0, 1);
}

export function String_prototype_substr_surrogate_pairs_6() {
  return '\ud834\udf06'.slice(0, 2);
}

export function String_prototype_toLowerCase_Final_Sigma_U180E(): string {
  const out: string[] = [];
  out.push(`${"A\u180E\u03A3".toLowerCase()}`);
  out.push(`${"A\u180E\u03A3B".toLowerCase()}`);
  out.push(`${"A\u03A3\u180E".toLowerCase()}`);
  out.push(`${"A\u03A3\u180EB".toLowerCase()}`);
  out.push(`${"A\u180E\u03A3\u180E".toLowerCase()}`);
  out.push(`${"A\u180E\u03A3\u180EB".toLowerCase()}`);
  return out.join("\n");
}

export function String_prototype_toLowerCase_S15_5_4_16_A1_T4_1() {
  const own_lowerCase = "".toLowerCase();
  const own_expected = "";
  return own_lowerCase.length;
}

export function String_prototype_toLowerCase_S15_5_4_16_A2_T1_1() {
  return "Hello, WoRlD!".toLowerCase();
}

export function String_prototype_toLowerCase_special_casing(): string {
  const out: string[] = [];
  out.push(`${"\u00DF".toLowerCase()}`);
  out.push(`${"\u0130".toLowerCase()}`);
  out.push(`${"\uFB00".toLowerCase()}`);
  out.push(`${"\uFB01".toLowerCase()}`);
  out.push(`${"\uFB02".toLowerCase()}`);
  out.push(`${"\uFB03".toLowerCase()}`);
  out.push(`${"\uFB04".toLowerCase()}`);
  out.push(`${"\uFB05".toLowerCase()}`);
  out.push(`${"\uFB06".toLowerCase()}`);
  out.push(`${"\u0587".toLowerCase()}`);
  out.push(`${"\uFB13".toLowerCase()}`);
  out.push(`${"\uFB14".toLowerCase()}`);
  out.push(`${"\uFB15".toLowerCase()}`);
  out.push(`${"\uFB16".toLowerCase()}`);
  out.push(`${"\uFB17".toLowerCase()}`);
  out.push(`${"\u0149".toLowerCase()}`);
  out.push(`${"\u0390".toLowerCase()}`);
  out.push(`${"\u03B0".toLowerCase()}`);
  out.push(`${"\u01F0".toLowerCase()}`);
  out.push(`${"\u1E96".toLowerCase()}`);
  out.push(`${"\u1E97".toLowerCase()}`);
  out.push(`${"\u1E98".toLowerCase()}`);
  out.push(`${"\u1E99".toLowerCase()}`);
  out.push(`${"\u1E9A".toLowerCase()}`);
  out.push(`${"\u1F50".toLowerCase()}`);
  out.push(`${"\u1F52".toLowerCase()}`);
  out.push(`${"\u1F54".toLowerCase()}`);
  out.push(`${"\u1F56".toLowerCase()}`);
  out.push(`${"\u1FB6".toLowerCase()}`);
  out.push(`${"\u1FC6".toLowerCase()}`);
  out.push(`${"\u1FD2".toLowerCase()}`);
  out.push(`${"\u1FD3".toLowerCase()}`);
  out.push(`${"\u1FD6".toLowerCase()}`);
  out.push(`${"\u1FD7".toLowerCase()}`);
  out.push(`${"\u1FE2".toLowerCase()}`);
  out.push(`${"\u1FE3".toLowerCase()}`);
  out.push(`${"\u1FE4".toLowerCase()}`);
  out.push(`${"\u1FE6".toLowerCase()}`);
  out.push(`${"\u1FE7".toLowerCase()}`);
  out.push(`${"\u1FF6".toLowerCase()}`);
  out.push(`${"\u1F80".toLowerCase()}`);
  out.push(`${"\u1F81".toLowerCase()}`);
  out.push(`${"\u1F82".toLowerCase()}`);
  out.push(`${"\u1F83".toLowerCase()}`);
  out.push(`${"\u1F84".toLowerCase()}`);
  out.push(`${"\u1F85".toLowerCase()}`);
  out.push(`${"\u1F86".toLowerCase()}`);
  out.push(`${"\u1F87".toLowerCase()}`);
  out.push(`${"\u1F88".toLowerCase()}`);
  out.push(`${"\u1F89".toLowerCase()}`);
  out.push(`${"\u1F8A".toLowerCase()}`);
  out.push(`${"\u1F8B".toLowerCase()}`);
  out.push(`${"\u1F8C".toLowerCase()}`);
  out.push(`${"\u1F8D".toLowerCase()}`);
  out.push(`${"\u1F8E".toLowerCase()}`);
  out.push(`${"\u1F8F".toLowerCase()}`);
  out.push(`${"\u1F90".toLowerCase()}`);
  out.push(`${"\u1F91".toLowerCase()}`);
  out.push(`${"\u1F92".toLowerCase()}`);
  out.push(`${"\u1F93".toLowerCase()}`);
  out.push(`${"\u1F94".toLowerCase()}`);
  out.push(`${"\u1F95".toLowerCase()}`);
  out.push(`${"\u1F96".toLowerCase()}`);
  out.push(`${"\u1F97".toLowerCase()}`);
  out.push(`${"\u1F98".toLowerCase()}`);
  out.push(`${"\u1F99".toLowerCase()}`);
  out.push(`${"\u1F9A".toLowerCase()}`);
  out.push(`${"\u1F9B".toLowerCase()}`);
  out.push(`${"\u1F9C".toLowerCase()}`);
  out.push(`${"\u1F9D".toLowerCase()}`);
  out.push(`${"\u1F9E".toLowerCase()}`);
  out.push(`${"\u1F9F".toLowerCase()}`);
  out.push(`${"\u1FA0".toLowerCase()}`);
  out.push(`${"\u1FA1".toLowerCase()}`);
  out.push(`${"\u1FA2".toLowerCase()}`);
  out.push(`${"\u1FA3".toLowerCase()}`);
  out.push(`${"\u1FA4".toLowerCase()}`);
  out.push(`${"\u1FA5".toLowerCase()}`);
  out.push(`${"\u1FA6".toLowerCase()}`);
  out.push(`${"\u1FA7".toLowerCase()}`);
  out.push(`${"\u1FA8".toLowerCase()}`);
  out.push(`${"\u1FA9".toLowerCase()}`);
  out.push(`${"\u1FAA".toLowerCase()}`);
  out.push(`${"\u1FAB".toLowerCase()}`);
  out.push(`${"\u1FAC".toLowerCase()}`);
  out.push(`${"\u1FAD".toLowerCase()}`);
  out.push(`${"\u1FAE".toLowerCase()}`);
  out.push(`${"\u1FAF".toLowerCase()}`);
  out.push(`${"\u1FB3".toLowerCase()}`);
  out.push(`${"\u1FBC".toLowerCase()}`);
  out.push(`${"\u1FC3".toLowerCase()}`);
  out.push(`${"\u1FCC".toLowerCase()}`);
  out.push(`${"\u1FF3".toLowerCase()}`);
  out.push(`${"\u1FFC".toLowerCase()}`);
  out.push(`${"\u1FB2".toLowerCase()}`);
  out.push(`${"\u1FB4".toLowerCase()}`);
  out.push(`${"\u1FC2".toLowerCase()}`);
  out.push(`${"\u1FC4".toLowerCase()}`);
  out.push(`${"\u1FF2".toLowerCase()}`);
  out.push(`${"\u1FF4".toLowerCase()}`);
  out.push(`${"\u1FB7".toLowerCase()}`);
  out.push(`${"\u1FC7".toLowerCase()}`);
  out.push(`${"\u1FF7".toLowerCase()}`);
  return out.join("\n");
}

export function String_prototype_toLowerCase_special_casing_conditional(): string {
  const out: string[] = [];
  out.push(`${"\u03A3".toLowerCase()}`);
  out.push(`${"A\u03A3".toLowerCase()}`);
  out.push(`${"\uD835\uDCA2\u03A3".toLowerCase()}`);
  out.push(`${"A.\u03A3".toLowerCase()}`);
  out.push(`${"A\u00AD\u03A3".toLowerCase()}`);
  out.push(`${"A\uD834\uDE42\u03A3".toLowerCase()}`);
  out.push(`${"\u0345\u03A3".toLowerCase()}`);
  out.push(`${"\u0391\u0345\u03A3".toLowerCase()}`);
  out.push(`${"A\u03A3B".toLowerCase()}`);
  out.push(`${"A\u03A3\uD835\uDCA2".toLowerCase()}`);
  out.push(`${"A\u03A3.b".toLowerCase()}`);
  out.push(`${"A\u03A3\u00ADB".toLowerCase()}`);
  out.push(`${"A\u03A3\uD834\uDE42B".toLowerCase()}`);
  out.push(`${"A\u03A3\u0345".toLowerCase()}`);
  out.push(`${"A\u03A3\u0345\u0391".toLowerCase()}`);
  return out.join("\n");
}

export function String_prototype_toLowerCase_supplementary_plane(): string {
  const out: string[] = [];
  out.push(`${"\uD801\uDC00".toLowerCase()}`);
  out.push(`${"\uD801\uDC01".toLowerCase()}`);
  out.push(`${"\uD801\uDC02".toLowerCase()}`);
  out.push(`${"\uD801\uDC03".toLowerCase()}`);
  out.push(`${"\uD801\uDC04".toLowerCase()}`);
  out.push(`${"\uD801\uDC05".toLowerCase()}`);
  out.push(`${"\uD801\uDC06".toLowerCase()}`);
  out.push(`${"\uD801\uDC07".toLowerCase()}`);
  out.push(`${"\uD801\uDC08".toLowerCase()}`);
  out.push(`${"\uD801\uDC09".toLowerCase()}`);
  out.push(`${"\uD801\uDC0A".toLowerCase()}`);
  out.push(`${"\uD801\uDC0B".toLowerCase()}`);
  out.push(`${"\uD801\uDC0C".toLowerCase()}`);
  out.push(`${"\uD801\uDC0D".toLowerCase()}`);
  out.push(`${"\uD801\uDC0E".toLowerCase()}`);
  out.push(`${"\uD801\uDC0F".toLowerCase()}`);
  out.push(`${"\uD801\uDC10".toLowerCase()}`);
  out.push(`${"\uD801\uDC11".toLowerCase()}`);
  out.push(`${"\uD801\uDC12".toLowerCase()}`);
  out.push(`${"\uD801\uDC13".toLowerCase()}`);
  out.push(`${"\uD801\uDC14".toLowerCase()}`);
  out.push(`${"\uD801\uDC15".toLowerCase()}`);
  out.push(`${"\uD801\uDC16".toLowerCase()}`);
  out.push(`${"\uD801\uDC17".toLowerCase()}`);
  out.push(`${"\uD801\uDC18".toLowerCase()}`);
  out.push(`${"\uD801\uDC19".toLowerCase()}`);
  out.push(`${"\uD801\uDC1A".toLowerCase()}`);
  out.push(`${"\uD801\uDC1B".toLowerCase()}`);
  out.push(`${"\uD801\uDC1C".toLowerCase()}`);
  out.push(`${"\uD801\uDC1D".toLowerCase()}`);
  out.push(`${"\uD801\uDC1E".toLowerCase()}`);
  out.push(`${"\uD801\uDC1F".toLowerCase()}`);
  out.push(`${"\uD801\uDC20".toLowerCase()}`);
  out.push(`${"\uD801\uDC21".toLowerCase()}`);
  out.push(`${"\uD801\uDC22".toLowerCase()}`);
  out.push(`${"\uD801\uDC23".toLowerCase()}`);
  out.push(`${"\uD801\uDC24".toLowerCase()}`);
  out.push(`${"\uD801\uDC25".toLowerCase()}`);
  out.push(`${"\uD801\uDC26".toLowerCase()}`);
  out.push(`${"\uD801\uDC27".toLowerCase()}`);
  return out.join("\n");
}

export function String_prototype_toUpperCase_S15_5_4_18_A1_T4_1() {
  const own_lowerCase = "".toUpperCase();
  const own_expected = "";
  return own_lowerCase.length;
}

export function String_prototype_toUpperCase_S15_5_4_18_A2_T1_1() {
  return "Hello, WoRlD!".toUpperCase();
}

export function String_prototype_toUpperCase_special_casing(): string {
  const out: string[] = [];
  out.push(`${"\u00DF".toUpperCase()}`);
  out.push(`${"\u0130".toUpperCase()}`);
  out.push(`${"\uFB00".toUpperCase()}`);
  out.push(`${"\uFB01".toUpperCase()}`);
  out.push(`${"\uFB02".toUpperCase()}`);
  out.push(`${"\uFB03".toUpperCase()}`);
  out.push(`${"\uFB04".toUpperCase()}`);
  out.push(`${"\uFB05".toUpperCase()}`);
  out.push(`${"\uFB06".toUpperCase()}`);
  out.push(`${"\u0587".toUpperCase()}`);
  out.push(`${"\uFB13".toUpperCase()}`);
  out.push(`${"\uFB14".toUpperCase()}`);
  out.push(`${"\uFB15".toUpperCase()}`);
  out.push(`${"\uFB16".toUpperCase()}`);
  out.push(`${"\uFB17".toUpperCase()}`);
  out.push(`${"\u0149".toUpperCase()}`);
  out.push(`${"\u0390".toUpperCase()}`);
  out.push(`${"\u03B0".toUpperCase()}`);
  out.push(`${"\u01F0".toUpperCase()}`);
  out.push(`${"\u1E96".toUpperCase()}`);
  out.push(`${"\u1E97".toUpperCase()}`);
  out.push(`${"\u1E98".toUpperCase()}`);
  out.push(`${"\u1E99".toUpperCase()}`);
  out.push(`${"\u1E9A".toUpperCase()}`);
  out.push(`${"\u1F50".toUpperCase()}`);
  out.push(`${"\u1F52".toUpperCase()}`);
  out.push(`${"\u1F54".toUpperCase()}`);
  out.push(`${"\u1F56".toUpperCase()}`);
  out.push(`${"\u1FB6".toUpperCase()}`);
  out.push(`${"\u1FC6".toUpperCase()}`);
  out.push(`${"\u1FD2".toUpperCase()}`);
  out.push(`${"\u1FD3".toUpperCase()}`);
  out.push(`${"\u1FD6".toUpperCase()}`);
  out.push(`${"\u1FD7".toUpperCase()}`);
  out.push(`${"\u1FE2".toUpperCase()}`);
  out.push(`${"\u1FE3".toUpperCase()}`);
  out.push(`${"\u1FE4".toUpperCase()}`);
  out.push(`${"\u1FE6".toUpperCase()}`);
  out.push(`${"\u1FE7".toUpperCase()}`);
  out.push(`${"\u1FF6".toUpperCase()}`);
  out.push(`${"\u1F80".toUpperCase()}`);
  out.push(`${"\u1F81".toUpperCase()}`);
  out.push(`${"\u1F82".toUpperCase()}`);
  out.push(`${"\u1F83".toUpperCase()}`);
  out.push(`${"\u1F84".toUpperCase()}`);
  out.push(`${"\u1F85".toUpperCase()}`);
  out.push(`${"\u1F86".toUpperCase()}`);
  out.push(`${"\u1F87".toUpperCase()}`);
  out.push(`${"\u1F88".toUpperCase()}`);
  out.push(`${"\u1F89".toUpperCase()}`);
  out.push(`${"\u1F8A".toUpperCase()}`);
  out.push(`${"\u1F8B".toUpperCase()}`);
  out.push(`${"\u1F8C".toUpperCase()}`);
  out.push(`${"\u1F8D".toUpperCase()}`);
  out.push(`${"\u1F8E".toUpperCase()}`);
  out.push(`${"\u1F8F".toUpperCase()}`);
  out.push(`${"\u1F90".toUpperCase()}`);
  out.push(`${"\u1F91".toUpperCase()}`);
  out.push(`${"\u1F92".toUpperCase()}`);
  out.push(`${"\u1F93".toUpperCase()}`);
  out.push(`${"\u1F94".toUpperCase()}`);
  out.push(`${"\u1F95".toUpperCase()}`);
  out.push(`${"\u1F96".toUpperCase()}`);
  out.push(`${"\u1F97".toUpperCase()}`);
  out.push(`${"\u1F98".toUpperCase()}`);
  out.push(`${"\u1F99".toUpperCase()}`);
  out.push(`${"\u1F9A".toUpperCase()}`);
  out.push(`${"\u1F9B".toUpperCase()}`);
  out.push(`${"\u1F9C".toUpperCase()}`);
  out.push(`${"\u1F9D".toUpperCase()}`);
  out.push(`${"\u1F9E".toUpperCase()}`);
  out.push(`${"\u1F9F".toUpperCase()}`);
  out.push(`${"\u1FA0".toUpperCase()}`);
  out.push(`${"\u1FA1".toUpperCase()}`);
  out.push(`${"\u1FA2".toUpperCase()}`);
  out.push(`${"\u1FA3".toUpperCase()}`);
  out.push(`${"\u1FA4".toUpperCase()}`);
  out.push(`${"\u1FA5".toUpperCase()}`);
  out.push(`${"\u1FA6".toUpperCase()}`);
  out.push(`${"\u1FA7".toUpperCase()}`);
  out.push(`${"\u1FA8".toUpperCase()}`);
  out.push(`${"\u1FA9".toUpperCase()}`);
  out.push(`${"\u1FAA".toUpperCase()}`);
  out.push(`${"\u1FAB".toUpperCase()}`);
  out.push(`${"\u1FAC".toUpperCase()}`);
  out.push(`${"\u1FAD".toUpperCase()}`);
  out.push(`${"\u1FAE".toUpperCase()}`);
  out.push(`${"\u1FAF".toUpperCase()}`);
  out.push(`${"\u1FB3".toUpperCase()}`);
  out.push(`${"\u1FBC".toUpperCase()}`);
  out.push(`${"\u1FC3".toUpperCase()}`);
  out.push(`${"\u1FCC".toUpperCase()}`);
  out.push(`${"\u1FF3".toUpperCase()}`);
  out.push(`${"\u1FFC".toUpperCase()}`);
  out.push(`${"\u1FB2".toUpperCase()}`);
  out.push(`${"\u1FB4".toUpperCase()}`);
  out.push(`${"\u1FC2".toUpperCase()}`);
  out.push(`${"\u1FC4".toUpperCase()}`);
  out.push(`${"\u1FF2".toUpperCase()}`);
  out.push(`${"\u1FF4".toUpperCase()}`);
  out.push(`${"\u1FB7".toUpperCase()}`);
  out.push(`${"\u1FC7".toUpperCase()}`);
  out.push(`${"\u1FF7".toUpperCase()}`);
  return out.join("\n");
}

export function String_prototype_toUpperCase_supplementary_plane(): string {
  const out: string[] = [];
  out.push(`${"\uD801\uDC28".toUpperCase()}`);
  out.push(`${"\uD801\uDC29".toUpperCase()}`);
  out.push(`${"\uD801\uDC2A".toUpperCase()}`);
  out.push(`${"\uD801\uDC2B".toUpperCase()}`);
  out.push(`${"\uD801\uDC2C".toUpperCase()}`);
  out.push(`${"\uD801\uDC2D".toUpperCase()}`);
  out.push(`${"\uD801\uDC2E".toUpperCase()}`);
  out.push(`${"\uD801\uDC2F".toUpperCase()}`);
  out.push(`${"\uD801\uDC30".toUpperCase()}`);
  out.push(`${"\uD801\uDC31".toUpperCase()}`);
  out.push(`${"\uD801\uDC32".toUpperCase()}`);
  out.push(`${"\uD801\uDC33".toUpperCase()}`);
  out.push(`${"\uD801\uDC34".toUpperCase()}`);
  out.push(`${"\uD801\uDC35".toUpperCase()}`);
  out.push(`${"\uD801\uDC36".toUpperCase()}`);
  out.push(`${"\uD801\uDC37".toUpperCase()}`);
  out.push(`${"\uD801\uDC38".toUpperCase()}`);
  out.push(`${"\uD801\uDC39".toUpperCase()}`);
  out.push(`${"\uD801\uDC3A".toUpperCase()}`);
  out.push(`${"\uD801\uDC3B".toUpperCase()}`);
  out.push(`${"\uD801\uDC3C".toUpperCase()}`);
  out.push(`${"\uD801\uDC3D".toUpperCase()}`);
  out.push(`${"\uD801\uDC3E".toUpperCase()}`);
  out.push(`${"\uD801\uDC3F".toUpperCase()}`);
  out.push(`${"\uD801\uDC40".toUpperCase()}`);
  out.push(`${"\uD801\uDC41".toUpperCase()}`);
  out.push(`${"\uD801\uDC42".toUpperCase()}`);
  out.push(`${"\uD801\uDC43".toUpperCase()}`);
  out.push(`${"\uD801\uDC44".toUpperCase()}`);
  out.push(`${"\uD801\uDC45".toUpperCase()}`);
  out.push(`${"\uD801\uDC46".toUpperCase()}`);
  out.push(`${"\uD801\uDC47".toUpperCase()}`);
  out.push(`${"\uD801\uDC48".toUpperCase()}`);
  out.push(`${"\uD801\uDC49".toUpperCase()}`);
  out.push(`${"\uD801\uDC4A".toUpperCase()}`);
  out.push(`${"\uD801\uDC4B".toUpperCase()}`);
  out.push(`${"\uD801\uDC4C".toUpperCase()}`);
  out.push(`${"\uD801\uDC4D".toUpperCase()}`);
  out.push(`${"\uD801\uDC4E".toUpperCase()}`);
  out.push(`${"\uD801\uDC4F".toUpperCase()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_1_8(): string {
  const out: string[] = [];
  const strObj = String("    abc");
  out.push(`${strObj.trim()}`);
  out.push(`${strObj.toString()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_2_44(): string {
  const out: string[] = [];
  const str = "SD咕噜";
  out.push(`${str.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_1(): string {
  const out: string[] = [];
  const lineTerminatorsStr = "\u000A\u000D\u2028\u2029";
  out.push(`${lineTerminatorsStr.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_10(): string {
  const out: string[] = [];
  out.push(`${"\u0000".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_11(): string {
  const out: string[] = [];
  out.push(`${"\0\u0000abc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_12(): string {
  const out: string[] = [];
  out.push(`${"abc\0\u0000".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_13(): string {
  const out: string[] = [];
  out.push(`${"\0\u0000abc\0\u0000".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_14(): string {
  const out: string[] = [];
  out.push(`${"a\0\u0000bc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_2(): string {
  const out: string[] = [];
  const whiteSpacesStr = "\u0009\u000A\u000B\u000C\u000D\u0020\u00A0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000\uFEFF";
  out.push(`${whiteSpacesStr.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_3(): string {
  const out: string[] = [];
  const lineTerminatorsStr = "\u000A\u000D\u2028\u2029";
  const whiteSpacesStr = "\u0009\u000A\u000B\u000C\u000D\u0020\u00A0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000\uFEFF";
  const str = whiteSpacesStr + lineTerminatorsStr;
  out.push(`${str.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_4(): string {
  const out: string[] = [];
  const lineTerminatorsStr = "\u000A\u000D\u2028\u2029";
  const whiteSpacesStr = "\u0009\u000A\u000B\u000C\u000D\u0020\u00A0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000\uFEFF";
  const str = whiteSpacesStr + lineTerminatorsStr + "abc";
  out.push(`${str.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_5(): string {
  const out: string[] = [];
  const lineTerminatorsStr = "\u000A\u000D\u2028\u2029";
  const whiteSpacesStr = "\u0009\u000A\u000B\u000C\u000D\u0020\u00A0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000\uFEFF";
  const str = "abc" + whiteSpacesStr + lineTerminatorsStr;
  out.push(`${str.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_6(): string {
  const out: string[] = [];
  const lineTerminatorsStr = "\u000A\u000D\u2028\u2029";
  const whiteSpacesStr = "\u0009\u000A\u000B\u000C\u000D\u0020\u00A0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000\uFEFF";
  const str = whiteSpacesStr + lineTerminatorsStr + "abc" + whiteSpacesStr + lineTerminatorsStr;
  out.push(`${str.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_7(): string {
  const out: string[] = [];
  const lineTerminatorsStr = "\u000A\u000D\u2028\u2029";
  const whiteSpacesStr = "\u0009\u000A\u000B\u000C\u000D\u0020\u00A0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000\uFEFF";
  const str = "ab" + whiteSpacesStr + lineTerminatorsStr + "cd";
  out.push(`${str.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_8(): string {
  const out: string[] = [];
  out.push(`${"\0\u0000".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_3_9(): string {
  const out: string[] = [];
  out.push(`${"\0".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_1(): string {
  const out: string[] = [];
  const s = "\u0009a b\
c \u0009"
  out.push(`${s.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_10(): string {
  const out: string[] = [];
  out.push(`${"\uFEFFabc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_11(): string {
  const out: string[] = [];
  out.push(`${"abc\u0009".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_12(): string {
  const out: string[] = [];
  out.push(`${"abc\u000B".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_13(): string {
  const out: string[] = [];
  out.push(`${"abc\u000C".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_14(): string {
  const out: string[] = [];
  out.push(`${"abc\u0020".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_16(): string {
  const out: string[] = [];
  out.push(`${"abc\u00A0".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_18(): string {
  const out: string[] = [];
  out.push(`${"abc\uFEFF".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_19(): string {
  const out: string[] = [];
  out.push(`${"\u0009abc\u0009".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_2(): string {
  const out: string[] = [];
  out.push(`${" \u0009abc \u0009".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_20(): string {
  const out: string[] = [];
  out.push(`${"\u000Babc\u000B".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_21(): string {
  const out: string[] = [];
  out.push(`${"\u000Cabc\u000C".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_22(): string {
  const out: string[] = [];
  out.push(`${"\u0020abc\u0020".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_24(): string {
  const out: string[] = [];
  out.push(`${"\u00A0abc\u00A0".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_27(): string {
  const out: string[] = [];
  out.push(`${"\u0009\u0009".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_28(): string {
  const out: string[] = [];
  out.push(`${"\u000B\u000B".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_29(): string {
  const out: string[] = [];
  out.push(`${"\u000C\u000C".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_3(): string {
  const out: string[] = [];
  out.push(`${"\u0009abc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_30(): string {
  const out: string[] = [];
  out.push(`${"\u0020\u0020".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_32(): string {
  const out: string[] = [];
  out.push(`${"\u00A0\u00A0".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_34(): string {
  const out: string[] = [];
  out.push(`${"\uFEFF\uFEFF".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_35(): string {
  const out: string[] = [];
  out.push(`${"ab\u0009c".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_36(): string {
  const out: string[] = [];
  out.push(`${"ab\u000Bc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_37(): string {
  const out: string[] = [];
  out.push(`${"ab\u000Cc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_38(): string {
  const out: string[] = [];
  out.push(`${"ab\u0020c".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_39(): string {
  const out: string[] = [];
  out.push(`${"ab\u0085c".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_4(): string {
  const out: string[] = [];
  out.push(`${"\u000Babc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_40(): string {
  const out: string[] = [];
  out.push(`${"ab\u00A0c".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_41(): string {
  const out: string[] = [];
  out.push(`${"ab\u200Bc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_42(): string {
  const out: string[] = [];
  out.push(`${"ab\uFEFFc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_43(): string {
  const out: string[] = [];
  out.push(`${"\u000Aabc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_44(): string {
  const out: string[] = [];
  out.push(`${"\u000Dabc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_45(): string {
  const out: string[] = [];
  out.push(`${"\u2028abc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_46(): string {
  const out: string[] = [];
  out.push(`${"\u2029abc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_47(): string {
  const out: string[] = [];
  out.push(`${"abc\u000A".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_48(): string {
  const out: string[] = [];
  out.push(`${"abc\u000D".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_49(): string {
  const out: string[] = [];
  out.push(`${"abc\u2028".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_5(): string {
  const out: string[] = [];
  out.push(`${"\u000Cabc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_50(): string {
  const out: string[] = [];
  out.push(`${"abc\u2029".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_51(): string {
  const out: string[] = [];
  out.push(`${"\u000Aabc\u000A".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_52(): string {
  const out: string[] = [];
  out.push(`${"\u000Dabc\u000D".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_53(): string {
  const out: string[] = [];
  out.push(`${"\u2028abc\u2028".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_54(): string {
  const out: string[] = [];
  out.push(`${"\u2029abc\u2029".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_55(): string {
  const out: string[] = [];
  out.push(`${"\u000A\u000A".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_56(): string {
  const out: string[] = [];
  out.push(`${"\u000D\u000D".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_57(): string {
  const out: string[] = [];
  out.push(`${"\u2028\u2028".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_58(): string {
  const out: string[] = [];
  out.push(`${"\u2029\u2029".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_59(): string {
  const out: string[] = [];
  const s = "\u2029\
           abc";
  out.push(`${s.trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_6(): string {
  const out: string[] = [];
  out.push(`${"\u0020abc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_60(): string {
  const out: string[] = [];
  out.push(`${"    ".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_15_5_4_20_4_8(): string {
  const out: string[] = [];
  out.push(`${"\u00A0abc".trim()}`);
  return out.join("\n");
}

export function String_prototype_trim_u180e(): string {
  const out: string[] = [];
  out.push(`${"_\u180E".trim()}`);
  out.push(`${"\u180E".trim()}`);
  out.push(`${"\u180E_".trim()}`);
  return out.join("\n");
}

export function String_prototype_trimEnd_this_value_object_toprimitive_meth_priority_1() {
  let toPrimitiveAccessed = 0;
  return toPrimitiveAccessed;
}

export function String_prototype_trimEnd_this_value_object_toprimitive_meth_priority_3() {
  let toStringAccessed = 0;
  return toStringAccessed;
}

export function String_prototype_trimEnd_this_value_object_toprimitive_meth_priority_4() {
  let valueOfAccessed = 0;
  return valueOfAccessed;
}

export function staging_String_15_5_4_7(): string {
  const out: string[] = [];
  out.push(`${"123".indexOf("", -1)}`);
  out.push(`${"123".indexOf("", 0)}`);
  out.push(`${"123".indexOf("", 1)}`);
  out.push(`${"123".indexOf("", 3)}`);
  out.push(`${"123".indexOf("", 4)}`);
  out.push(`${"123".indexOf("", 12345)}`);
  return out.join("\n");
}

export function staging_String_AdvanceStringIndex_6() {
  return "\uD83D\uDC38\uD83D\uDC39X\uD83D\uDC3A".replace(/\uD83D\uDC38|X|/gu, "");
}

export function staging_String_AdvanceStringIndex_9() {
  return "\uD83D\uDC38\uD83D\uDC39X\uD83D\uDC3A".replace(/\uD83D\uDC38|X|/gu, "x");
}

export function staging_String_fromCodePoint_5() {
  return String.fromCodePoint();
}

export function staging_String_fromCodePoint_6() {
  return String.fromCodePoint(-0);
}

export function staging_String_fromCodePoint_7() {
  return String.fromCodePoint(0);
}

export function staging_String_fromCodePoint_8() {
  return String.fromCodePoint(0x1D306);
}

export function staging_String_fromCodePoint_9() {
  return String.fromCodePoint(0x1D306, 0x61, 0x1D307);
}

export function staging_String_fromCodePoint_10() {
  return String.fromCodePoint(0x61, 0x62, 0x1D307);
}

export function staging_String_fromCodePoint_17(): void {
  String.fromCodePoint(0x10FFFF + 1);
}

export function staging_String_fromCodePoint_21(): void {
  String.fromCodePoint(toI64(NaN));
}

export function staging_String_fromCodePoint_24() {
  return String.fromCodePoint(0x31);
}

export function staging_String_fromCodePoint_25() {
  return String.fromCodePoint(0x31, 0x32);
}

export function staging_String_fromCodePoint_26() {
  return String.fromCodePoint(0x31, 0x32, 0x33);
}

export function staging_String_fromCodePoint_27() {
  return String.fromCodePoint(0x31, 0x32, 0x33, 0x34);
}

export function staging_String_fromCodePoint_28() {
  return String.fromCodePoint(0x31, 0x32, 0x33, 0x34, 0x35);
}

export function staging_String_fromCodePoint_29() {
  return String.fromCodePoint(0x31, 0x32, 0x33, 0x34, 0x35, 0x36);
}

export function staging_String_replaceAll_6(): void {
  const got = "".replaceAll(/a/g, "");
}

export function staging_String_replaceAll_11() {
  return "aba".replace(/a/g, "c");
}

export function staging_String_search_3() {
  return "abcAbcABC".search(/abc/);
}

export function staging_String_split_01_1() {
  let order = "";
  return order;
}

export function staging_String_string_pad_start_end_2() {
  return "lame";
}

export function staging_String_string_pad_start_end_16() {
  return "nulln.";
}

export function staging_String_string_pad_start_end_17() {
  return ".nulln";
}

export function staging_String_string_pad_start_end_18() {
  return "[obje.";
}

export function staging_String_string_pad_start_end_19() {
  return ".[obje";
}

export function staging_String_string_pad_start_end_20() {
  return "1,2,3.";
}

export function staging_String_string_pad_start_end_21() {
  return ".1,2,3";
}

export function staging_String_string_pad_start_end_22() {
  return "aaaaa.";
}

export function staging_String_string_pad_start_end_23() {
  return ".aaaaa";
}

export function staging_String_string_pad_start_end_24() {
  return "     .";
}

export function staging_String_string_pad_start_end_25() {
  return ".     ";
}

export function staging_String_string_pad_start_end_28() {
  return "Tilda";
}

export function staging_String_string_pad_start_end_32() {
  return 1;
}

export function staging_String_string_space_trim(): string {
  const out: string[] = [];
  const onlySpace = String.fromCharCode(
    0x0009 ,
    0x000A ,
    0x000B ,
    0x000C ,
    0x000D ,
    0x0020 ,
    0x00A0 ,
    0x1680 ,
    0x2000 ,
    0x2001 ,
    0x2002 ,
    0x2003 ,
    0x2004 ,
    0x2005 ,
    0x2006 ,
    0x2007 ,
    0x2008 ,
    0x2009 ,
    0x200A ,
    0x2028 ,
    0x2029 ,
    0x202F ,
    0x205F ,
    0x3000 ,
    0xFEFF 
);
  out.push(`${onlySpace.trim()}`);
  out.push(`${(onlySpace + 'aaaa').trim()}`);
  out.push(`${('aaaa' + onlySpace).trim()}`);
  out.push(`${(onlySpace + 'aaaa' + onlySpace).trim()}`);
  return out.join("\n");
}

export function staging_String_two_length_nonlatin_indexOf(): string {
  const out: string[] = [];
  const BUGNUMBER = 1801690;
  const summary = "indexOf function doesn't work correctly with polish letters";
  out.push(`${"AB".indexOf("Ał")}`);
  return out.join("\n");
}

export function staging_String_unicode_braced_1() {
  return "\u{0}";
}

export function staging_String_unicode_braced_2() {
  return "\u{1}";
}

export function staging_String_unicode_braced_3() {
  return "\u{10}";
}

export function staging_String_unicode_braced_4() {
  return "\u{100}";
}

export function staging_String_unicode_braced_5() {
  return "\u{1000}";
}

export function staging_String_unicode_braced_6() {
  return "\u{D7FF}";
}

export function staging_String_unicode_braced_11() {
  return "\u{E000}";
}

export function staging_String_unicode_braced_12() {
  return "\u{10000}";
}

export function staging_String_unicode_braced_13() {
  return "\u{100000}";
}

export function staging_String_unicode_braced_14() {
  return "\u{10FFFF}";
}

export function staging_String_unicode_braced_15() {
  return "\u{10ffff}";
}

export function staging_String_unicode_braced_16() {
  return "A\u{1}\u{10}B\u{100}\u{1000}\u{10000}C\u{100000}";
}

export function staging_String_unicode_braced_17() {
  return '\u{10ffff}';
}

export function staging_String_unicode_braced_18() {
  return `\u{10ffff}`;
}

export function staging_String_unicode_braced_19() {
  return `\u{10ffff}${""}`;
}

export function staging_String_unicode_braced_20() {
  return `${""}\u{10ffff}`;
}

export function staging_String_unicode_braced_21() {
  return `${""}\u{10ffff}${""}`;
}

export function staging_String_unicode_braced_22() {
  return "\u{00}";
}

export function staging_String_unicode_braced_23() {
  return "\u{00000000000000000}";
}

export function staging_String_unicode_braced_24() {
  return "\u{00000000000001000}";
}

export function staging_String_unicode_braced_26() {
  return "\U{0}";
}
