const HEAD: &str = "type Row = { a: i64 };
class Box<T> { constructor(readonly held: T) {} }
class Cat { constructor(readonly name: string) {} }
declare function use(n: i64): void;
export function run(n: i64, row: Row, rows: Row[], words: string[]): i64 {
const x: unknown = n > 1 ? \"a\" : n;
const m = new Map<string, i64>();
";

fn told(body: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{HEAD}{body}\nreturn n;\n}}")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}: {}", e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn refused(cases: &[(&str, &str, &str)]) {
    for (body, rule, has) in cases {
        let all = told(body);
        let [one] = &all[..] else {
            panic!("{body}: {all:?}");
        };
        assert!(one.starts_with(&format!("{rule}: ")), "{body}: {one}");
        assert!(one.contains(has), "{body}: {one}");
    }
}

fn wasm(src: &str) -> Vec<u8> {
    tsw::compile(src)
        .unwrap_or_else(|e| panic!("{src}: {e:?}"))
        .wasm
}

#[test]
fn an_unknown_takes_what_a_test_finds_again() {
    for body in [
        "const a: unknown = n;",
        "const a: unknown = [1, \"b\", [null]];",
        "const a: unknown = { id: n, deep: { on: true } };",
        "const a: unknown = new Cat(\"tom\");",
        "const a: unknown = [...words];",
        "const a: unknown = Temporal.PlainDate.from(\"2026-01-02\");",
        "const a: unknown = new RangeError(\"far\");",
        "const a: Record<string, unknown> = { row: { a: row.a } };",
        "const a: Readonly<Record<string, unknown>> = { ...Object.fromEntries(m) };",
        "const a: unknown = x ?? null;",
    ] {
        assert_eq!(told(body), [""; 0], "{body}");
    }
}

#[test]
fn an_unknown_refuses_what_no_test_finds_again() {
    let rule = "unknown-holds-data";
    refused(&[
        ("const a: unknown = row;", rule, "a literal with the fields"),
        (
            "const a: unknown = rows;",
            rule,
            "`rows.map((x): unknown =>",
        ),
        ("const a: unknown = words;", rule, "`[...words]`"),
        (
            "const a: unknown = m;",
            rule,
            "`{ ...Object.fromEntries(m) }`",
        ),
        ("const a: unknown = new Set(words);", rule, "make a list"),
        ("const a: unknown = (k: i64) => k;", rule, "the function"),
        ("const a: unknown = new Box(n);", rule, "type parameters"),
        (
            "const a: unknown = [{ k: 1 }][n]?.k;",
            "missing-is-not-null",
            "?? null",
        ),
    ]);
}

#[test]
fn an_unknown_does_nothing_before_a_test() {
    let first = "typeof-first";
    let holds = "unknown-holds-data";
    refused(&[
        ("const a = x + \"b\";", first, "typeof x === \"string\""),
        ("const a: string = x;", first, "typeof x === \"string\""),
        ("const a: i64 = x;", first, "`toI64(x)`"),
        ("const a = x.length;", first, "typeof x"),
        ("const a = x[0];", first, "Array.isArray(x)"),
        ("for (const a of x) { use(1); }", first, "Array.isArray(x)"),
        ("if (x) { use(1); }", first, "typeof x"),
        ("const a = x.name;", holds, "x instanceof ..."),
        (
            "const a = x[\"k\"];",
            holds,
            "(x as Readonly<Record<string, unknown>>)[\"k\"]",
        ),
        (
            "const a = { ...x };",
            holds,
            "...(x as Readonly<Record<string, unknown>>)",
        ),
        (
            "const a = x.message;",
            "caught-is-unknown",
            "x instanceof Error",
        ),
        (
            "const y: unknown = n; const a = x === y;",
            "comparable-values",
            "which kind it is first",
        ),
    ]);
}

#[test]
fn as_and_guards_tell_only_what_a_test_can() {
    let holds = "unknown-holds-data";
    let read = "readonly-value";
    refused(&[
        ("const a = x as Row;", holds, "`parseJson<Row>(text)`"),
        ("const a = x as i64;", holds, "`toI64(x as number)`"),
        ("const a = x as unknown[];", read, "`readonly unknown[]`"),
        (
            "const a = x as Record<string, unknown>;",
            read,
            "`Readonly<Record<string, unknown>>`",
        ),
        (
            "const a = (v: unknown): v is Row => typeof v === \"object\";",
            holds,
            "a guard cannot tell",
        ),
        (
            "const a = (v: unknown): v is string[] => Array.isArray(v);",
            holds,
            "a guard cannot tell",
        ),
        (
            "const a = (v: unknown): v is Record<string, unknown> => v !== null;",
            read,
            "`Readonly<Record<string, unknown>>`",
        ),
    ]);
}

#[test]
fn a_fix_makes_what_comes_out_readonly() {
    let src = "export function run(text: string): i64 {
  const x: unknown = text;
  const all = x as unknown[];
  return all.length;
}
";
    let e = tsw::compile(src).err().expect("the program is refused");
    let fixed = e.fix.expect("a fix").apply(src).expect("it fits");
    assert!(fixed.contains("x as readonly unknown[];"), "{fixed}");
    wasm(&fixed);
}

#[test]
fn a_value_that_is_not_null_keeps_the_type_unknown_in_a_place() {
    let body = "if (x === null) { return 0; }
const made = { x, all: [x] };
const own: { x: unknown; all: unknown[] } = made;
const keyed: Map<string, unknown> = new Map([[\"a\", x]]);";
    assert_eq!(told(body), [""; 0]);
}

#[test]
fn a_module_holds_only_the_kinds_that_its_program_puts_in() {
    let one = wasm("export function run(n: i64): string { const x: unknown = n; return `${x}`; }");
    let all = wasm(
        "class Cat { toString(): string { return \"a cat\"; } }
export function run(n: i64): string {
  const all: unknown[] = [n, new Cat(), { n }, Temporal.PlainDate.from(\"2026-01-02\")];
  return all.map((x) => `${x}`).join();
}",
    );
    assert!(one.len() * 2 < all.len(), "{} {}", one.len(), all.len());
    let none = wasm("export function run(n: i64): string { return `${n}`; }");
    assert!(none.len() < one.len(), "{} {}", none.len(), one.len());
}
