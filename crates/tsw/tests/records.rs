use tsw::{MapKind, Wit, compile};

fn errors(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}", e.line, e.col, e.rule.unwrap_or("-")))
        .collect()
}

fn message(src: &str) -> String {
    tsw::compile(src).err().expect("the program is refused").msg
}

fn fixed(src: &str) -> String {
    let e = tsw::compile(src).err().expect("the program is refused");
    let fix = e.fix.unwrap_or_else(|| panic!("a fix: {}", e.msg));
    fix.apply(src).expect("the fix is inside the text")
}

fn body(text: &str) -> String {
    format!(
        "type Name = \"a\" | \"b\";\nexport function run(n: i64): i64 {{\n{text}\n  return n;\n}}\n"
    )
}

#[test]
fn a_key_is_text() {
    let src = "type Name = \"a\" | \"b\";
export function run(n: i64, k: string): i64 {
  const a: Record<i64, string> = {};
  const b: { [id: number]: string } = {};
  const c: Record<boolean, i64> = {};
  const d: Record<Name, i64> = { a: 1, b: 2 };
  const e = d[k];
  const f = Object.fromEntries([[1, 2]]);
  const g = d.c;
  return n;
}
";
    assert_eq!(
        errors(src),
        [
            "3:19 record-keys",
            "4:15 record-keys",
            "5:19 record-keys",
            "7:15 known-literal",
            "8:13 record-keys",
            "9:13 known-field",
        ]
    );
}

#[test]
fn a_record_of_a_union_has_every_key() {
    for text in [
        "  const r: Record<Name, i64> = { a: 1 };",
        "  const r: Record<Name, i64> = {};",
        "  const p: Partial<Record<Name, i64>> = { a: 1, b: 2 };\n  const r: Record<Name, i64> = { ...p };",
        "  const k: Name = n > 0 ? \"a\" : \"b\";\n  const r: Record<Name, i64> = { [k]: 1 };",
    ] {
        let e = errors(&body(text));
        assert!(
            e.iter().all(|e| e.ends_with("every-field")),
            "{text}: {e:?}"
        );
        assert_eq!(e.len(), 1, "{text}");
    }
    let over = body(
        "  const r: Record<Name, i64> = { a: 1, b: 2 };\n  const s: Record<Name, i64> = { ...r, a: 3, ...r };",
    );
    assert_eq!(errors(&over), ["4:49 object-spread"]);
    let gone = body("  const r: Record<Name, i64> = { a: 1, b: 2 };\n  delete r.a;");
    assert_eq!(errors(&gone), ["4:3 known-operator"]);
    let more = body("  const r: Record<Name, i64> = { a: 1, b: 2, c: 3 };");
    assert_eq!(errors(&more), ["3:46 known-field"]);
    let asked = body(
        "  const r: Record<Name, i64> = { a: 1, b: 2 };\n  if (Object.hasOwn(r, \"a\")) { return 1; }",
    );
    assert_eq!(errors(&asked), ["4:7 never-null"]);
}

#[test]
fn a_change_of_a_key_that_may_be_missing_says_where_it_starts() {
    for (text, want) in [
        ("r.a++;", "r.a = (r.a ?? 0) + 1;"),
        (
            "r[\"x y\"] -= n * 2;",
            "r[\"x y\"] = (r[\"x y\"] ?? 0) - n * 2;",
        ),
        ("s.a += \"b\";", "s.a = (s.a ?? \"\") + \"b\";"),
    ] {
        let of = |text: &str| {
            body(&format!(
                "  const r: Record<string, i64> = {{}};\n  const s: Record<string, string> = {{}};\n  {text}"
            ))
        };
        assert_eq!(errors(&of(text)), ["5:3 index-is-nullable"], "{text}");
        let done = fixed(&of(text));
        assert_eq!(done, of(want));
        assert_eq!(errors(&done), Vec::<String>::new());
    }
}

#[test]
fn a_number_as_a_key_is_written_as_text() {
    let src = body("  const r: Record<string, i64> = {};\n  r[n] = 1;");
    assert_eq!(errors(&src), ["4:5 record-keys"]);
    assert_eq!(
        fixed(&src),
        body("  const r: Record<string, i64> = {};\n  r[`${n}`] = 1;")
    );
    let src = body("  const r: Record<string, i64> = { 1: 2 };");
    assert_eq!(
        fixed(&src),
        body("  const r: Record<string, i64> = { \"1\": 2 };")
    );
}

#[test]
fn a_record_and_an_object_do_not_mix() {
    for (text, want) in [
        (
            "const p = { x: 1 };\n  const r: Record<string, i64> = { ...p };",
            "4:39 object-spread",
        ),
        (
            "const p = { x: 1 };\n  const r: Record<string, i64> = p;",
            "4:34 type-mismatch",
        ),
        (
            "const r: Record<string, i64> = {};\n  const p: { x: i64 } = { x: 1, ...r };",
            "4:36 object-spread",
        ),
        (
            "const r: Record<string, i64> = {};\n  const { a, ...rest } = r;",
            "4:14 destructure-names",
        ),
        (
            "const p = { x: 1 };\n  const k = Object.keys(p);",
            "4:13 record-keys",
        ),
        ("const p = { x: 1, [`k${n}`]: 2 };", "3:21 known-syntax"),
        ("const p: Partial<{ x: i64 }> = {};", "3:12 known-type-form"),
        (
            "const p: Partial<Record<Name, i64 | null>> = {};",
            "3:12 one-missing-value",
        ),
    ] {
        assert_eq!(errors(&body(&format!("  {text}"))), [want], "{text}");
    }
}

#[test]
fn the_inside_of_a_record_does_not_show() {
    let src = body(
        "  const r: Record<string, i64> = { table: 1, held: 2 };\n  const s: Record<Name, i64> = { a: 1, b: 2 };\n  const t = s.held;",
    );
    assert_eq!(errors(&src), ["5:13 known-field"]);
    let src = body("  const r: Record<string, string> = {};\n  const s: Record<string, i64> = r;");
    assert_eq!(
        message(&src),
        "expected Record<string, i64>, got Record<string, string>"
    );
}

#[test]
fn a_loop_over_a_record_goes_through_its_entries() {
    let src =
        body("  const r: Record<string, i64> = {};\n  for (const [k, v] of r) { assert(v > 0); }");
    assert_eq!(errors(&src), ["4:24 for-of-arrays"]);
    assert_eq!(errors(&fixed(&src)), Vec::<String>::new());
}

#[test]
fn a_record_that_does_not_change() {
    let src = "const R: Record<string, i64> = { a: 1 };
export function run(r: i64): i64 {
  const s: Readonly<Record<string, i64[]>> = { a: [1] };
  R.b = 2;
  delete R.a;
  s.a = [];
  s.a?.push(1);
  return R.a ?? r;
}
";
    assert_eq!(
        errors(src),
        [
            "4:3 constants-do-not-change",
            "5:10 constants-do-not-change",
            "6:3 readonly-no-change",
            "7:3 readonly-no-change",
        ]
    );
}

#[test]
fn a_record_crosses_to_the_host() {
    let sides = || Wit::Enum(None, vec!["a".into(), "b".into()]);
    for (ty, kind, key) in [
        ("Record<string, i64>", MapKind::Record, Wit::String),
        ("{ [name: string]: i64 }", MapKind::Record, Wit::String),
        ("Record<\"a\" | \"b\", i64>", MapKind::Record, sides()),
        (
            "Partial<Record<\"a\" | \"b\", i64>>",
            MapKind::Partial,
            sides(),
        ),
    ] {
        let src = format!("export function run(r: {ty}): {ty} {{ return r; }}");
        let out = compile(&src).unwrap_or_else(|e| panic!("{ty}: {e}"));
        let func = &out.interface.exports[0].func;
        let wit = Wit::Map(kind, Box::new(key), Box::new(Wit::S64));
        assert_eq!(func.params[0].ty, wit, "{ty}");
        assert_eq!(func.result, Some(wit), "{ty}");
    }
}

#[test]
fn a_type_of_the_program_takes_the_name() {
    let src = "type Record = { a: i64 };
class Object { a: i64 = 1; }
export function run(n: i64): i64 {
  const r: Record = { a: n };
  return r.a + new Object().a;
}
";
    assert_eq!(errors(src), Vec::<String>::new());
}

#[test]
fn a_constant_record_is_data() {
    let src = |read: &str| {
        let of = |n: usize| (0..n).map(|i| format!("k{i}: {i}")).collect::<Vec<_>>();
        format!(
            "type Name = \"a\" | \"b\";
const MANY: Record<string, i64> = {{ {} }};
const BY: Record<Name, string> = {{ b: \"bee\", a: \"ay\" }};
export function run(k: string, n: Name): string {{
  return {read};
}}
",
            of(300).join(", ")
        )
    };
    let size = |read: &str| tsw::compile(&src(read)).expect("compiles").wasm.len();
    let (none, by, many) = (size("k"), size("BY[n]"), size("`${MANY[k] ?? 0}`"));
    assert!(by - none < 400, "{none} {by}");
    assert!(many - none < 300 * 40 + 6000, "{none} {many}");
}
