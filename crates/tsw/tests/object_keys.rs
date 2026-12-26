const HEAD: &str = "type Size = \"s\" | \"m\";
type P = { x: i64; y: i64; name: string; due?: i64; readonly kept: i64 };
type Shape = { kind: \"dot\"; x: i64 } | { kind: \"line\"; to: i64 };
class Box {
  n: i64 = 1;
  readonly r: i64 = 3;
  #h: i64 = 2;
  private p: i64 = 4;
  m(): i64 { return this.#h + this.p; }
  get half(): i64 { return idiv(this.n, 2); }
  set v(x: i64) { this.n = x; }
}
const PX = { s: 1, m: 2 };
const STEPS = [1, 2, 3];
";

fn told(rest: &str) -> Vec<String> {
    let src = format!(
        "{HEAD}export function run(n: i64, text: string, p: P, size: Size, any: Shape, np: P | null): void {{
const box = new Box();
const xy = n > 1 ? \"x\" : \"y\";
{rest}
}}"
    );
    let Err(e) = tsw::compile(&src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}: {}", e.rule.unwrap_or("-"), e.msg))
        .collect()
}

#[test]
fn a_key_that_may_name_no_field_is_refused() {
    for (line, says) in [
        (
            "const a = p[text];",
            "key-of-object: a key of type string may name no field of P: give it the type `keyof P`, or keep the values in a `Record` or a `Map`",
        ),
        (
            "const a = PX[text];",
            "key-of-object: a key of type string may name no field of Readonly<{ s: i64; m: i64 }>: give it the type `Size`, or keep the values in a `Record` or a `Map`",
        ),
        (
            "p[text] = 1;",
            "key-of-object: a key of type string may name no field of P: give it the type `keyof P`, or keep the values in a `Record` or a `Map`",
        ),
        (
            "for (const k of [\"x\", \"y\"]) p[k] = 0;",
            "key-of-object: a key of type string may name no field of P: give it the type `keyof P`, or keep the values in a `Record` or a `Map`",
        ),
        (
            "const a = p[n];",
            "key-of-object: a key of type i64 may name no field of P: give it the type `keyof P`, or keep the values in a `Record` or a `Map`",
        ),
        ("const a = p[\"z\"];", "known-field: P has no field `z`"),
        (
            "const a = any[n > 1 ? \"x\" : \"to\"];",
            "known-literal: \"x\" is not one of \"kind\": \"kind\"",
        ),
        (
            "const a = any[\"x\"];",
            "check-kind-first: only some members of Shape have `x`: test `.kind` first",
        ),
        (
            "const a = np[xy];",
            "index-is-nullable: P | null may be null: check `!== null` first",
        ),
        (
            "const a = box[\"p\"];",
            "private-stays-inside: `p` is private to Box",
        ),
        (
            "const a = box[\"m\"];",
            "no-detached-method: methods cannot be taken as values: call it, `x.m(...)`; there are no detached methods or closures",
        ),
    ] {
        assert_eq!(told(line), [says], "{line}");
    }
}

#[test]
fn a_set_by_key_follows_the_rules_of_each_field() {
    for (line, says) in [
        ("p[xy] = \"a\";", "type-mismatch: expected i64, got string"),
        (
            "p[n > 1 ? \"x\" : \"name\"] = 1;",
            "key-of-object: `name` holds string, and another field that this may set holds i64: set each field by its name",
        ),
        (
            "p[n > 1 ? \"x\" : \"kept\"] = 1;",
            "readonly-field-set-once: `kept` is a readonly field of P: it is set when the object is made; make a new object, `{ ...p, kept: ... }`",
        ),
        (
            "PX[size] = 3;",
            "constants-do-not-change: `PX` is a module constant, which does not change: copy it into a local, `const px = { ...PX };`, and change the copy",
        ),
        (
            "box[n > 1 ? \"n\" : \"half\"] = 1;",
            "key-of-object: `half` is a getter or a setter: set it by its name, `.half = ...`",
        ),
        (
            "box[\"r\"] = 1;",
            "readonly-set-once: `r` is readonly: it is set only in the constructor",
        ),
        (
            "const u: { a: i64 | null; b: i64 | null } = { a: 1, b: null }; const k = n > 1 ? \"a\" : \"b\"; if (u.a !== null) { u[k] = null; const z = u.a + 1; }",
            "index-is-nullable: i64 | null may be null: check `!== null` first, or use `??`",
        ),
    ] {
        assert_eq!(told(line), [says], "{line}");
    }
}

#[test]
fn a_map_and_a_set_say_how_to_use_a_key() {
    let map = "Map<string, i64>";
    let get = "`.get(key)` finds a value and `.set(key, value)` puts one in";
    for (line, says) in [
        ("m[text] = 1;", format!("index-arrays: cannot index {map}: {get}")),
        ("const a = m[text];", format!("index-arrays: cannot index {map}: {get}")),
        ("m[\"a\"] = 1;", format!("known-field: {map} has no field `a`: {get}")),
        ("const a = m.a;", format!("known-field: {map} has no field `a`: {get}")),
        (
            "const a = new Set<i64>()[0];",
            "index-arrays: cannot index Set<i64>: `.has(value)` says whether it holds one, and `[...set]` is a list of them".to_owned(),
        ),
    ] {
        let line = format!("const m = new Map<string, i64>(); {line}");
        assert_eq!(told(&line), [says], "{line}");
    }
}

#[test]
fn keys_that_name_fields_are_taken() {
    for line in [
        "const a: i64 = p[xy] + p[\"y\"] + PX[size];",
        "const a: string | i64 = p[n > 1 ? \"x\" : \"name\"];",
        "const a: i64 = np?.[xy] ?? 0;",
        "const a: \"dot\" | \"line\" = any[\"kind\"];",
        "const a: i64 = p[n > 1 ? \"x\" : \"due\"] ?? 4;",
        "p[xy] += 1; p[xy]++; box[\"n\"] = 2; box[\"v\"] = 3;",
        "const a: i64 = box[n > 1 ? \"n\" : \"half\"];",
        "const k: keyof P = \"x\"; const a: i64 = p[k];",
    ] {
        assert_eq!(told(line), [""; 0], "{line}");
    }
}

#[test]
fn a_constant_reads_another_by_place_and_by_key() {
    let src = "const PX = { s: 1, m: { w: 7 } };
const STEPS = [1, 2, 3];
const A = PX[\"s\"];
const B = STEPS[1] ?? 0;
const C = STEPS[5] ?? 9;
const D = PX[\"m\"][\"w\"];
export function run(): i64 { return A * 1000 + B * 100 + C * 10 + D; }";
    tsw::compile(src).unwrap_or_else(|e| panic!("{e}"));
}
