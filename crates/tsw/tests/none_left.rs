fn errors(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{} {}: {}", e.line, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn fixed(src: &str) -> String {
    let e = tsw::compile(src).err().expect("does not compile");
    let fix = e.fix.expect("has a fix");
    fix.apply(src).expect("the fix fits")
}

const PARTS: &str =
    "type Shape = { kind: \"circle\"; r: i64 } | { kind: \"square\"; w: i64 } | { kind: \"line\" };
type Got = { ok: true; value: i64 } | { ok: false; why: string };
type Size = \"s\" | \"m\" | \"l\";
";

fn within(body: &str) -> String {
    format!(
        "{PARTS}export function f(s: Shape, g: Got, z: Size, k: string | i64, n: Shape | null): i64 {{\n{body}\n}}"
    )
}

#[test]
fn never_takes_what_no_case_leaves() {
    for body in [
        "switch (s.kind) { case \"circle\": case \"square\": return 1; case \"line\": return 2; default: { const left: never = s; return left; } }",
        "switch (z) { case \"s\": return 1; case \"m\": case \"l\": return 2; default: return z satisfies never; }",
        "if (s.kind === \"circle\") return 1; if (s.kind === \"square\") return 2; if (s.kind === \"line\") return 3; const left: never = s; return left;",
        "if (g.ok) return 1; if (!g.ok) return 2; g satisfies never; return 3;",
        "if (z === \"s\") return 1; else if (z === \"m\") return 2; else if (z !== \"l\") { const left: never = z; return left; } return 3;",
        "if (typeof k === \"string\") return 1; if (typeof k === \"bigint\") return 2; return 3;",
        "if (n === null) return 0; if (n.kind !== \"line\") return 1; if (n.kind === \"line\") return 2; return n satisfies never;",
    ] {
        let found = errors(&within(body));
        let typeof_i64 = body.contains("bigint");
        assert_eq!(found.is_empty(), !typeof_i64, "{body}: {found:?}");
    }
}

#[test]
fn an_error_names_the_cases_that_are_left() {
    for (body, says) in [
        (
            "if (s.kind === \"circle\") return 1; const left: never = s; return left;",
            "expected never, got Shape (kind \"square\" or \"line\")",
        ),
        (
            "if (s.kind === \"circle\") return 1; if (s.kind === \"line\") return 1; return s satisfies never;",
            "never",
        ),
        (
            "if (z === \"s\") return 1; const left: never = z; return left;",
            "expected never, got \"m\" or \"l\"",
        ),
        ("g satisfies never; return 1;", "never"),
    ] {
        let found = errors(&within(body));
        let [one] = &found[..] else {
            panic!("{body}: {found:?}");
        };
        assert!(
            one.starts_with("5 type-mismatch: ") && one.contains(says),
            "{body}: {one}"
        );
    }
}

#[test]
fn a_function_of_a_number_goes_where_whole_numbers_are_given() {
    let parts = "const half = (x: number): number => x / 2;
function at(x: number, i: number): string { return `${x / 2 + i}`; }
function whole(x: i64): i64 { return x; }
type Of = (x: i64) => number;
";
    for line in [
        "xs.map(half)",
        "xs.map(at)",
        "xs.map((x: number, i: number) => x / 2 + i)",
        "xs.map((x, i: number) => x + i / 2)",
        "xs.toSorted((a: number, b: number) => a - b)",
        "xs.reduce((sum: number, x: number) => sum + x, 0)",
        "[half satisfies Of]",
        "[1.5].map(half)",
    ] {
        let src = format!("{parts}export function f(xs: i64[]): void {{ const all = {line}; }}");
        assert_eq!(errors(&src), Vec::<String>::new(), "{line}");
    }
    for line in [
        "ns.map(whole)",
        "ns.map((x: i64) => x)",
        "xs.map((x: i32) => x)",
    ] {
        let src = format!(
            "{parts}export function f(xs: i64[], ns: number[]): void {{ const all = {line}; }}"
        );
        assert_eq!(errors(&src).len(), 1, "{line}: {:?}", errors(&src));
    }
}

#[test]
fn a_mapped_type_whose_keys_are_alike_becomes_a_record() {
    let end = "\nexport function f(): void {}";
    for (from, to) in [
        ("{ [K in Plan]: number }", "Record<Plan, number>"),
        ("{ [K in Plan]?: number }", "Partial<Record<Plan, number>>"),
        (
            "{ readonly [K in Plan]: string[] }",
            "Readonly<Record<Plan, string[]>>",
        ),
        (
            "{ [K in \"a\" | \"b\"]: { n: i64 } }",
            "Record<\"a\" | \"b\", { n: i64 }>",
        ),
    ] {
        let src = |t: &str| format!("type Plan = \"free\" | \"pro\";\ntype Of = {t};{end}");
        assert_eq!(fixed(&src(from)), src(to), "{from}");
        assert_eq!(errors(&src(to)), Vec::<String>::new(), "{to}");
    }
    for other in [
        "{ [K in Plan]: { id: K } }",
        "{ [K in Plan]-?: number }",
        "{ [K in Plan as `x${K}`]: number }",
        "{ [K in Plan]: K extends \"free\" ? i64 : string }",
    ] {
        let src = format!("type Plan = \"free\" | \"pro\";\ntype Of = {other};{end}");
        let e = tsw::compile(&src).err().expect("is left out");
        assert_eq!(e.rule, Some("no-mapped-types"), "{other}: {}", e.msg);
        assert!(e.fix.is_none(), "{other}");
    }
}
