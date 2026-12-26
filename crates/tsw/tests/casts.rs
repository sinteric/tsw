const HEAD: &str = "type Size = \"s\" | \"m\";
type Row = { a: i64 };
type Wide = { a: i64; b: i64 };
type Shape = { kind: \"dot\"; x: i64 } | { kind: \"line\"; to: i64 };
class Box { n: i64 = 1; }
declare function kept(f: () => string): void;
export function run(n: i64, f: number): i64 {
const m: string | i64 | null = [n, \"a\"][n] ?? null;
const words: string[] = [\"s\"];
const held: readonly i64[] = [n];
const row: Row = { a: n };
const twice = (x: i64): i64 => x * 2;
const size: Size = n > 1 ? \"s\" : \"m\";
const word = [{ k: \"a\" }][n]?.k;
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

#[test]
fn as_takes_a_value_that_may_be_of_the_type() {
    for body in [
        "const a = m as string;",
        "const a = m as i64 | null;",
        "const a = m as Size | i64;",
        "const a = m! as \"x\" | 2;",
        "const a = word as string;",
        "const a = n as number;",
        "const a = n as 1 | 2;",
        "const a = [] as Size[];",
        "const a = \"s\" as Size;",
        "const a = { kind: \"dot\", x: n } as Shape;",
        "const a = held as readonly i64[];",
        "const a = null as string | null;",
    ] {
        assert_eq!(told(body), [""; 0], "{body}");
    }
}

#[test]
fn as_refuses_a_value_that_is_never_of_the_type() {
    refused(&[
        ("const a = \"x\" as i64;", "type-mismatch", "got string"),
        ("const a = 5 as string;", "type-mismatch", "got i64"),
        ("const a = null as string;", "type-mismatch", "got null"),
        ("const a = \"z\" as Size;", "known-literal", "is not a Size"),
        ("const a = f as i64;", "no-mixed-numbers", "toI64"),
        ("const a = n as number as i64;", "no-mixed-numbers", "toI64"),
        ("const a = { b: 1 } as Row;", "known-field", "no field `b`"),
        ("const a = {} as Row;", "every-field", "missing field `a`"),
        ("const a = m as any;", "no-any", "`any`"),
        ("const a = m as unknown;", "type-mismatch", "only errors"),
        (
            "const a = word as string | null;",
            "missing-is-not-null",
            "?? null",
        ),
        (
            "const a = size as \"s\"; const b: \"m\" = a;",
            "known-literal",
            "\"m\"",
        ),
    ]);
}

#[test]
fn as_does_not_say_what_is_inside_a_value() {
    refused(&[
        (
            "const a = words as Size[];",
            "as-checks-one-value",
            "string[] is Size[]",
        ),
        (
            "const a = row as Wide;",
            "as-checks-one-value",
            "Row is Wide",
        ),
        (
            "const a = twice as (x: string) => string;",
            "as-checks-one-value",
            "(i64) => i64",
        ),
        (
            "const a = held as i64[];",
            "readonly-value",
            "readonly i64[]",
        ),
    ]);
}

#[test]
fn the_older_form_is_written_with_as() {
    let src = "export function run(n: i64): i64 {\n  const xs: (string | i64)[] = [n];\n  return <i64>xs[0]! + 1;\n}\n";
    let e = tsw::compile(src).err().expect("refused");
    assert_eq!(e.rule, Some("no-type-assertions"));
    let fixed = e.fix.expect("a fix").apply(src).expect("applies");
    assert!(fixed.contains("return (xs[0]! as i64) + 1;"), "{fixed}");
    assert!(tsw::compile(&fixed).is_ok());
}

#[test]
fn satisfies_checks_a_value_and_keeps_its_type() {
    for body in [
        "const a = { s: 1, m: 2 } satisfies Record<Size, i64>; const b = a.s + a.m;",
        "const a = { s: \"x\" } satisfies Record<string, string>; const b = a.s.length;",
        "const a = { kind: \"dot\", x: n } satisfies Shape; const b = a.x;",
        "const a = [\"s\"] satisfies Size[]; const b: readonly Size[] = a;",
        "const a = { k: [\"s\"] } as const satisfies Record<string, readonly string[]>;",
        "const a = new Box() satisfies Box; const b = a.n;",
    ] {
        assert_eq!(told(body), [""; 0], "{body}");
    }
}

#[test]
fn satisfies_refuses_what_does_not_fit() {
    refused(&[
        (
            "const a = { a: 1, b: 2 } satisfies Row;",
            "known-field",
            "`b`",
        ),
        ("const a = {} satisfies Row;", "every-field", "`a`"),
        (
            "const a = { a: \"x\" } satisfies Row;",
            "type-mismatch",
            "i64",
        ),
        ("const a = \"z\" satisfies Size;", "known-literal", "Size"),
        (
            "const a = [\"s\", \"z\"] satisfies Size[];",
            "known-literal",
            "Size",
        ),
        (
            "const a = { s: 1 } satisfies Record<Size, i64>;",
            "every-field",
            "`m`",
        ),
        (
            "const a = { s: 1, m: 2, l: 3 } satisfies Record<Size, i64>;",
            "known-field",
            "`l`",
        ),
        (
            "const a = { kind: \"dot\" } satisfies Shape;",
            "every-field",
            "`x`",
        ),
        (
            "const a = { kind: \"gap\" } satisfies Shape;",
            "known-kind",
            "gap",
        ),
        ("const a = held satisfies i64[];", "readonly-value", "i64[]"),
        (
            "const a = { k: [\"s\"] } as const satisfies Record<string, string[]>;",
            "readonly-value",
            "after `satisfies` too",
        ),
        (
            "const a = { a: 1 } satisfies Record<string, i64>; const b = a.c;",
            "known-field",
            "`c`",
        ),
    ]);
}
