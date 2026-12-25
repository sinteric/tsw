use tsw_host::{Engine, Host};

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e}\n{src}"))
}

fn refused(src: &str) -> tsw::CompileError {
    match tsw::compile(src) {
        Ok(_) => panic!("compiled, but should be refused:\n{src}"),
        Err(e) => e,
    }
}

fn each_engine<T: PartialEq + std::fmt::Debug>(
    src: &str,
    name: &str,
    want: T,
    call: impl Fn(&mut tsw_host::Program<()>, &str) -> T,
) {
    let out = build(src);
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        assert_eq!(call(&mut p, name), want, "{e:?}: {src}");
    }
}

fn text(src: &str, want: &str) {
    each_engine(src, "run", want.to_owned(), |p, n| {
        p.call::<(), String>(n, ()).expect("runs")
    });
}

fn int(src: &str, want: i64) {
    each_engine(src, "run", want, |p, n| {
        p.call::<(), i64>(n, ()).expect("runs")
    });
}

const SIZE: &str = "type Size = \"small\" | \"large\";\nfunction pick(n: i64): Size {\n  return n === 1 ? \"large\" : \"small\";\n}\n";

#[test]
fn two_names_for_one_union_are_one_type() {
    let src = "type Dir = \"a\" | \"b\";\ntype Align = \"b\" | \"a\";\nconst dirs: Dir[] = [\"a\", \"b\"];\nfunction flip(x: Align): Dir { return x === \"a\" ? \"b\" : \"a\"; }\nexport function run(): string { return dirs.map((d) => `${flip(d)}`).join(\"\"); }\nexport function give(x: Align): Dir { return flip(x); }\n";
    text(src, "ba");
}

#[test]
fn an_inline_union_with_a_named_union_s_literals_is_that_type() {
    let late = "export function weight(s: \"small\" | \"large\"): i64 {\n  return s === \"small\" ? 1 : 5;\n}\nexport function first(s: Size): i64 { return 0; }\ntype Size = \"small\" | \"large\";\n";
    let early = "type Size = \"small\" | \"large\";\nexport function weight(s: \"small\" | \"large\"): i64 {\n  return s === \"small\" ? 1 : 5;\n}\n";
    let size = tsw::Wit::Enum(
        Some("Size".to_owned()),
        vec!["small".to_owned(), "large".to_owned()],
    );
    for src in [late, early] {
        let o = build(src);
        assert_eq!(
            o.interface.export("weight").expect("export").func.params[0].ty,
            size
        );
    }
}

#[test]
fn a_literal_union_is_a_string_in_string_operators() {
    text(
        &format!("{SIZE}export function run(): string {{ const u = pick(1); return u + \"!\"; }}"),
        "large!",
    );
    text(
        &format!(
            "{SIZE}export function run(): string {{ const u = pick(1); const v = pick(0); return u + v; }}"
        ),
        "largesmall",
    );
    int(
        &format!(
            "{SIZE}export function run(): i64 {{ const u = pick(1); const s = \"m\"; return u < s ? 1 : 0; }}"
        ),
        1,
    );
    int(
        &format!(
            "{SIZE}export function run(): i64 {{ const u = pick(0); const v = pick(1); return u > v ? 1 : 0; }}"
        ),
        1,
    );
}

#[test]
fn a_literal_union_meets_a_string_in_a_conditional() {
    text(
        &format!(
            "{SIZE}function f(b: boolean): string {{ const size = pick(1); const r = b ? size : \"x\"; return r; }}\nexport function run(): string {{ return f(true) + f(false); }}"
        ),
        "largex",
    );
    text(
        &format!(
            "{SIZE}function f(b: boolean): string {{ const size = pick(0); const r = b ? \"x\" : size; return r; }}\nexport function run(): string {{ return f(true) + f(false); }}"
        ),
        "xsmall",
    );
    int(
        &format!(
            "{SIZE}function f(b: boolean): i64 {{ const size = pick(1); const r = b ? size : \"small\"; const s: Size = r; return s === \"large\" ? 1 : 0; }}\nexport function run(): i64 {{ return f(true) * 10 + f(false); }}"
        ),
        10,
    );
}

#[test]
fn a_literal_union_meets_a_string_after_nullish() {
    let f = "function maybe(n: i64): Size | null {\n  return n === 0 ? null : pick(n);\n}\n";
    text(
        &format!(
            "{SIZE}{f}export function run(): string {{ const a: string = maybe(0) ?? \"x\"; const b = maybe(1) ?? \"y\"; return a + b; }}"
        ),
        "xlarge",
    );
    int(
        &format!(
            "{SIZE}{f}export function run(): i64 {{ const k = maybe(0) ?? \"small\"; const s: Size = k; return s === \"small\" ? 1 : 0; }}"
        ),
        1,
    );
}

#[test]
fn an_array_or_null_takes_its_element_type_from_the_annotation() {
    int(
        "export function run(): i64 { const xs: i64[] | null = []; return xs === null ? -1 : xs.length; }",
        0,
    );
    int(
        "export function run(): i64 { const xs: f64[] | null = [1, 2]; if (xs === null) { return -1; } return toI64(xs.reduce((a, x) => a + x, 0.5)); }",
        3,
    );
    each_engine(
        "function sum(xs: i64[]): i64 | null { return xs.reduce((a, x) => a + x, 0); }\nexport function run(): i64 { const s = sum([1, 2, 3]); return s === null ? -1 : s; }",
        "run",
        6,
        |p, n| p.call::<(), i64>(n, ()).expect("runs"),
    );
}

#[test]
fn an_array_of_union_values_joins_after_map() {
    text(
        &format!(
            "{SIZE}export function run(): string {{\n  const xs: Size[] | null = [pick(0), pick(1)];\n  const ys = xs ?? [];\n  return ys.map((x) => `${{x}}`).join(\", \");\n}}\n"
        ),
        "small, large",
    );
}

#[test]
fn integers_in_other_bases_are_i64() {
    int(
        "export function run(): i64 { const a = 0x1e; const b: i64 = 0x1F; const c = 0b101; const d = 0o17; return a * 1000000 + b * 10000 + c * 100 + d + 1_000; }",
        30_000_000 + 310_000 + 500 + 15 + 1_000,
    );
    int(
        "export function run(): i64 { return 0x7fff_ffff_ffff_ffff; }",
        i64::MAX,
    );
    let e = refused("export function run(): i64 { return 0x8000000000000000; }");
    assert!(e.msg.contains("does not fit in an i64"), "{e}");
    each_engine(
        "export function run(): f64 { const x: f64 = 0x10; return x; }",
        "run",
        16.0,
        |p, n| p.call::<(), f64>(n, ()).expect("runs"),
    );
}

#[test]
fn the_smallest_i64_is_a_literal() {
    int(
        "export function run(): i64 { return -9223372036854775808; }",
        i64::MIN,
    );
    int(
        "export function run(): i64 { const m = -9_223_372_036_854_775_808; return m === -9223372036854775807 - 1 ? 1 : 0; }",
        1,
    );
    let e = refused("export function run(): i64 { return 9223372036854775808; }");
    assert!(e.msg.contains("does not fit in an i64"), "{e}");
}

#[test]
fn the_decimal_fix_keeps_only_the_number() {
    for (src, want) in [
        (
            "export function run(): string { const d: decimal = -(12.5); return d.toString(); }",
            "decimal(\"-12.5\")",
        ),
        (
            "export function run(): string { const d: decimal = 0x10; return d.toString(); }",
            "decimal(\"16\")",
        ),
    ] {
        let e = refused(src);
        assert_eq!(e.rule, Some("decimal-literal"), "{e}");
        let fix = e.fix.expect("a fix");
        assert_eq!(fix.text, want);
        build(&fix.apply(src).expect("the fix applies"));
    }
}
