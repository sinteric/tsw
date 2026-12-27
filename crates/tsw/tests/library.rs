use tsw::{CompileError, compile};

const LISTS: &str = include_str!("../lib/array.ts");
const NUMBERS: &str = include_str!("../lib/number.ts");
const TEXTS: &str = include_str!("../lib/string.ts");
const TYPES: &str = include_str!("../lib/tsw.d.ts");

fn first(src: &str) -> CompileError {
    match compile(src) {
        Err(e) => e,
        Ok(_) => panic!("compiled: {src}"),
    }
}

fn refused(rule: &str, src: &str, says: &str) -> CompileError {
    let e = first(src);
    assert_eq!(e.rule, Some(rule), "{}: {src}", e.msg);
    assert!(e.msg.contains(says), "{}: {src}", e.msg);
    e
}

fn on(ty: &str, code: &str) -> String {
    format!("export function f(xs: {ty}, n: i64): i64 {{ {code} }}")
}

fn size(code: &str) -> usize {
    let out = compile(&on("i64[]", code)).unwrap_or_else(|e| panic!("{e}: {code}"));
    tsw::strip_sites(&out.wasm).len()
}

#[test]
fn the_library_cannot_end_what_a_program_left_open() {
    for part in [LISTS, NUMBERS, TEXTS] {
        assert!(!part.contains('`') && !part.contains("*/"));
    }
    for (src, line, col) in [
        (
            "export function f(xs: i64[]): i64 {\n  return xs.at(0",
            2,
            17,
        ),
        (
            "export function f(xs: i64[]): string {\n  return `${xs.pop()}",
            2,
            21,
        ),
        (
            "export function f(xs: i64[]): i64 {\n  return xs.push(1, 2);\n}\n/* xs.at",
            4,
            1,
        ),
    ] {
        let e = first(src);
        assert_eq!((e.line, e.col), (line, col), "{}: {src}", e.msg);
        assert!(!e.msg.contains("library"), "{}", e.msg);
    }
}

#[test]
fn every_method_is_in_the_types() {
    let named = [LISTS, NUMBERS, TEXTS]
        .into_iter()
        .flat_map(str::lines)
        .filter_map(|l| {
            let own = l.strip_prefix("function tsw$")?;
            let (kind, name) = own.split_once('$')?;
            Some((kind, name.split_once(['<', '(', '$'])?.0))
        });
    for (kind, name) in named {
        let of = |head: &str| {
            let from = TYPES.find(head)?;
            TYPES[from..].split_once("\n}").map(|(body, _)| body)
        };
        let heads = [
            format!("interface {kind} "),
            format!("interface {kind}<"),
            format!("interface {kind}Constructor "),
            format!("interface Readonly{kind}<"),
        ];
        let held = heads.iter().filter_map(|h| of(h)).any(|body| {
            [format!(" {name}("), format!(" {name}<")]
                .iter()
                .any(|w| body.contains(w))
        });
        assert!(held, "{kind}.{name} is not in tsw.d.ts");
    }
}

#[test]
fn a_module_holds_only_the_parts_it_uses() {
    let none = size("return xs.length;");
    let at = size("return xs.at(n) ?? 0;");
    let splice = size("return xs.splice(n, 1, 5).length;");
    assert!(none < at && at < splice, "{none} {at} {splice}");
    let named = "type R = { at: i64; splice: i64 }; export function f(n: i64): i64 { const r: R = { at: n, splice: 2 }; return r.at + r.splice; }";
    let other = named.replace("splice", "splicx").replace("at", "ax");
    let len = |src: &str| {
        let wasm = compile(src).expect("compiles").wasm;
        tsw::strip_sites(&wasm).len()
    };
    assert_eq!(len(named), len(&other));
}

#[test]
fn what_the_library_gives_and_takes_is_checked() {
    refused(
        "index-is-nullable",
        &on("i64[]", "return xs.pop();"),
        "i64 | null",
    );
    refused(
        "index-is-nullable",
        "export function f(xs: i64[], n?: i64): i64[] { return xs.splice(0, n); }",
        "got i64 | undefined",
    );
    refused(
        "readonly-no-change",
        &on("readonly i64[]", "return xs.pop() ?? 0;"),
        "so it does not change",
    );
    refused(
        "type-mismatch",
        &on("i64[]", "return xs.concat(n).length;"),
        "expected readonly i64[], got i64",
    );
    refused(
        "known-method",
        &on("i64[]", "return xs.flat().length;"),
        "has no method `flat`",
    );
    refused(
        "search-compares-values",
        &on("{ a: i64 }[]", "return xs.lastIndexOf({ a: n });"),
        "`xs.findLastIndex(x => ...)`",
    );
    refused(
        "async-matches-type",
        "declare function g(n: i64): Promise<i64>; export function f(xs: i64[]): i64 { return xs.findLast(async (x) => { const y = await g(x); return y > 0; }) ?? 0; }",
        "async",
    );
    refused(
        "join-strings",
        &on("{ a: i64 }[]", "return xs.join().length;"),
        "say with `map`",
    );
}

#[test]
fn a_new_list_has_a_value_in_every_place() {
    let made = |code: &str| format!("export function f(n: i64): i64[][] {{ return {code}; }}");
    let fixed = |src: &str, rule: &str, says: &str| {
        let fix = refused(rule, src, says).fix.expect("has a fix");
        fix.apply(src).expect("the fix is in the text")
    };
    let each = made("Array.from<i64[]>({ length: n }, () => [])");
    compile(&each).expect("the fix compiles");
    assert_eq!(
        fixed(
            &made("new Array<i64[]>(n).fill([])"),
            "fill-shares-nothing",
            "a change to one would show in all"
        ),
        each
    );
    assert_eq!(
        fixed(&made("new Array()"), "new-array", "is `[]`"),
        made("[]")
    );
    refused("new-array", &made("new Array(n)"), "`new Array(n).fill(0)`");
    refused("new-array", &made("Array.from({ length: n })"), "(_, i)");
    refused(
        "new-array",
        "export function f(n: i64): string[] { return Array.from({ length: n }, (v, i) => `${v}`); }",
        "a new place holds nothing",
    );
    refused(
        "fill-shares-nothing",
        "type P = { a: i64 }; export function f(xs: P[]): void { xs.fill({ a: 1 }); }",
        "the same P in every place",
    );
    refused("known-name", &made("Array.of([n])"), "it has `Array.from`");
}

#[test]
fn a_name_of_the_librarys_own_is_refused() {
    refused(
        "library-names",
        "export function tsw$at(n: i64): i64 { return n; }",
        "`tsw$`",
    );
    refused(
        "library-names",
        &on("i64[]", "tsw$resize(xs, 9); return n;"),
        "`tsw$`",
    );
}

#[test]
fn new_text_goes_in_as_it_is_written() {
    let program = |to: &str| {
        format!(
            "const DEAR = \"$$\"; export function f(s: string): string {{ return s.replace(\"a\", {to}); }}"
        )
    };
    for to in ["\"$&\"", "`$'${s}`", "\"a$`\"", "DEAR"] {
        refused("replacement-as-written", &program(to), "as it is written");
    }
    let e = refused("replacement-as-written", &program("\"$$5\""), "`$$`");
    let fix = e.fix.expect("one `$` is left");
    assert_eq!(fix.text, "\"$5\"");
    for to in ["\"$1\"", "\"$\"", "() => \"$&\"", "s"] {
        assert!(compile(&program(to)).is_ok(), "{to}");
    }
}

#[test]
fn a_part_of_a_string_is_taken_with_slice() {
    for (own, fixed) in [
        ("s.substring(1, n)", "s.slice(1, n)"),
        ("s.substring(n)", "s.slice(n)"),
        ("s.substr(n)", "s.slice(n)"),
        ("s.substr(0, n)", "s.slice(0, n)"),
        ("s.substr(n, 2)", "s.slice(n, n + 2)"),
    ] {
        let program =
            |x: &str| format!("export function f(s: string, n: i64): string {{ return {x}; }}");
        let src = program(own);
        let e = refused("slice-takes-parts", &src, "`slice(start, end)`");
        let fix = e.fix.expect("`slice` takes the same part");
        assert_eq!(fix.apply(&src).as_deref(), Some(&*program(fixed)));
        assert!(compile(&program(fixed)).is_ok(), "{fixed}");
    }
}

#[test]
fn numbers_are_tested_by_their_own_names() {
    let program = |x: &str| {
        format!("export function f(x: number, xs: i64[], s: string): boolean {{ return {x}; }}")
    };
    for (own, fixed) in [
        ("isNaN(x)", "Number.isNaN(x)"),
        ("isFinite(x)", "Number.isFinite(x)"),
        ("x === NaN", "Number.isNaN(x)"),
        ("Number.NaN !== x", "!Number.isNaN(x)"),
    ] {
        let src = program(own);
        let fix = first(&src).fix.expect("`Number` tests it");
        assert_eq!(fix.apply(&src).as_deref(), Some(&*program(fixed)));
        assert!(compile(&program(fixed)).is_ok(), "{fixed}");
    }
    for (rule, x, says) in [
        (
            "known-name",
            "Math.cosine(x) > 1",
            "`Math` has no `cosine` here",
        ),
        ("known-name", "Number.PI > x", "`Number` has no `PI` here"),
        ("known-name", "String.raw(s) === s", "fromCodePoint"),
        (
            "no-detached-method",
            "xs.some(Number.isInteger)",
            "`(x) => Number.isInteger(x)`",
        ),
        ("type-mismatch", "Math.max(...s) > 1", "not string"),
        ("argument-count", "Math.max() > 1", "at least 1"),
        ("argument-count", "Number.isNaN(x, x)", "takes 1 argument"),
    ] {
        refused(rule, &program(x), says);
    }
}

#[test]
fn a_program_may_use_the_names_itself() {
    for src in [
        "const Infinity = 3; export function f(): i64 { return Infinity; }",
        "const Math = { PI: 3 }; export function f(): i64 { return Math.PI; }",
        "class Number { x: i64 = 1; } export function f(): i64 { return new Number().x; }",
        "export function f(NaN: i64): boolean { return NaN > 2; }",
    ] {
        compile(src).unwrap_or_else(|e| panic!("{e}: {src}"));
    }
}

#[test]
fn a_constant_holds_the_characters_of_a_literal() {
    let held = |init: &str| {
        format!(
            "const A = \"x\"; const L = {init}; export function f(): i64 {{ return L.length; }}"
        )
    };
    assert!(compile(&held("[...\"a나😀\"]")).is_ok());
    assert!(compile(&held("[Infinity, -Math.PI, Number.MAX_SAFE_INTEGER]")).is_ok());
    refused("constants-from-literals", &held("[...`${A}b`]"), "literals");
}

#[test]
fn a_spread_takes_a_list() {
    for (text, want) in [
        ("Math.min(...n, 2)", "object-spread"),
        ("Math.max(0, ...{ a: 1 })", "object-spread"),
        ("[1].concat([...n]).length", "object-spread"),
        ("Math.max(0, ...xs)", "index-is-nullable"),
        ("((a: i64[]) => a.push(...n))([1])", "object-spread"),
    ] {
        let src =
            format!("export function run(n: i64, xs: i64[] | null): i64 {{ return {text}; }}");
        let e = tsw::compile(&src).err().expect("refused");
        assert_eq!(e.rule, Some(want), "{text}: {}", e.msg);
    }
    let src = "export function run(n: i64): i64 {
  const xs = [1];
  xs.push(...n);
  return xs.length;
}
";
    let e = tsw::compile(src).err().expect("refused");
    assert_eq!((e.line, e.col, e.rule), (3, 14, Some("object-spread")));
}

#[test]
fn powers_and_the_functions_of_math_say_what_they_take() {
    let number =
        |code: &str| format!("export function run(x: number, n: i64): number {{ {code} }}");
    for (code, rule, says) in [
        ("return Math.sin();", "argument-count", "Math.sin takes 1"),
        ("return Math.pow(x);", "argument-count", "Math.pow takes 2"),
        ("return Math.log(`${x}`);", "type-mismatch", "takes numbers"),
        ("return Math.random();", "known-name", "ask a host function"),
        ("return Math.fround(x);", "known-name", "toF32(x)"),
        ("return Math.sine(x);", "known-name", "sinh"),
        (
            "const f = Math.sin; return f(x);",
            "no-detached-method",
            "(x) => Math.sin(x)",
        ),
        (
            "let m: i64 = n; m **= 2; return m;",
            "no-mixed-numbers",
            "toI64(x ** y)",
        ),
        (
            "const ys: i64[] = [n]; ys[0] **= 2; return x;",
            "no-mixed-numbers",
            "`**` gives a number",
        ),
        ("return n >>> 1;", "known-operator", "`>>` on a `u32`"),
    ] {
        refused(rule, &number(code), says);
    }
    refused(
        "constants-from-literals",
        "const ROOT = 2 ** 0.5;\nexport function run(): number { return ROOT; }",
        "built from literals",
    );
    let held = "const KIB = 2 ** 10;\nexport function run(): number { return KIB; }";
    assert!(compile(held).is_ok());
}

#[test]
fn a_number_as_text_says_what_it_takes() {
    let text = |code: &str| format!("export function run(x: number): string {{ return {code}; }}");
    for (code, rule, says) in [
        ("x.toString(1)", "number-text-count", "a base from 2 to 36"),
        (
            "x.toString(2.5)",
            "number-text-count",
            "a base from 2 to 36",
        ),
        ("x.toPrecision(101)", "number-text-count", "from 1 to 100"),
        ("x.toExponential(-1)", "number-text-count", "from 0 to 100"),
        ("x.toPrecision()", "argument-count", "takes 1"),
        (
            "x.toLocaleString()",
            "number-text-without-locale",
            "toFixed",
        ),
        (
            "x.toText()",
            "known-method",
            "toExponential, toFixed, toPrecision and toString",
        ),
        ("true.toString(2)", "argument-count", "takes 0"),
    ] {
        refused(rule, &text(code), says);
    }
}

#[test]
fn every_part_of_the_library_has_a_name_of_its_own() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/lib");
    let mut names = std::collections::HashSet::new();
    for file in std::fs::read_dir(dir).expect("the library has a folder") {
        let text = std::fs::read_to_string(file.expect("a file").path()).expect("reads");
        for line in text.lines() {
            let mut words = line.split(|c: char| !(c.is_alphanumeric() || "$_".contains(c)));
            let kind = words.next().unwrap_or_default();
            let name = words.next().unwrap_or_default();
            if ["function", "type", "const", "class"].contains(&kind) && name.starts_with("tsw$") {
                assert!(names.insert(name.to_owned()), "two parts are named {name}");
            }
        }
    }
    assert!(names.len() > 300);
}

#[test]
fn a_part_is_found_beside_dots_comments_and_every_blank() {
    let bytes = [
        "[...toUtf8(s)]",
        "[... /* a. */ toUtf8(s)]",
        "(\n    // Reads it.\n    toUtf8(s)\n  )",
        "( // it's `one.\n toUtf8(s))",
        "( // a.\r toUtf8(s))",
        "( // a.\u{2028} toUtf8(s))",
        "(\u{a0}toUtf8(s))",
        "(\u{feff}toUtf8(s\u{3000}))",
        "\"/*\" + s === `//` ? [] : toUtf8(\"http://a\" + s)",
        "/[/*]/.test(s) ? [] : toUtf8(s)",
        "s.split( /* by */ /a/).map(() => 0)",
        "s.split(\n    // (by a)\n    /a/).map(() => 0)",
        "s. /* cut */ trim() === \"\" ? [] : [1..toFixed(2).length].map((n) => toU8(n))",
        "s\n    // cut.\n    .trim() === \"\" ? [] : [1]",
    ];
    for code in bytes {
        let src = format!("export function f(s: string): u8[] {{\n  return {code};\n}}\n");
        tsw::compile(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
    }
    let src = "declare function a(): Promise<i64>;\nexport async function f(): Promise<i64> {\n  const [x] = await Promise /* both. */ // at once\n    .all([a()]);\n  return x;\n}\n";
    tsw::compile(src).unwrap_or_else(|e| panic!("{e}"));
}
