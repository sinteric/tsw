export function RegExp_S15_10_2_10_A1_1_T1_1() {
  const arr = /\t/.exec("\u0009");
  return (arr === null) || (arr[0] !== "\u0009");
}

export function RegExp_S15_10_2_10_A1_2_T1_1() {
  const arr = /\n/.exec("\u000A");
  return (arr === null) || (arr[0] !== "\u000A");
}

export function RegExp_S15_10_2_10_A1_3_T1_1() {
  const arr = /\v/.exec("\u000B");
  return (arr === null) || (arr[0] !== "\u000B");
}

export function RegExp_S15_10_2_10_A1_4_T1_1() {
  const arr = /\f/.exec("\u000C");
  return (arr === null) || (arr[0] !== "\u000C");
}

export function RegExp_S15_10_2_10_A1_5_T1_1() {
  const arr = /\r/.exec("\u000D");
  return (arr === null) || (arr[0] !== "\u000D");
}

export function RegExp_S15_10_2_10_A3_1_T1_1() {
  const arr = /\x00/.exec("\u0000");
  return (arr === null) || (arr[0] !== "\u0000");
}

export function RegExp_S15_10_2_10_A4_1_T1_1() {
  const arr = /\u0000/.exec("\u0000");
  return (arr === null) || (arr[0] !== "\u0000");
}

export function RegExp_S15_10_2_11_A1_T1_1() {
  const arr = /\0/.exec("\u0000");
  return (arr === null) || (arr[0] !== "\u0000");
}

export function RegExp_S15_10_2_11_A1_T4(): string {
  const out: string[] = [];
  const arr = /(A)\1/.exec("AA");
  out.push(`${(arr === null) || (arr[0] !== "AA")}`);
  out.push(`${(arr === null) || (arr[1] !== "A")}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_11_A1_T5(): string {
  const out: string[] = [];
  const arr = /\1(A)/.exec("AA");
  out.push(`${(arr === null) || (arr[0] !== "A")}`);
  out.push(`${(arr === null) || (arr[1] !== "A")}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_11_A1_T6(): string {
  const out: string[] = [];
  const arr = /(A)\1(B)\2/.exec("AABB");
  out.push(`${(arr === null) || (arr[0] !== "AABB")}`);
  out.push(`${(arr === null) || (arr[1] !== "A")}`);
  out.push(`${(arr === null) || (arr[2] !== "B")}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_11_A1_T7(): string {
  const out: string[] = [];
  const arr = /\1(A)(B)\2/.exec("ABB");
  out.push(`${(arr === null) || (arr[0] !== "ABB")}`);
  out.push(`${(arr === null) || (arr[1] !== "A")}`);
  out.push(`${(arr === null) || (arr[2] !== "B")}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_11_A1_T8(): string {
  const out: string[] = [];
  const arr = /((((((((((A))))))))))\1\2\3\4\5\6\7\8\9\10/.exec("AAAAAAAAAAA");
  out.push(`${(arr === null) || (arr[0] !== "AAAAAAAAAAA")}`);
  for (let i = 1; i <= 10; i++) {
    out.push(`${(arr === null) || (arr[i] !== "A")}`);
}
  return out.join("\n");
}

export function RegExp_S15_10_2_11_A1_T9(): string {
  const out: string[] = [];
  const arr = /((((((((((A))))))))))\10\9\8\7\6\5\4\3\2\1/.exec("AAAAAAAAAAA");
  out.push(`${(arr === null) || (arr[0] !== "AAAAAAAAAAA")}`);
  for (let i = 1; i <= 10; i++) {
    out.push(`${(arr === null) || (arr[i] !== "A")}`);
}
  return out.join("\n");
}

export function RegExp_S15_10_2_13_A1_T1(): string {
  const out: string[] = [];
  const own_executed = /[]a/.test("\0a\0a");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_13_A1_T2(): string {
  const out: string[] = [];
  const own_executed = /a[]/.test("\0a\0a");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_13_A1_T7(): string {
  const out: string[] = [];
  const own_executed = /ab[erst]de/.test("abcde");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_13_A2_T6(): string {
  const out: string[] = [];
  const own_executed = /a[^b]c/.test("abc");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_3_A1_T5(): string {
  const out: string[] = [];
  const own_executed = /\d{3}|[a-z]{4}/.test("2, 12 and 23 AND 0.00.1");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_3_A1_T7(): string {
  const out: string[] = [];
  const own_executed = /ab|cd|ef/.test("AEKFCD");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_6_A1_T1(): string {
  const out: string[] = [];
  const own_executed = /s$/.test("pairs\nmakes\tdouble");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_6_A2_T1(): string {
  const out: string[] = [];
  const own_executed = /^m/.test("pairs\nmakes\tdouble");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_6_A2_T7(): string {
  const out: string[] = [];
  const own_executed = /^..^e/.test("ab\ncde");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_6_A2_T8(): string {
  const out: string[] = [];
  const own_executed = /^xxx/.test("yyyyy");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_6_A3_T13(): string {
  const out: string[] = [];
  const own_executed = /op\b/.test("pilot\nsoviet robot\topenoffice");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_6_A3_T15(): string {
  const out: string[] = [];
  const own_executed = /\be/.test("pilot\nsoviet robot\topenoffic\u0065");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_6_A3_T3(): string {
  const out: string[] = [];
  const own_executed = /\bot/.test("pilot\nsoviet robot\topenoffice");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_6_A3_T5(): string {
  const out: string[] = [];
  const own_executed = /so\b/.test("pilot\nsoviet robot\topenoffice");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_6_A3_T9(): string {
  const out: string[] = [];
  const own_executed = /r\b/.test("pilot\nsoviet robot\topenoffice");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A1_T2(): string {
  const out: string[] = [];
  const own_executed = /\d{2,4}/.test("the 7 movie");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A1_T9(): string {
  const out: string[] = [];
  const own_executed = /b{42,93}c/.test("aaabbbbcccddeeeefffff");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A2_T4(): string {
  const out: string[] = [];
  const own_executed = /b{8}/.test("aaabbbbcccddeeeefffff");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A3_T10(): string {
  const out: string[] = [];
  const own_executed = /o+/.test("abcdefg");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A3_T3(): string {
  const out: string[] = [];
  const own_executed = /\s+java\s+/.test("\t javax package");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A3_T4(): string {
  const out: string[] = [];
  const own_executed = /\s+java\s+/.test("java\n\nobject");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A4_T21(): string {
  const out: string[] = [];
  const own_executed = /[xyz]*1/.test('a0.b2.c3');
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A4_T8(): string {
  const out: string[] = [];
  const own_executed = /["'][^"']*["']/.test('alice cries out: don\'t');
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A5_T3(): string {
  const out: string[] = [];
  const own_executed = /java(script)?/.test("state: both Java and JavaScript used in web development");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_7_A6_T2(): string {
  const out: string[] = [];
  const own_executed = /b{8,}c/.test("aaabbbbcccddeeeefffff");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_8_A1_T5(): string {
  const out: string[] = [];
  const own_executed = /[Jj]ava([Ss]cript)?(?=\:)/.test("rhino is JavaScript engine");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_8_A2_T3(): string {
  const out: string[] = [];
  const own_executed = /Java(?!Script)([A-Z]\w*)/.test("using of Java language");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_8_A2_T4(): string {
  const out: string[] = [];
  const own_executed = /Java(?!Script)([A-Z]\w*)/.test("i'm a JavaScripter ");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_8_A2_T8(): string {
  const out: string[] = [];
  const own_executed = /(\.(?!com|org)|\/)/.test("ah.com");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_8_A3_T18(): string {
  const out: string[] = [];
  const own_replaced = "To sign up click |here|https:www.xxxx.org/subscribe.htm|".replace(/(\|)([\w\x81-\xff ]*)(\|)([\/a-z][\w:\/\.]*\.[a-z]{3,4})(\|)/ig, (found, g1, g2, g3, g4) => `<a href="${g4}">${g2}</a>`);
  const own_expected = 'To sign up click <a href="https:www.xxxx.org/subscribe.htm">here</a>';
  out.push(`${own_replaced}`);
  return out.join("\n");
}

export function RegExp_S15_10_2_8_A3_T3(): string {
  const out: string[] = [];
  const own_executed = /([Jj]ava([Ss]cript)?)\sis\s(fun\w*)/.test("Developing with JavaScript is dangerous, do not try it without assistance");
  out.push(`${!own_executed}`);
  return out.join("\n");
}

export function RegExp_S15_10_4_1_A8_T1_1() {
  const own_re = /a|b/i;
  return own_re.ignoreCase;
}

export function RegExp_S15_10_4_1_A8_T1_2() {
  const own_re = /a|b/i;
  return own_re.multiline;
}

export function RegExp_S15_10_4_1_A8_T1_3() {
  const own_re = /a|b/i;
  return own_re.global;
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_1() {
  return /x$/u.test("x");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_2() {
  return /x$/um.test("x");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_3() {
  return !/x$/u.test("xy");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_4() {
  return !/x$/um.test("xy");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_9() {
  return /$/u.test("");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_13() {
  return /x(?=$)/u.test("x");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_14() {
  return !/x(?=$)/u.test("xy");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_15() {
  return !/x(?!$)/u.test("x");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_16() {
  return /x(?!$)/u.test("xy");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_17() {
  return /(?<=x$)/u.test("x");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_18() {
  return !/(?<=x$)/u.test("xy");
}

export function RegExp_buffer_boundaries_slash_lower_case_z_matches_end_of_buffer_u_mode_20() {
  return !/(?<!$)$/u.test("x");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_1() {
  return /^x/u.test("x");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_2() {
  return /^x/um.test("x");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_3() {
  return !/^x/u.test("yx");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_4() {
  return !/^x/um.test("yx");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_5() {
  return !/^x/u.test("\nx");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_6() {
  return !/^x/um.test("\nx");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_13() {
  return /^/u.test("");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_17() {
  return /(?=^x)/u.test("x");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_18() {
  return !/x(?=^)/u.test("xx");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_19() {
  return /(?<=^)x/u.test("x");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_20() {
  return !/(?<=^)x/u.test("yx");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_21() {
  return !/(?<=^)x/um.test("\nx");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_22() {
  return /(?<=^y)x/u.test("yx");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_23() {
  return !/(?<=^y)x/u.test("zyx");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_30() {
  return "xx".replace(/^x/ug, "y");
}

export function RegExp_buffer_boundaries_slash_upper_case_a_matches_start_of_buffer_u_mode_31() {
  return "x\nx".replace(/^x/umg, "y");
}

export function RegExp_buffer_boundaries_slash_upper_case_z_matches_lineterminatorsequence_end_of_buffer_u_mode_11() {
  return /x\r$\n/u.test("x\r\n");
}

export function RegExp_character_class_escape_non_whitespace_u180e(): string {
  const out: string[] = [];
  const str = String.fromCharCode(0x180E);
  out.push(`${str.replace(/\S+/g, "test262")}`);
  return out.join("\n");
}

export function RegExp_duplicate_flags_1(): void {
  const got = parseRegExp("", "migg");
}

export function RegExp_duplicate_flags_2(): void {
  const got = parseRegExp("", "ii");
}

export function RegExp_duplicate_flags_3(): void {
  const got = parseRegExp("", "mm");
}

export function RegExp_duplicate_flags_4(): void {
  const got = parseRegExp("", "ss");
}

export function RegExp_duplicate_flags_5(): void {
  const got = parseRegExp("", "uu");
}

export function RegExp_duplicate_flags_6(): void {
  const got = parseRegExp("", "yy");
}

export function RegExp_duplicate_flags_7(): void {
  const got = parseRegExp("", "dd");
}

export function RegExp_match_indices_indices_array_non_unicode_match_4() {
  return "𝐁".length;
}

export function RegExp_match_indices_indices_array_non_unicode_match_5() {
  return "\u{1d401}".length;
}

export function RegExp_match_indices_indices_array_non_unicode_match_6() {
  return "\uD835\uDC01".length;
}

export function RegExp_match_indices_indices_array_unicode_match_7() {
  return 2;
}

export function RegExp_named_groups_groups_object_undefined_3() {
  const re = /./;
  const result = re.exec("a");
  return "a";
}

export function RegExp_named_groups_groups_object_undefined_4() {
  const re = /./;
  const result = re.exec("a");
  return 0;
}

export function RegExp_named_groups_groups_object_undefined_6() {
  const re = /./;
  return "$<a>";
}

export function RegExp_named_groups_groups_object_unmatched_3() {
  const re = /(?<a>a).|(?<x>x)/;
  const result = re.exec("ab");
  return "ab";
}

export function RegExp_named_groups_groups_object_unmatched_4() {
  const re = /(?<a>a).|(?<x>x)/;
  const result = re.exec("ab");
  return "a";
}

export function RegExp_named_groups_groups_object_unmatched_6() {
  const re = /(?<a>a).|(?<x>x)/;
  const result = re.exec("ab");
  return 0;
}

export function RegExp_named_groups_groups_object_unmatched_9() {
  const re = /(?<a>a).|(?<x>x)/;
  return "a";
}

export function RegExp_named_groups_groups_object_unmatched_10() {
  const re = /(?<a>a).|(?<x>x)/;
  return "";
}

export function RegExp_named_groups_lookbehind_2() {
  return "c";
}

export function RegExp_named_groups_lookbehind_3() {
  return "b";
}

export function RegExp_named_groups_lookbehind_4() {
  return "a";
}

export function RegExp_named_groups_non_unicode_property_names(): string {
  const out: string[] = [];
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${/(?<\u0041>.)/.test("a")}`);
  out.push(`${/(?<A>.)/.test("a")}`);
  out.push(`${/(?<\u0041>.)/.test("a")}`);
  return out.join("\n");
}

export function RegExp_named_groups_string_replace_escaped(): string {
  const out: string[] = [];
  let source = "(?<fst>.)";
  for (let flags of ["", "u"]) {
  let re = parseRegExp(source, flags);
  out.push(`${"$<fst>bc"}`);
}
  return out.join("\n");
}

export function RegExp_named_groups_string_replace_get(): string {
  const out: string[] = [];
  let source = "(?<fst>.)(?<snd>.)|(?<thd>x)";
  for (let flags of ["g", "gu"]) {
  let re = parseRegExp(source, flags);
  out.push(`${"badc"}`);
}
  for (let flags of ["", "u"]) {
  let re = parseRegExp(source, flags);
  out.push(`${"bacd"}`);
}
  return out.join("\n");
}

export function RegExp_named_groups_string_replace_missing(): string {
  const out: string[] = [];
  let source = "(?<fst>.)(?<snd>.)|(?<thd>x)";
  for (let flags of ["", "u"]) {
  let re = parseRegExp(source, flags);
  out.push(`${"cd"}`);
  out.push(`${"cd"}`);
  out.push(`${"cd"}`);
  out.push(`${"cd"}`);
}
  for (let flags of ["g", "gu"]) {
  let re = parseRegExp(source, flags);
  out.push(`${""}`);
  out.push(`${""}`);
  out.push(`${""}`);
  out.push(`${""}`);
}
  return out.join("\n");
}

export function RegExp_named_groups_string_replace_nocaptures(): string {
  const out: string[] = [];
  let source = "(.)(.)|(x)";
  for (let flags of ["", "u"]) {
  let re = parseRegExp(source, flags);
  out.push(`${"$<snd>$<fst>cd"}`);
  out.push(`${"bacd"}`);
  out.push(`${"cd"}`);
  out.push(`${"$<sndcd"}`);
  out.push(`${"$<sndacd"}`);
  out.push(`${"$<42a>cd"}`);
  out.push(`${"$<fth>cd"}`);
  out.push(`${"$<a>cd"}`);
}
  return out.join("\n");
}

export function RegExp_named_groups_string_replace_unclosed(): string {
  const out: string[] = [];
  let source = "(?<fst>.)(?<snd>.)|(?<thd>x)";
  for (let flags of ["", "u"]) {
  let re = parseRegExp(source, flags);
  out.push(`${"$<sndcd"}`);
}
  for (let flags of ["g", "gu"]) {
  let re = parseRegExp(source, flags);
  out.push(`${"$<snd$<snd"}`);
}
  return out.join("\n");
}

export function RegExp_named_groups_string_replace_undefined(): string {
  const out: string[] = [];
  let source = "(?<fst>.)(?<snd>.)|(?<thd>x)";
  for (let flags of ["g", "gu"]) {
  let re = parseRegExp(source, flags);
  out.push(`${""}`);
}
  for (let flags of ["", "u"]) {
  let re = parseRegExp(source, flags);
  out.push(`${"cd"}`);
}
  return out.join("\n");
}

export function RegExp_named_groups_unicode_property_names(): string {
  const out: string[] = [];
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${"a"}`);
  out.push(`${/(?<a\uD801\uDCA4>.)/u.test("a")}`);
  out.push(`${/(?<\u0041>.)/u.test("a")}`);
  out.push(`${/(?<\u{0041}>.)/u.test("a")}`);
  out.push(`${/(?<a\u{104A4}>.)/u.test("a")}`);
  out.push(`${/(?<A>.)/u.test("a")}`);
  out.push(`${/(?<a𐒤>.)/u.test("a")}`);
  out.push(`${(/(?<\u{0041}>.)/u).test("a")}`);
  out.push(`${/(?<a\u{104A4}>.)/u.test("a")}`);
  out.push(`${/(?<\u0041>.)/u.test("a")}`);
  return out.join("\n");
}

export function RegExp_property_escapes_character_class_1() {
  return /[\p{Hex}\P{Hex}]/u.test('\u{1D306}');
}

export function RegExp_property_escapes_generated_Any_1() {
  return !/\P{Any}/u.test("");
}

export function RegExp_prototype_Symbol_replace_named_groups_fn_1() {
  let replacerCalls = 0;
  return replacerCalls;
}

export function RegExp_prototype_Symbol_search_set_lastindex_restore_2() {
  let latestValue = 86;
  return latestValue;
}

export function RegExp_prototype_Symbol_split_str_set_lastindex_match_1() {
  let indices = '';
  return indices;
}

export function RegExp_prototype_dotAll_this_val_regexp_1() {
  return /./.dotAll;
}

export function RegExp_prototype_dotAll_this_val_regexp_2() {
  return /./i.dotAll;
}

export function RegExp_prototype_dotAll_this_val_regexp_3() {
  return /./g.dotAll;
}

export function RegExp_prototype_dotAll_this_val_regexp_5() {
  return /./m.dotAll;
}

export function RegExp_prototype_dotAll_this_val_regexp_6() {
  return /./s.dotAll;
}

export function RegExp_prototype_dotAll_this_val_regexp_7() {
  return /./is.dotAll;
}

export function RegExp_prototype_dotAll_this_val_regexp_8() {
  return /./sg.dotAll;
}

export function RegExp_prototype_dotAll_this_val_regexp_10() {
  return /./ms.dotAll;
}

export function RegExp_prototype_exec_failure_lastindex_access_3() {
  let gets = 0;
  return gets;
}

export function RegExp_prototype_exec_u_captured_value_1() {
  const match = /./u.exec('𝌆');
  return match !== null;
}

export function RegExp_prototype_flags_get_order_1() {
  let calls = '';
  return calls;
}

export function RegExp_prototype_flags_this_val_regexp_1() {
  return /./.flags;
}

export function RegExp_prototype_flags_this_val_regexp_3() {
  return /./g.flags;
}

export function RegExp_prototype_flags_this_val_regexp_4() {
  return /./i.flags;
}

export function RegExp_prototype_flags_this_val_regexp_5() {
  return /./m.flags;
}

export function RegExp_prototype_flags_this_val_regexp_6() {
  return /./s.flags;
}

export function RegExp_prototype_flags_this_val_regexp_7() {
  return /./u.flags;
}

export function RegExp_prototype_test_S15_10_6_3_A1_T1(): string {
  const out: string[] = [];
  const own_string = "123";
  const own_re = /1|12/;
  out.push(`${own_re.test(own_string)}`);
  return out.join("\n");
}

export function RegExp_prototype_unicode_this_val_regexp(): string {
  const out: string[] = [];
  out.push(`${/./.unicode}`);
  out.push(`${/./i.unicode}`);
  out.push(`${/./g.unicode}`);
  out.push(`${/./gi.unicode}`);
  out.push(`${/./u.unicode}`);
  out.push(`${/./iu.unicode}`);
  out.push(`${/./ug.unicode}`);
  out.push(`${/./iug.unicode}`);
  return out.join("\n");
}

export function RegExp_regexp_class_chars(): string {
  const out: string[] = [];
  out.push(`${/[/]/.test("/")}`);
  out.push(`${/[/]/.test("x")}`);
  out.push(`${/[//]/.test("/")}`);
  out.push(`${/[//]/.test("x")}`);
  return out.join("\n");
}

export function RegExp_u180e(): string {
  const out: string[] = [];
  out.push(`${"\u180E".replace(/\s+/g, "42")}`);
  out.push(`${"\u180E".replace(/\S+/g, "42")}`);
  return out.join("\n");
}

export function RegExp_unicode_character_class_backspace_escape(): string {
  const out: string[] = [];
  out.push(`${/[\b]/u.test('\u0008')}`);
  out.push(`${/[\b-A]/u.test('A')}`);
  return out.join("\n");
}

export function RegExp_unicode_full_case_folding(): string {
  const out: string[] = [];
  out.push(`${/[\u0390]/ui.test("\u1fd3")}`);
  out.push(`${/[\u1fd3]/ui.test("\u0390")}`);
  out.push(`${/[\u03b0]/ui.test("\u1fe3")}`);
  out.push(`${/[\u1fe3]/ui.test("\u03b0")}`);
  out.push(`${/[\ufb05]/ui.test("\ufb06")}`);
  out.push(`${/[\ufb06]/ui.test("\ufb05")}`);
  return out.join("\n");
}

export function RegExp_unicode_identity_escape(): string {
  const out: string[] = [];
  out.push(`${/\^/u.test("^")}`);
  out.push(`${/\$/u.test("$")}`);
  out.push(`${/\\/u.test("\\")}`);
  out.push(`${/\./u.test(".")}`);
  out.push(`${/\*/u.test("*")}`);
  out.push(`${/\+/u.test("+")}`);
  out.push(`${/\?/u.test("?")}`);
  out.push(`${/\(/u.test("(")}`);
  out.push(`${/\)/u.test(")")}`);
  out.push(`${/\[/u.test("[")}`);
  out.push(`${/\]/u.test("]")}`);
  out.push(`${/\{/u.test("{")}`);
  out.push(`${/\}/u.test("}")}`);
  out.push(`${/\|/u.test("|")}`);
  out.push(`${/\//u.test("/")}`);
  out.push(`${/[\^]/u.test("^")}`);
  out.push(`${/[\$]/u.test("$")}`);
  out.push(`${/[\\]/u.test("\\")}`);
  out.push(`${/[\.]/u.test(".")}`);
  out.push(`${/[\*]/u.test("*")}`);
  out.push(`${/[\+]/u.test("+")}`);
  out.push(`${/[\?]/u.test("?")}`);
  out.push(`${/[\(]/u.test("(")}`);
  out.push(`${/[\)]/u.test(")")}`);
  out.push(`${/[\[]/u.test("[")}`);
  out.push(`${/[\]]/u.test("]")}`);
  out.push(`${/[\{]/u.test("{")}`);
  out.push(`${/[\}]/u.test("}")}`);
  out.push(`${/[\|]/u.test("|")}`);
  out.push(`${/[\/]/u.test("/")}`);
  return out.join("\n");
}

export function staging_RegExp_character_class_escape_s(): string {
  const out: string[] = [];
  const onlySpace = String.fromCodePoint(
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
  out.push(`${/^\s+$/.exec(onlySpace) !== null}`);
  out.push(`${/^[\s]+$/.exec(onlySpace) !== null}`);
  out.push(`${/^[^\s]+$/.exec(onlySpace) === null}`);
  out.push(`${/^\S+$/.exec(onlySpace) === null}`);
  out.push(`${/^[\S]+$/.exec(onlySpace) === null}`);
  out.push(`${/^[^\S]+$/.exec(onlySpace) !== null}`);
  out.push(`${/^\s+$/u.exec(onlySpace) !== null}`);
  out.push(`${/^[\s]+$/u.exec(onlySpace) !== null}`);
  out.push(`${/^[^\s]+$/u.exec(onlySpace) === null}`);
  out.push(`${/^\S+$/u.exec(onlySpace) === null}`);
  out.push(`${/^[\S]+$/u.exec(onlySpace) === null}`);
  out.push(`${/^[^\S]+$/u.exec(onlySpace) !== null}`);
  return out.join("\n");
}

export function staging_RegExp_constructor_ordering_2_2() {
  let didLookup = false;
  return didLookup;
}

export function staging_RegExp_ignoreCase_non_latin1_to_latin1(): string {
  const out: string[] = [];
  const BUGNUMBER = 1338779;
  const summary = "Non-Latin1 to Latin1 mapping in ignoreCase.";
  out.push(`${/(\u039C)/.test("\xB5")}`);
  out.push(`${/(\u039C)+/.test("\xB5")}`);
  out.push(`${/(\u039C)/i.test("\xB5")}`);
  out.push(`${/(\u039C)+/i.test("\xB5")}`);
  out.push(`${/(\u039C)/u.test("\xB5")}`);
  out.push(`${/(\u039C)+/u.test("\xB5")}`);
  out.push(`${/(\u039C)/ui.test("\xB5")}`);
  out.push(`${/(\u039C)+/ui.test("\xB5")}`);
  out.push(`${/(\xB5)/.test("\u039C")}`);
  out.push(`${/(\xB5)+/.test("\u039C")}`);
  out.push(`${/(\xB5)/i.test("\u039C")}`);
  out.push(`${/(\xB5)+/i.test("\u039C")}`);
  out.push(`${/(\xB5)/u.test("\u039C")}`);
  out.push(`${/(\xB5)+/u.test("\u039C")}`);
  out.push(`${/(\xB5)/ui.test("\u039C")}`);
  out.push(`${/(\xB5)+/ui.test("\u039C")}`);
  out.push(`${/(\u0178)/.test("\xFF")}`);
  out.push(`${/(\u0178)+/.test("\xFF")}`);
  out.push(`${/(\u0178)/i.test("\xFF")}`);
  out.push(`${/(\u0178)+/i.test("\xFF")}`);
  out.push(`${/(\u0178)/u.test("\xFF")}`);
  out.push(`${/(\u0178)+/u.test("\xFF")}`);
  out.push(`${/(\u0178)/ui.test("\xFF")}`);
  out.push(`${/(\u0178)+/ui.test("\xFF")}`);
  out.push(`${/(\xFF)/.test("\u0178")}`);
  out.push(`${/(\xFF)+/.test("\u0178")}`);
  out.push(`${/(\xFF)/i.test("\u0178")}`);
  out.push(`${/(\xFF)+/i.test("\u0178")}`);
  out.push(`${/(\xFF)/u.test("\u0178")}`);
  out.push(`${/(\xFF)+/u.test("\u0178")}`);
  out.push(`${/(\xFF)/ui.test("\u0178")}`);
  out.push(`${/(\xFF)+/ui.test("\u0178")}`);
  out.push(`${/(\u017F)/.test("\x73")}`);
  out.push(`${/(\u017F)+/.test("\x73")}`);
  out.push(`${/(\u017F)/i.test("\x73")}`);
  out.push(`${/(\u017F)+/i.test("\x73")}`);
  out.push(`${/(\u017F)/u.test("\x73")}`);
  out.push(`${/(\u017F)+/u.test("\x73")}`);
  out.push(`${/(\u017F)/iu.test("\x73")}`);
  out.push(`${/(\u017F)+/iu.test("\x73")}`);
  out.push(`${/(\x73)/.test("\u017F")}`);
  out.push(`${/(\x73)+/.test("\u017F")}`);
  out.push(`${/(\x73)/i.test("\u017F")}`);
  out.push(`${/(\x73)+/i.test("\u017F")}`);
  out.push(`${/(\x73)/u.test("\u017F")}`);
  out.push(`${/(\x73)+/u.test("\u017F")}`);
  out.push(`${/(\x73)/iu.test("\u017F")}`);
  out.push(`${/(\x73)+/iu.test("\u017F")}`);
  out.push(`${/(\u1E9E)/.test("\xDF")}`);
  out.push(`${/(\u1E9E)+/.test("\xDF")}`);
  out.push(`${/(\u1E9E)/i.test("\xDF")}`);
  out.push(`${/(\u1E9E)+/i.test("\xDF")}`);
  out.push(`${/(\u1E9E)/u.test("\xDF")}`);
  out.push(`${/(\u1E9E)+/u.test("\xDF")}`);
  out.push(`${/(\u1E9E)/iu.test("\xDF")}`);
  out.push(`${/(\u1E9E)+/iu.test("\xDF")}`);
  out.push(`${/(\xDF)/.test("\u1E9E")}`);
  out.push(`${/(\xDF)+/.test("\u1E9E")}`);
  out.push(`${/(\xDF)/i.test("\u1E9E")}`);
  out.push(`${/(\xDF)+/i.test("\u1E9E")}`);
  out.push(`${/(\xDF)/u.test("\u1E9E")}`);
  out.push(`${/(\xDF)+/u.test("\u1E9E")}`);
  out.push(`${/(\xDF)/iu.test("\u1E9E")}`);
  out.push(`${/(\xDF)+/iu.test("\u1E9E")}`);
  out.push(`${/(\u212A)/.test("\x6B")}`);
  out.push(`${/(\u212A)+/.test("\x6B")}`);
  out.push(`${/(\u212A)/i.test("\x6B")}`);
  out.push(`${/(\u212A)+/i.test("\x6B")}`);
  out.push(`${/(\u212A)/u.test("\x6B")}`);
  out.push(`${/(\u212A)+/u.test("\x6B")}`);
  out.push(`${/(\u212A)/iu.test("\x6B")}`);
  out.push(`${/(\u212A)+/iu.test("\x6B")}`);
  out.push(`${/(\x6B)/.test("\u212A")}`);
  out.push(`${/(\x6B)+/.test("\u212A")}`);
  out.push(`${/(\x6B)/i.test("\u212A")}`);
  out.push(`${/(\x6B)+/i.test("\u212A")}`);
  out.push(`${/(\x6B)/u.test("\u212A")}`);
  out.push(`${/(\x6B)+/u.test("\u212A")}`);
  out.push(`${/(\x6B)/iu.test("\u212A")}`);
  out.push(`${/(\x6B)+/iu.test("\u212A")}`);
  out.push(`${/(\u212B)/.test("\xE5")}`);
  out.push(`${/(\u212B)+/.test("\xE5")}`);
  out.push(`${/(\u212B)/i.test("\xE5")}`);
  out.push(`${/(\u212B)+/i.test("\xE5")}`);
  out.push(`${/(\u212B)/u.test("\xE5")}`);
  out.push(`${/(\u212B)+/u.test("\xE5")}`);
  out.push(`${/(\u212B)/iu.test("\xE5")}`);
  out.push(`${/(\u212B)+/iu.test("\xE5")}`);
  out.push(`${/(\xE5)/.test("\u212B")}`);
  out.push(`${/(\xE5)+/.test("\u212B")}`);
  out.push(`${/(\xE5)/i.test("\u212B")}`);
  out.push(`${/(\xE5)+/i.test("\u212B")}`);
  out.push(`${/(\xE5)/u.test("\u212B")}`);
  out.push(`${/(\xE5)+/u.test("\u212B")}`);
  out.push(`${/(\xE5)/iu.test("\u212B")}`);
  out.push(`${/(\xE5)+/iu.test("\u212B")}`);
  return out.join("\n");
}

export function staging_RegExp_replace_trace_1() {
  let arraySetterObserved = false;
  return arraySetterObserved;
}

export function staging_RegExp_source_2() {
  return /foo/.source;
}

export function staging_RegExp_source_4() {
  return /\//.source;
}

export function staging_RegExp_source_5() {
  return /\n\r/.source;
}

export function staging_RegExp_source_6() {
  return /\u2028\u2029/.source;
}

export function staging_RegExp_split_deleted_flags_1(): void {
  const got = "aaaaa".split(/a/);
}

export function staging_RegExp_toString_2() {
  return /foo/.toString();
}

export function staging_RegExp_toString_3() {
  return /foo/i.toString();
}

export function staging_RegExp_toString_6() {
  return /\n\r/.toString();
}

export function staging_RegExp_toString_7() {
  return /\u2028\u2029/.toString();
}

export function staging_RegExp_toString_8() {
  return /\//.toString();
}

export function staging_RegExp_unicode_ignoreCase_word_boundary(): string {
  const out: string[] = [];
  const BUGNUMBER = 1338373;
  const summary = "Word boundary should match U+017F and U+212A in unicode+ignoreCase.";
  out.push(`${/\b/iu.test('\u017F')}`);
  out.push(`${/\b/i.test('\u017F')}`);
  out.push(`${/\b/u.test('\u017F')}`);
  out.push(`${/\b/.test('\u017F')}`);
  out.push(`${/\b/iu.test('\u212A')}`);
  out.push(`${/\b/i.test('\u212A')}`);
  out.push(`${/\b/u.test('\u212A')}`);
  out.push(`${/\b/.test('\u212A')}`);
  out.push(`${/\B/iu.test('\u017F')}`);
  out.push(`${/\B/i.test('\u017F')}`);
  out.push(`${/\B/u.test('\u017F')}`);
  out.push(`${/\B/.test('\u017F')}`);
  out.push(`${/\B/iu.test('\u212A')}`);
  out.push(`${/\B/i.test('\u212A')}`);
  out.push(`${/\B/u.test('\u212A')}`);
  out.push(`${/\B/.test('\u212A')}`);
  out.push(`${/(i\B\u017F)/ui.test("is")}`);
  out.push(`${/(i\B\u017F)/ui.test("it")}`);
  out.push(`${/(i\B\u017F)+/ui.test("is")}`);
  out.push(`${/(i\B\u017F)+/ui.test("it")}`);
  out.push(`${/(\u017F\Bi)/ui.test("si")}`);
  out.push(`${/(\u017F\Bi)/ui.test("ti")}`);
  out.push(`${/(\u017F\Bi)+/ui.test("si")}`);
  out.push(`${/(\u017F\Bi)+/ui.test("ti")}`);
  out.push(`${/(i\B\u212A)/ui.test("ik")}`);
  out.push(`${/(i\B\u212A)/ui.test("it")}`);
  out.push(`${/(i\B\u212A)+/ui.test("ik")}`);
  out.push(`${/(i\B\u212A)+/ui.test("it")}`);
  out.push(`${/(\u212A\Bi)/ui.test("ki")}`);
  out.push(`${/(\u212A\Bi)/ui.test("ti")}`);
  out.push(`${/(\u212A\Bi)+/ui.test("ki")}`);
  out.push(`${/(\u212A\Bi)+/ui.test("ti")}`);
  return out.join("\n");
}
