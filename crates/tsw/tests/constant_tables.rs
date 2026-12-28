const HEAD: &str = "const PLANS = {
  free: { price: 0, seats: 1, tag: \"a\" },
  pro: { price: 9.5, seats: 5, tag: \"b\" },
} as const;
const SMALL = { p: 1, q: \"a\" } as const;
const LARGE = { q: \"b\", p: 2.5 } as const;
type Plan = keyof typeof PLANS;
";

fn told(rest: &str) -> Vec<String> {
    let src = format!("{HEAD}export function run(n: i64, plan: Plan): void {{\n{rest}\n}}");
    let Err(e) = tsw::compile(&src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}: {}", e.rule.unwrap_or("-"), e.msg))
        .collect()
}

#[test]
fn rows_with_whole_numbers_and_fractions_have_one_type() {
    for line in [
        "const a: number = PLANS[plan].price;",
        "const a: \"a\" | \"b\" = PLANS[plan].tag;",
        "const a: number = (n > 1 ? SMALL : LARGE).p;",
        "const one = n > 1 ? SMALL : null; const a: number = (one ?? LARGE).p;",
        "for (const r of [LARGE, SMALL]) { const a: number = r.p; }",
        "for (const r of [SMALL, LARGE, { p: 7, q: \"a\" } as const]) { const a: number = r.p; }",
        "const at = { x: { v: 1 }, y: { v: 0.5 } }; const k = n > 1 ? \"x\" : \"y\"; at[k].v = 0.25;",
        "const both = { a: SMALL, b: LARGE }; const a: number = both[n > 1 ? \"a\" : \"b\"].p;",
    ] {
        assert_eq!(told(line), [""; 0], "{line}");
    }
}

#[test]
fn a_table_keeps_the_type_that_is_written() {
    let src = "type T = { a: { p: i64 }; b: { p: number } };
const t: T = { a: { p: 1 }, b: { p: 2.5 } };
export function run(k: \"a\" | \"b\"): number { return t[k].p; }";
    let Err(e) = tsw::compile(src) else {
        panic!("two types met");
    };
    assert_eq!(
        (e.rule, e.line, e.col),
        (Some("key-of-object"), 3, 52),
        "{e}"
    );
}

#[test]
fn what_no_row_can_be_is_refused() {
    for (line, says) in [
        (
            "PLANS[plan].price = 3;",
            "constants-do-not-change: `PLANS[plan]` is part of the module constant `PLANS`, which does not change: copy it into a local, `const copy = { ...PLANS[plan] };`, and change the copy",
        ),
        (
            "const a: i64 = PLANS[plan].price;",
            "no-mixed-numbers: expected i64, got f64: a number does not become an i64 by itself, so convert it, `toI64(PLANS[plan].price)`, which drops the part after the point",
        ),
        (
            "const a = PLANS[plan].cost;",
            "known-field: Readonly<{ price: 0 | 9.5; seats: 1 | 5; tag: \"a\" | \"b\" }> has no field `cost`",
        ),
        (
            "let a = PLANS[plan].price; a = 4;",
            "known-literal: this variable holds only 0 or 9.5, because it starts from a value known to be that: write its type where it is declared, `let x: f64 = ...`",
        ),
        (
            "const a = n > 1 ? SMALL : { p: \"x\", q: \"a\" } as const;",
            "type-mismatch: expected Readonly<{ p: 1; q: \"a\" }>, got Readonly<{ p: \"x\"; q: \"a\" }> (`p` is i64 there and \"x\" here)",
        ),
    ] {
        assert_eq!(told(line), [says], "{line}");
    }
}
