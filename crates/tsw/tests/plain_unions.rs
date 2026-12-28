const HEAD: &str = "type P = { a: i64 };
type V = string | i64;
type W = string | i64[] | P;
class Tag { name: string = \"a\"; }
class Fixed { readonly name: string = \"a\"; }
declare function later(f: () => string): void;
export function run(n: i64): i64 {
const v: V = n > 1 ? \"a\" : n;
const w: W = n > 1 ? \"a\" : n > 0 ? [n] : { a: n };
const m: V | null = n > 0 ? v : null;
";

fn told(body: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{HEAD}{body}\nreturn n;\n}}")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}: {}", e.line, e.col, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

#[test]
fn a_value_of_several_kinds_is_tested_before_it_is_used() {
    let typeof_v = "`typeof v === \"number\"`";
    let is_list = "`Array.isArray(w)`";
    let cases = [
        ("const x = v + 1;", 11, "string | i64", typeof_v),
        ("const x = v < 2;", 11, "string | i64", typeof_v),
        ("const x = -v;", 12, "string | i64", typeof_v),
        ("const x = !v;", 12, "string | i64", typeof_v),
        ("const x = v || 1;", 11, "string | i64", typeof_v),
        ("const x = v.length;", 11, "string | i64", typeof_v),
        ("const x = v.trim();", 11, "string | i64", typeof_v),
        ("const x = Math.max(v, 1);", 20, "string | i64", typeof_v),
        ("switch (v) { case 1: break; }", 9, "string | i64", typeof_v),
        (
            "if (m) {}",
            5,
            "string | i64 | null",
            "`typeof m === \"number\"`",
        ),
        ("const x = w.length;", 11, "string | i64[] | P", is_list),
        ("const x = w[0];", 11, "string | i64[] | P", is_list),
        ("for (const x of w) {}", 17, "string | i64[] | P", is_list),
        ("const x = `${w}`;", 14, "string | i64[] | P", is_list),
        ("const { a } = w;", 9, "string | i64[] | P", "`typeof`"),
        ("let x: V = v; x += 1;", 15, "string | i64", "`typeof`"),
        ("let x: V = v; x++;", 15, "string | i64", "`typeof`"),
    ];
    for (body, col, ty, how) in cases {
        let msg = format!(
            "11:{col} typeof-first: {ty} may be of several kinds here: tell which kind it is first, with {how}"
        );
        assert_eq!(told(body), [msg], "{body}");
    }
    assert_eq!(
        told("const x: string = v;"),
        [
            "11:19 typeof-first: expected string, got string | i64: tell which kind it is first, with `typeof v === \"string\"`"
        ]
    );
}

#[test]
fn a_test_that_always_gives_the_same_is_refused() {
    let cases = [
        (
            "if (typeof v === \"boolean\") {}",
            "11:5 known-literal: `typeof` gives \"string\" or \"number\" for string | i64, so this test for \"boolean\" is always the same",
        ),
        (
            "if (typeof n === \"number\") {}",
            "11:5 known-literal: `typeof` gives \"number\" for i64, so this test for \"number\" is always the same",
        ),
        (
            "if (Array.isArray(v)) {}",
            "11:5 known-literal: this is string | i64, so `Array.isArray` always gives the same answer",
        ),
        (
            "if (v instanceof Tag) {}",
            "11:5 instanceof-classes: this is never true: string | i64 is never made from `Tag`",
        ),
        (
            "switch (typeof v) { case \"string\": break; }",
            "11:1 every-case: switch is not exhaustive: missing \"number\"",
        ),
        (
            "switch (typeof v) { case \"string\": break; case \"number\": break; case \"object\": break; }",
            "11:70 known-literal: this is never \"object\" here, so this case never runs",
        ),
    ];
    for (body, want) in cases {
        assert_eq!(told(body), [want], "{body}");
    }
}

#[test]
fn only_kinds_that_a_test_tells_apart_make_a_union() {
    let cases = [
        (
            "string[] | i64[]",
            "string[] and i64[] are both lists",
            "parts-told-apart",
        ),
        ("V | u8", "i64 and u8 are both numbers", "parts-told-apart"),
        (
            "(() => i64) | ((x: i64) => i64)",
            "() => i64 and (i64) => i64 are both functions",
            "parts-told-apart",
        ),
        (
            "P | decimal",
            "a decimal and an object type are both objects",
            "parts-told-apart",
        ),
        (
            "{ a: i64 } | { a: i64; b?: i64 } | string",
            "the members of a union share one field that tells them apart",
            "tag-in-unions",
        ),
    ];
    for (ty, want, rule) in cases {
        let got = told(&format!("const x = (y: {ty}): i64 => 1;"));
        let [one] = &got[..] else {
            panic!("{ty}: {got:?}");
        };
        assert!(one.contains(want) && one.contains(rule), "{ty}: {one}");
    }
}

#[test]
fn a_union_is_made_of_others_and_taken_apart() {
    for body in [
        "const x: V | boolean = true;",
        "const x: V | \"a\" | null = null;",
        "const x: W | V = 1;",
        "const x: Exclude<V | boolean, string> = 1;",
        "const x: Extract<W, string | P> = \"a\";",
        "const x: Exclude<V, i64> = \"a\"; x.trim();",
        "const x: NonNullable<V | null> = 1;",
        "const x: string = typeof m === \"string\" ? m : \"none\";",
        "const x = [1, \"a\"]; x.push(\"b\", 2);",
        "const x: string = `${m ?? \"none\"}`;",
        "const f = (x: V): V => x; const g: (x: string) => V = (s) => f(s);",
        "const t: V | Fixed = new Fixed(); later(() => (t instanceof Fixed ? t.name : \"\"));",
    ] {
        assert_eq!(told(body), Vec::<String>::new(), "{body}");
    }
    for (body, want) in [
        (
            "const x: V = true;",
            "11:14 type-mismatch: expected string | i64, got boolean",
        ),
        (
            "const x: Exclude<V | boolean, string> = \"a\";",
            "11:41 type-mismatch: expected i64 | boolean, got string",
        ),
        (
            "const x = [1, \"a\"]; x.push(true);",
            "11:28 type-mismatch: expected string | i64, got boolean",
        ),
        (
            "const x = v === true;",
            "11:11 comparable-values: cannot compare string | i64 with boolean",
        ),
        (
            "const f = (x: string | Temporal.PlainDate): boolean => x === x;",
            "11:56 comparable-values: string | Temporal.PlainDate may be Temporal.PlainDate, which `===` does not compare: tell which kind it is first",
        ),
        (
            "const x = parseJson<string | Temporal.PlainDate>(\"1\");",
            "11:21 json-types: string | Temporal.PlainDate has no form in JSON: JSON writes two of its kinds as a text",
        ),
    ] {
        assert_eq!(told(body), [want], "{body}");
    }
}

#[test]
fn a_kept_object_of_a_class_with_fields_that_change_stays_readonly() {
    let body = "const show = (x: V | Tag): string => { if (x instanceof Tag) { x.name = \"b\"; } return \"\"; };
const t: V | Tag = n > 1 ? new Tag() : \"q\";
later(() => show(t));";
    assert_eq!(
        told(body),
        [
            "13:18 kept-reads-only: expected string | i64 | Tag, got string | Readonly<Tag>: `t` is used by a function the host keeps, and every later run shares it, so it is readonly all the way down, and `show` does more than read it, at 11:64; copy it into a new value, or write `readonly` at every field of `Tag`"
        ]
    );
    let reads = body.replace("x.name = \"b\";", "return x.name;");
    assert_eq!(told(&reads), Vec::<String>::new());
    let fixed = reads.replace("Tag", "Fixed");
    assert_eq!(told(&fixed), Vec::<String>::new());
}

#[test]
fn a_union_crosses_when_each_kind_does() {
    for (src, want) in [
        (
            "export function f(x: string | i64): i64 { return 1; }",
            "string | i64",
        ),
        (
            "export function f(x: i64 | \"auto\" | null): i64 { return 1; }",
            "\"auto\" | i64 | null",
        ),
        (
            "export function f(x: { v: boolean | string[] }): i64 { return 1; }",
            "{ v: boolean | string[] }",
        ),
        (
            "export function f(x: string | RegExp): i64 { return 1; }",
            "stays-in-program",
        ),
        (
            "class Box { n: i64 = 0; }\nexport function f(x: Box | i64): i64 { return 1; }",
            "no-classes-across",
        ),
        (
            "export function f(x: i64 | { v: unknown }): i64 { return 1; }",
            "no-unknown-across",
        ),
    ] {
        let got = match tsw::compile(src) {
            Ok(out) => {
                let f = &out.interface.export("f").expect("an export").func;
                out.interface.ts_type(&f.param_types()[0])
            }
            Err(e) => e.rule.expect("a rule").to_owned(),
        };
        assert_eq!(got, want, "{src}");
    }
}
