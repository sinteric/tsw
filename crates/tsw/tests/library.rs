use tsw::{CompileError, compile};

const LISTS: &str = include_str!("../lib/array.ts");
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
    assert!(!LISTS.contains('`') && !LISTS.contains("*/"));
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
fn every_list_method_is_in_the_types() {
    let named = LISTS
        .lines()
        .filter_map(|l| l.strip_prefix("function tsw$Array$"));
    for name in named {
        let end = name.find(['<', '(', '$']).expect("a name ends");
        let shown = format!("  {}", &name[..end]);
        assert!(
            TYPES.lines().any(|l| l.starts_with(&format!("{shown}("))
                || l.starts_with(&format!("{shown}<"))
                || l.contains(&format!("{{ {}", shown.trim()))),
            "{shown} is not in tsw.d.ts"
        );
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
