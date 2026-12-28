use std::collections::HashMap;

const HEAD: &str = "const PLAN = { free: 0, pro: 12.5 } as const;
const TABLE = { one: { w: 1 }, two: { w: 2 } };
const SEEN: { w: i64 } = TABLE.one;
const LESS: { one: { w: i64 } } = TABLE;
type Size = { w: i64; h: i64 };
";

fn says(src: &str) -> String {
    match tsw::compile(src) {
        Ok(_) => String::new(),
        Err(e) => format!("{}: {}", e.rule.unwrap_or("-"), e.msg),
    }
}

fn returns(ty: &str, value: &str) -> String {
    says(&format!(
        "{HEAD}export function f(): {ty} {{ return {value}; }}"
    ))
}

#[test]
fn the_lists_have_the_types_that_the_constant_has() {
    for (ty, value) in [
        ("(\"free\" | \"pro\")[]", "Object.keys(PLAN)"),
        ("string[]", "Object.keys(PLAN)"),
        ("number[]", "Object.values(PLAN)"),
        ("[\"free\" | \"pro\", number][]", "Object.entries(PLAN)"),
        ("i64", "Object.values(TABLE).length"),
        ("i64", "Object.values(TABLE.two).length"),
        ("i64[]", "Object.values(SEEN)"),
        ("boolean", "Object.values(PLAN).includes(12.5)"),
    ] {
        assert_eq!(returns(ty, value), "", "{ty}: {value}");
    }
    for (ty, value, got) in [
        (
            "string[]",
            "Object.values(PLAN)",
            "expected string[], got (0 | 12.5)[]",
        ),
        (
            "i64[]",
            "Object.keys(PLAN)",
            "expected i64[], got (\"free\" | \"pro\")[]",
        ),
    ] {
        let got = format!("type-mismatch: {got}");
        assert_eq!(returns(ty, value), got, "{ty}: {value}");
    }
}

#[test]
fn an_object_that_may_hold_more_than_its_type_says_is_refused() {
    let refused = |name: &str, ty: &str| {
        format!(
            "record-keys: `Object.{name}` takes a `Record` or a module constant, and this is {ty}: an object may hold more than its type says, so name the fields, or write it as a `Record`"
        )
    };
    let less = "Readonly<{ one: { w: i64 } }>";
    assert_eq!(
        returns("i64", "Object.keys(LESS).length"),
        refused("keys", less)
    );
    for (body, name, ty) in [
        (
            "f(s: Size): i64 { return Object.values(s).length; }",
            "values",
            "Size",
        ),
        (
            "f(PLAN: Size): i64 { return Object.keys(PLAN).length; }",
            "keys",
            "Size",
        ),
        (
            "f(): i64 { const s = { w: 1 }; return Object.entries(s).length; }",
            "entries",
            "{ w: i64 }",
        ),
        (
            "f(): i64 { return Object.values({ w: 1 }).length; }",
            "values",
            "{ w: i64 }",
        ),
    ] {
        let src = format!("{HEAD}export function {body}");
        assert_eq!(says(&src), refused(name, ty), "{body}");
    }
    let has = "export function f(s: { w: i64 }): boolean { return Object.hasOwn(s, \"w\"); }";
    assert!(
        says(has).contains("takes a `Record`, and this is "),
        "{}",
        says(has)
    );
}

#[test]
fn rows_written_in_two_ways_are_told_to_be_written_in_one() {
    let src = "const A = { x: { p: 2, q: \"b\" } } as const;
const B = { ...A, y: { p: 8, q: \"c\" } };
export function f(): i64 { return Object.values(B).length; }";
    assert_eq!(
        says(src),
        "key-of-object: this may be Readonly<{ p: 2; q: \"b\" }> or Readonly<{ p: i64; q: string }>, which are not told apart: read each field by its name, or write all of them in one way, with `as const` or without"
    );
}

#[test]
fn a_constant_of_another_file_is_listed_by_its_own_name() {
    let files = HashMap::from([
        (
            "main.ts",
            "import { PLAN as P } from \"./plans.ts\";\nimport * as plans from \"./plans.ts\";\nconst PLAN = 1;\nexport function f(): string { return `${Object.keys(P).join()}${Object.values(plans.PLAN).length}${PLAN}`; }",
        ),
        ("plans.ts", "export const PLAN = { free: 0, pro: 12 };"),
    ]);
    let read = |p: &str| files.get(p).map(|t| (*t).to_owned());
    if let Err(e) = tsw::compile_files("main.ts", &read) {
        panic!("{e}");
    }
}

#[test]
fn a_constant_uses_the_lists_of_those_above_it() {
    let src = |first: &str, second: &str| {
        format!("{first}\n{second}\nexport function f(): i64 {{ return ALL.length; }}")
    };
    let (plan, all) = ("const PLAN = { a: 1 };", "const ALL = Object.values(PLAN);");
    assert_eq!(says(&src(plan, all)), "", "below");
    assert_eq!(
        says(&src(all, plan)),
        "constants-above: `PLAN` is declared further down: a constant uses only what is declared above it, and functions written with `function`"
    );
}

#[test]
fn a_field_after_a_spread_has_the_type_of_its_own_value() {
    let src = |x: &str, ty: &str| {
        format!(
            "export function f(n: i64): {ty} {{ const a = {{ x: {{ p: n }}, l: [n] }}; const b = {{ ...a, x: {x} }}; return b.x.p; }}"
        )
    };
    for (x, ty) in [
        ("{ p: 2.5 }", "number"),
        ("{ p: \"s\" }", "string"),
        ("{ p: 2 }", "i64"),
    ] {
        assert_eq!(says(&src(x, ty)), "", "{x}");
    }
    assert_eq!(
        says(&src("{ p: 2.5 }", "i64")),
        "no-mixed-numbers: expected i64, got f64: a number does not become an i64 by itself, so convert it, `toI64(b.x.p)`, which drops the part after the point"
    );
}
