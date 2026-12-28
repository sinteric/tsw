use std::fmt::Write as _;

const HEAD: &str = "type YM = `${number}-${number}`;
type Key = `${\"a\" | \"b\"}:${string}`;
type Px = `${number}px` | \"auto\";
declare function id<T>(x: T): T;
declare function run<T>(f: () => T): T;
declare function str<T extends string>(a: T): T;
declare function list<T>(a: T[]): T[];
export function f(n: i64, s: string, y: YM, k: Key, p: Px): void {
";

fn told(body: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{HEAD}{body}\n}}\n")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}: {}", e.line, e.col, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn whole(src: &str) -> String {
    let e = tsw::compile(src).map(|_| ()).expect_err(src);
    format!("{}:{} {}: {}", e.line, e.col, e.rule.unwrap_or("-"), e.msg)
}

fn as_hint(what: &str, form: &str) -> String {
    format!(
        ": where the text has that form, say so with `{what} as {form}`, which stops the program at that line when it does not"
    )
}

const YM: &str = "`${number}-${number}`";
const KEY: &str = "`a:${string}` | `b:${string}`";

#[test]
fn a_text_that_never_has_the_form_is_refused() {
    let cases = [
        (
            "const a: `${Px | \"\"}` = \"b\";",
            25,
            "\"\" | \"auto\" | `${number}px`",
            "\"b\"",
        ),
        ("const a: YM = \"2024\";", 15, YM, "\"2024\""),
        ("const a: YM = \"1-2-3\";", 15, YM, "\"1-2-3\""),
        (
            "const a: Px = \"10\";",
            15,
            "\"auto\" | `${number}px`",
            "\"10\"",
        ),
        ("const a = \"x\" as YM;", 11, YM, "\"x\""),
        ("const a: Key = `c:${n}`;", 16, KEY, "`c:${i64}`"),
        ("const l: YM[] = [y]; l.push(\"x\");", 29, YM, "\"x\""),
        (
            "const m = new Map<YM, i64>(); m.get(\"x\");",
            37,
            YM,
            "\"x\"",
        ),
    ];
    for (body, col, want, got) in cases {
        let msg = format!("9:{col} known-literal: expected {want}, got {got}");
        assert_eq!(told(body), [msg], "{body}");
    }
}

#[test]
fn a_text_that_may_have_the_form_is_told_about_as() {
    let cases = [
        ("const a: YM = s;", 15, YM, "string", "s"),
        (
            "const a: YM = `${s}-1`;",
            15,
            YM,
            "`${string}-1`",
            "`${s}-1`",
        ),
        (
            "const t = `${n}-1`; const a: YM = t;",
            35,
            YM,
            "string",
            "t",
        ),
        ("const a: `n${i64}-1` = y;", 24, "`n${i64}-1`", YM, "y"),
        ("const a: `${i64}-1` = y;", 23, "`${i64}-1`", YM, "y"),
        ("const a: Key = s;", 16, KEY, "string", "s"),
    ];
    for (body, col, want, got, what) in cases {
        let hint = as_hint(what, want);
        let msg = format!("9:{col} known-literal: expected {want}, got {got}{hint}");
        assert_eq!(told(body), [msg], "{body}");
    }
}

#[test]
fn a_template_in_a_generic_call_is_a_string_as_in_typescript() {
    let taken = [
        "const a: YM = id<YM>(`${n}-1`);",
        "const a: YM = str(`${n}-1`);",
        "const a: YM = run((): YM => `${n}-1`);",
        "const a: YM = [1].reduce<YM>((a, b) => `${n}-1`, \"1-1\");",
        "const a: YM[] = [y].concat([`${n}-1`]);",
        "const a = [y].includes(`${n}-1`);",
        "const a: YM = id(\"1-1\");",
    ];
    for body in taken {
        assert_eq!(told(body), [""; 0], "{body}");
    }
    let refused = [
        "const a: YM = id(`${n}-1`);",
        "const a: YM = run(() => `${n}-1`);",
        "const a: YM = id(n > 1 ? `${n}-1` : \"1-1\");",
        "const a: YM[] = list([`${n}-1`]);",
        "const a: YM[] = [n].map((k) => `${k}-1`);",
        "const a: Map<i64, YM> = new Map([[1, `${n}-1`]]);",
    ];
    for body in refused {
        let msgs = told(body);
        assert!(!msgs.is_empty(), "{body}");
    }
}

#[test]
fn a_test_tells_a_text_from_a_form() {
    let taken = [
        "if (p !== \"auto\") { const w: `${number}px` = p; }",
        "if (p === \"auto\") { const w: \"auto\" = p; }",
        "const a: YM | null = n > 1 ? y : null; if (a !== null) { const b: YM = a; }",
        "const a: YM | \"none\" = n > 1 ? y : \"none\"; const b: YM = a === \"none\" ? \"0-0\" : a;",
    ];
    for body in taken {
        assert_eq!(told(body), [""; 0], "{body}");
    }
    let same = |a: &str, b: &str| {
        format!("one side is {a} here and the other {b}, so this test is always the same")
    };
    assert_eq!(
        told("if (y === \"x\") { f(n, s, y, k, p); }"),
        [format!("9:5 known-literal: {}", same(YM, "\"x\""))]
    );
    let msgs = told("if (k === \"c:1\") { f(n, s, y, k, p); }");
    let both = "`a:${string}` or `b:${string}`";
    assert_eq!(
        msgs,
        [format!("9:5 known-literal: {}", same(both, "\"c:1\""))]
    );
}

#[test]
fn what_a_text_type_is_made_of() {
    for part in ["i64 | null", "u8", "decimal", "string[]", "{ a: i64 }"] {
        let got = whole(&format!(
            "type T = `a${{{part}}}`;\nexport function f(t: T): void {{}}\n"
        ));
        let want = format!(
            "1:14 text-types: a part of a text type is `string`, `number`, `i64`, `boolean`, a text type or a union of texts and numbers, not {part}"
        );
        assert_eq!(got, want);
    }
    let got = whole(
        "function g<T extends string>(a: T): `${T}-x` { return `${a}-x`; }\nexport function f(): string { return g(\"a\"); }\n",
    );
    assert!(
        got.ends_with("not T, which may be any text here: write `string` for it"),
        "{got}"
    );
    let mut src = String::from("type D = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9;\n");
    let end = "export function f(t: T): i64 { return t.length; }\n";
    writeln!(src, "type T = `${{D}}${{D}}${{D}}${{string}}`;").expect("a text takes more");
    assert!(tsw::compile(&format!("{src}{end}")).is_ok());
    let more = src.replace("${string}", "${D}");
    assert_eq!(
        whole(&format!("{more}{end}")),
        "2:10 text-types: this type stands for more than 1000 forms: write `string` for a part of it"
    );
    let long = format!("type T = `{}${{i64}}`;\n{end}", "a".repeat(100_000));
    assert_eq!(
        whole(&long),
        "1:10 text-types: this text type is too long: write `string` for a part of it"
    );
}

#[test]
fn a_record_takes_only_keys_with_the_form() {
    let record = |body: &str| {
        whole(&format!(
            "type Slot = `slot${{i64}}`;
export function f(s: string, n: i64): void {{ {body} }}\n"
        ))
    };
    let e = record(r#"const r: Record<Slot, i64> = { slot1: 1, "slot-x": 2 };"#);
    assert!(e.contains("slot-x"), "{e}");
    let e = record("const r: Record<Slot, i64> = {}; r[s] = 1;");
    assert!(e.contains("s as `slot${i64}`"), "{e}");
    let e = record("const r: Record<Slot, i64> = {}; const one: i64 = r[`slot${n}`];");
    assert!(e.contains("i64 | null"), "{e}");
    let e = record("const r: Record<Slot | \"none\", i64> = { none: 1 };");
    assert!(e.contains("record-keys"), "{e}");
    assert!(e.contains("Partial<Record<"), "{e}");
}

#[test]
fn only_a_check_while_the_program_runs_brings_its_code() {
    let size = |ty: &str, end: &str| {
        let src = format!(
            "type T = {ty};
export function f(n: i64): string {{ const t: T = `${{n}}-1`; return t{end}; }}\n"
        );
        let out = tsw::compile(&src).unwrap_or_else(|e| panic!("{e}\n{src}"));
        tsw::strip_sites(&out.wasm).len()
    };
    let plain = size("string", "");
    assert_eq!(size(YM, ""), plain);
    assert!(size(YM, ".concat(\"\") as T") > plain);
}
