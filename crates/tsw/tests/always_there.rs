use tsw::{CompileError, compile};

const HEAD: &str = "type P = { name: string; f: (n: i64) => i64; in: { a: i64 } };
function take(n: i64): i64 { return n; }
";

fn program(body: &str) -> String {
    let params = "xs: i64[], ps: P[], grid: i64[][], s: string, fs: ((n: i64) => i64)[], i: i64";
    format!("{HEAD}function run({params}): void {{\n{body}\n}}\n")
}

fn refused(src: &str) -> CompileError {
    match compile(src) {
        Err(e) => e,
        Ok(_) => panic!("compiled: {src}"),
    }
}

fn fixed(src: &str) -> String {
    let mut text = src.to_owned();
    for _ in 0..20 {
        let Err(e) = compile(&text) else {
            return text;
        };
        let fix = e.all().find_map(|e| e.fix.as_ref());
        let fix = fix.unwrap_or_else(|| panic!("{e}: {text}"));
        assert_eq!(fix.text, "!", "{text}");
        text = fix.apply(&text).expect("the fix fits");
    }
    panic!("more than twenty fixes: {src}");
}

#[test]
fn an_element_that_a_use_needs_gets_a_mark() {
    for (body, want) in [
        ("take(xs[i]);", "take(xs[i]!);"),
        ("take(1 + xs[i] * 2);", "take(1 + xs[i]! * 2);"),
        ("take(xs[i] - xs[i + 1]);", "take(xs[i]! - xs[i + 1]!);"),
        ("take(-xs[0]);", "take(-xs[0]!);"),
        ("take((xs[0]) + 1);", "take((xs[0])! + 1);"),
        ("if (xs[0] < 3) take(1);", "if (xs[0]! < 3) take(1);"),
        ("if (3 < xs[0]) take(1);", "if (3 < xs[0]!) take(1);"),
        ("take(i > 1 ? xs[0] : 2);", "take(i > 1 ? xs[0]! : 2);"),
        ("take(ps[0].in.a);", "take(ps[0]!.in.a);"),
        ("take(ps[0].f(1));", "take(ps[0]!.f(1));"),
        ("take(fs[0](1));", "take(fs[0]!(1));"),
        ("take(grid[0][1]);", "take(grid[0]![1]!);"),
        (
            "take(s.charCodeAt(i) - 48);",
            "take(s.charCodeAt(i)! - 48);",
        ),
        (
            "s = [2, 1].map((k) => ps[k].name).join();",
            "s = [2, 1].map((k) => ps[k]!.name).join();",
        ),
        (
            "s = [2, 1].map((k) => xs[k]).join();",
            "s = [2, 1].map((k) => xs[k]!).join();",
        ),
        ("grid[0][1] = 2;", "grid[0]![1] = 2;"),
        ("grid[0][1]++;", "grid[0]![1]++;"),
        ("grid[0].push(1);", "grid[0]!.push(1);"),
        (
            "for (const x of grid[0]) take(x);",
            "for (const x of grid[0]!) take(x);",
        ),
        (
            "const ys = [...grid[0], 1]; ys.push(2);",
            "const ys = [...grid[0]!, 1]; ys.push(2);",
        ),
        (
            "const p: P = { ...ps[0], name: s }; take(p.in.a);",
            "const p: P = { ...ps[0]!, name: s }; take(p.in.a);",
        ),
        (
            "const { name } = ps[0]; take(name.length);",
            "const { name } = ps[0]!; take(name.length);",
        ),
        (
            "const t = `${xs[0]}`; take(t.length);",
            "const t = `${xs[0]!}`; take(t.length);",
        ),
        (
            "const t = s[0] + \"a\"; take(t.length);",
            "const t = s[0]! + \"a\"; take(t.length);",
        ),
        ("take(Math.max(xs[0], 1));", "take(Math.max(xs[0]!, 1));"),
        ("take(xs[xs[0]] ?? 0);", "take(xs[xs[0]!] ?? 0);"),
        (
            "const m = /a(b)?/.exec(s); if (m !== null) take(m[1].length);",
            "const m = /a(b)?/.exec(s); if (m !== null) take(m[1]!.length);",
        ),
    ] {
        assert_eq!(fixed(&program(body)), program(want));
    }
}

#[test]
fn a_variable_that_starts_from_an_element_gets_the_mark_where_it_is_used() {
    for (body, want) in [
        (
            "const x = xs[i]; if (i < 3) take(x);",
            "const x = xs[i]; if (i < 3) take(x!);",
        ),
        (
            "const [a, b] = xs; take(a + b);",
            "const [a, b] = xs; take(a! + b!);",
        ),
        (
            "let x = xs[0]; x += 1; x++; take(x);",
            "let x = xs[0]; x! += 1; x!++; take(x!);",
        ),
        (
            "const x = xs[0]; const y = x; take(y);",
            "const x = xs[0]; const y = x; take(y!);",
        ),
        (
            "const p = ps[0]; take(p.in.a);",
            "const p = ps[0]; take(p!.in.a);",
        ),
    ] {
        assert_eq!(fixed(&program(body)), program(want));
    }
}

#[test]
fn a_value_of_a_record_gets_the_mark() {
    for (body, want) in [
        ("take(r[s]);", "take(r[s]!);"),
        ("take(r.a + 1);", "take(r.a! + 1);"),
        ("rows[s].tags.push(s);", "rows[s]!.tags.push(s);"),
        (
            "const row = rows[s]; row.n = 1;",
            "const row = rows[s]; row!.n = 1;",
        ),
        (
            "const t = s.replace(/a/g, (c) => names[c]); take(t.length);",
            "const t = s.replace(/a/g, (c) => names[c]!); take(t.length);",
        ),
    ] {
        let within = |body: &str| {
            format!(
                "{HEAD}type Row = {{ n: i64; tags: string[] }};
type Of<T> = Record<string, T>;
function run(r: Of<i64>, rows: Of<Row>, names: Of<string>, s: string): void {{ {body} }}"
            )
        };
        assert_eq!(fixed(&within(body)), within(want));
    }
}

#[test]
fn a_value_that_may_be_null_by_its_type_gets_no_mark() {
    for src in [
        "function f(xs: (i64 | null)[]): i64 { return xs[0] + 1; }",
        "function f(p: { a: i64 | null }): i64 { return p.a + 1; }",
        "function f(r: Record<string, i64 | null>): i64 { return r[\"a\"] + 1; }",
        "function f(r: Partial<Record<\"a\" | \"b\", i64>>): i64 { return r.a + 1; }",
        "function f(s: string): number { return parseF64(s) + 1; }",
        "function f(m: Map<string, i64>): i64 { return m.get(\"a\") + 1; }",
        "function f(xs: i64[]): i64 { const x: i64 | null = xs[0]; return x + 1; }",
        "function f(xs: i64[]): i64 { return xs.at(0) + 1; }",
        "function f(xs: i64[]): i64 { return xs.pop() + 1; }",
    ] {
        let e = refused(src);
        assert!(e.all().all(|e| e.fix.is_none()), "{e}: {src}");
    }
}

#[test]
fn a_variable_is_never_null_only_where_the_elements_never_are() {
    compile("function f(xs: (i64 | null)[]): void { let x = xs[0]; x = null; }")
        .unwrap_or_else(|e| panic!("{e}"));
    for src in [
        "function f(xs: i64[]): void { let x = xs[0]; x = null; }",
        "function f(xs: i64[]): void { const x = xs[0]; let y = x; y = null; }",
        "function f(s: string): void { let c = s[0]; c = null; }",
        "function f(s: string): void { let m = /a(b)?/.exec(s); if (m !== null) { let c = m[1]; c = null; } }",
    ] {
        assert_eq!(refused(src).rule, Some("null-with-a-type"), "{src}");
    }
}

#[test]
fn a_plus_before_a_value_says_what_to_write() {
    let given = |code: &str| {
        format!("export function run(s: string, n: i64, b: boolean): number {{ return {code}; }}")
    };
    let told = |code: &str| {
        let e = refused(&given(code));
        let fix = e.fix.as_ref().map(|f| f.text.clone());
        (e.rule.unwrap_or("-"), fix)
    };
    assert_eq!(told("+n"), ("known-operator", Some("n".to_owned())));
    assert_eq!(told("+s"), ("strict-parse", Some("parseF64(s)".to_owned())));
    assert_eq!(told("+b"), ("known-operator", None));
}
