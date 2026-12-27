const HEAD: &str = "type Row = { a: i64 };
type Shape = { kind: \"dot\"; x: i64 } | { kind: \"line\"; to: i64 };
const words: readonly string[] = [\"s\"];
function isRow(r: Row | null): r is Row { return r !== null; }
";

fn told(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{HEAD}{src}\nexport function run(): void {{}}")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}: {}", e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn refused(cases: &[(&str, &str, &str)]) {
    for (src, rule, has) in cases {
        let all = told(src);
        let [one] = &all[..] else {
            panic!("{src}: {all:?}");
        };
        assert!(one.starts_with(&format!("{rule}: ")), "{src}: {one}");
        assert!(one.contains(has), "{src}: {one}");
    }
}

#[test]
fn what_a_guard_may_say() {
    refused(&[
        (
            "function f(x: string | null): asserts x is string {}",
            "type-guards",
            "`asserts` is not part of the language",
        ),
        (
            "function f(x: string | null): asserts x {}",
            "type-guards",
            "`asserts` is not part of the language",
        ),
        (
            "class A { x: i64 = 1; f(): this is A { return true; } }",
            "type-guards",
            "take the object as a parameter",
        ),
        (
            "function f(x: string | null): y is string { return x !== null; }",
            "type-guards",
            "`y` is no parameter of this function",
        ),
        (
            "function f(x: i64): x is string { return x > 1; }",
            "type-guards",
            "`x` is i64, and no test of it alone tells that it is string",
        ),
        (
            "function f(x: string | null): x is string { if (x === null) x = \"a\"; return true; }",
            "type-guards",
            "`x` changes in this function",
        ),
        (
            "function f(x: string | null): x is string { return x === null; }",
            "type-guards",
            "`x` is null when this is true, never string",
        ),
        (
            "function f(x: string | null): x is string { return x?.length ?? 0; }",
            "type-mismatch",
            "expected boolean",
        ),
        (
            "type F = (x: string | null) => x is string;",
            "known-type-form",
            "a function type says `boolean`",
        ),
        (
            "interface I { f(x: string | null): x is string; }",
            "known-type-form",
            "a function type says `boolean`",
        ),
    ]);
}

#[test]
fn a_guard_tells_its_caller_both_ways() {
    for src in [
        "function f(r: Row | null): i64 { return isRow(r) ? r.a : 0; }",
        "function f(r: Row | null): i64 { if (!isRow(r)) return 0; return r.a; }",
        "function isDot(s: Shape): s is Extract<Shape, { kind: \"dot\" }> { return s.kind === \"dot\"; }\nfunction f(s: Shape): i64 { return isDot(s) ? s.x : s.to; }",
    ] {
        assert_eq!(told(src), [""; 0], "{src}");
    }
    refused(&[(
        "function f(r: Row | null): i64 { return isRow(r) ? 0 : r.a; }",
        "known-field",
        "null has no field `a`",
    )]);
}

#[test]
fn filter_gives_what_its_test_leaves() {
    for body in [
        "const a: Row[] = rows.filter(isRow);",
        "const a: Row[] = rows.filter((r) => isRow(r));",
        "const a: Row[] = rows.filter((r) => r !== null);",
        "const a: Row[] = rows.filter((r): r is Row => r !== null && r.a > 1);",
        "const a: Row[] = rows.filter(Boolean);",
        "const a: Row | null = rows.find(isRow);",
        "const a: string[] = words.filter(Boolean);",
    ] {
        let src = format!("function f(rows: (Row | null)[]): void {{ {body} }}");
        assert_eq!(told(&src), [""; 0], "{body}");
    }
    for (body, rule, has) in [
        (
            "const a: Row[] = rows.filter((r) => r !== null && r.a > 1);",
            "type-mismatch",
            "(Row | null)[]",
        ),
        (
            "const xs: (i64 | null)[] = [0]; const a = xs.filter(Boolean);",
            "zero-is-not-missing",
            "`(x) => x !== null`",
        ),
        (
            "const xs: Row[] = []; const a = xs.filter(Boolean);",
            "never-null",
            "never null",
        ),
        (
            "const a = words.reduce((n, w) => n.length + w.length);",
            "reduce-start",
            "write a start value after the function",
        ),
    ] {
        let src = format!("function f(rows: (Row | null)[]): void {{ {body} }}");
        refused(&[(&src, rule, has)]);
    }
}

#[test]
fn a_number_goes_only_where_a_place_or_a_count_does() {
    for body in [
        "const a = words[x];",
        "const a = \"text\".slice(x, x + 2);",
        "const a = \"-\".repeat(x);",
        "const a = words.slice(x);",
        "const a = Array.from({ length: x }, (_, i) => i);",
        "const a = new Array(x).fill(0);",
    ] {
        let src = format!("function f(x: number): void {{ {body} }}");
        assert_eq!(told(&src), [""; 0], "{body}");
    }
    for body in ["const a: i64 = x;", "const a: i64[] = [x];"] {
        let src = format!("function f(x: number): void {{ {body} }}");
        let all = told(&src);
        assert!(
            all.len() == 1 && all[0].contains("toI64"),
            "{body}: {all:?}"
        );
    }
}
