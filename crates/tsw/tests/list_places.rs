use tsw::{CompileError, compile};

fn refused(rule: &str, src: &str, says: &str) -> CompileError {
    let e = compile(src).err().expect(src);
    assert_eq!(e.rule, Some(rule), "{src}: {e}");
    assert!(e.msg.contains(says), "{src}: {e}");
    e
}

fn list(of: &str, made: &str) -> String {
    format!("export function f(n: i64): {of} {{ return {made}; }}")
}

fn ok(src: &str) -> tsw::Output {
    compile(src).unwrap_or_else(|e| panic!("{src}: {e:?}"))
}

#[test]
fn a_place_holds_nothing_until_it_is_set() {
    for (of, made) in [
        ("(i64 | null)[]", "new Array<i64>(n)"),
        ("(i64 | null)[]", "new Array<i64 | null>(n)"),
        ("Array<i64 | null>", "new Array(n)"),
        ("readonly (string | null)[]", "new Array(n)"),
        ("(string | null)[] | null", "new Array(n)"),
        ("Array<Array<i64 | null> | null>", "new Array(n)"),
        ("i64[]", "new Array(n).fill(0)"),
        ("i64[]", "new Array<i64>(n).filter((x) => x !== null)"),
        ("i64", "new Array<() => i64>(n).length"),
    ] {
        ok(&list(of, made));
    }
    let used = |code: &str| {
        format!("export function f(n: i64): i64 {{ const xs = new Array<i64>(n); {code} }}")
    };
    ok(&used("xs[0] = 4; return xs[0] + 1;"));
    ok(&used("return xs[0] ?? 0;"));
    refused(
        "index-is-nullable",
        &used("let sum = 0; for (const x of xs) sum += x; return sum;"),
        "check `!== null` first",
    );
    refused(
        "index-is-nullable",
        &used("return xs.reduce((sum, x) => sum + x, 0);"),
        "null",
    );
}

#[test]
fn a_list_that_always_holds_values_takes_no_empty_places() {
    for made in ["new Array(n)", "new Array<i64>(n)"] {
        let e = refused("new-array", &list("i64[]", made), "holds i64");
        for says in [
            format!("`{made}.fill(...)`"),
            "`Array.from({ length: n }, (_, i) => ...)`".to_owned(),
            "`(i64 | null)[]`".to_owned(),
        ] {
            assert!(e.msg.contains(&says), "{e}");
        }
        assert!(e.fix.is_none(), "{e}");
    }
    let later = "export function f(n: i64): i64[] { const xs = new Array<i64>(n); return xs; }";
    refused("type-mismatch", later, "`xs.filter((x) => x !== null)`");
    let taken = "function g(xs: i64[]): i64 { return xs.length; } export function f(n: i64): i64 { return g(new Array(n)); }";
    refused("new-array", taken, "each place of this list holds i64");
    let back = "export function f(xs: i64[]): (i64 | null)[] { return xs; }";
    refused("type-mismatch", back, "copy it, `[...xs]`");
    ok(&back.replace("return xs", "return [...xs]"));
}

#[test]
fn the_list_says_what_it_holds() {
    refused(
        "new-array",
        &list("i64", "new Array(n).length"),
        "`new Array<string>(n)`",
    );
    refused(
        "type-argument-count",
        &list("i64", "new Array<i64, i64>(n).length"),
        "one type",
    );
    for (made, fixed) in [
        ("new Array(1, 2, n)", "[1, 2, n]"),
        ("new Array()", "[]"),
        ("new Array<i64>()", "[]"),
    ] {
        let src = list("i64[]", made);
        let fix = refused("new-array", &src, fixed).fix.expect("a fix");
        let after = fix.apply(&src).expect("in the text");
        assert_eq!(after, list("i64[]", fixed));
    }
    let called = list("(i64 | null)[]", "Array(n)");
    let fix = refused("new-array", &called, "made with `new`").fix;
    let fixed = fix.expect("a fix").apply(&called).expect("in the text");
    assert_eq!(fixed, list("(i64 | null)[]", "new Array(n)"));
    ok(&fixed);
}

#[test]
fn array_of_is_the_type_of_a_list() {
    let wasm = |src: &str| ok(src).wasm;
    let short = "export function f(xs: string[][], g: (ys: (i64 | null)[]) => i64[]): string[] { return xs[0] ?? []; }";
    let long = "export function f(xs: Array<Array<string>>, g: (ys: Array<i64 | null>) => Array<i64>): Array<string> { return xs[0] ?? []; }";
    assert_eq!(
        tsw::strip_sites(&wasm(short)),
        tsw::strip_sites(&wasm(long))
    );
    let none = "export function f(xs: Array): i64 { return 0; }";
    refused("known-name", none, "`Array<string>`");
    let two = "export function f(xs: Array<i64, string>): i64 { return 0; }";
    refused("known-name", two, "`string[]`");
    let own = "type Array<T> = { x: T }; export function f(a: Array<i64>): i64 { return a.x; }";
    ok(own);
}
