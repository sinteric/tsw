const SHAPE: &str = "interface Shape { area(): f64; grow(by: i64): void }
class Sq { side: f64 = 1; area(): f64 { return this.side; } grow(by: i64): void { this.side += by; } }
";

fn told(rest: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{SHAPE}{rest}")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}: {}", e.line, e.col, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn in_run(body: &str) -> String {
    format!("export function run(): f64 {{ const s: Shape = new Sq(); {body} }}")
}

#[test]
fn a_class_that_does_not_fit_is_told_why() {
    let cases = [
        ("area(): f64 { return 1; }", "it has no method `grow`"),
        (
            "area(): string { return \"a\"; } grow() {}",
            "it needs `area(): f64` and has `area(): string`",
        ),
        (
            "area: f64 = 1.5; grow() {}",
            "it needs `area(): f64`, and `area` is a field of A: write it as a method",
        ),
        (
            "private area(): f64 { return 1; } grow() {}",
            "`area` is private to A",
        ),
        (
            "get area(): f64 { return 1; } grow() {}",
            "it needs `area(): f64`, and `area` is a getter of A: write it as a method",
        ),
        (
            "area(): f64 { return 1; } grow(by: i64, twice: boolean): void {}",
            "it needs `grow(i64): void` and has `grow(i64, boolean): void`",
        ),
    ];
    for (members, why) in cases {
        let class = format!("class A implements Shape {{ {members} }}");
        let want = format!("3:20 implements-fits: A does not fit Shape ({why})");
        assert_eq!(told(&class), [want], "{members}");
    }
}

#[test]
fn a_class_implements_object_types() {
    assert_eq!(
        told("class A implements i64 {} class B implements Sq {}"),
        [
            "3:20 implements-fits: a class implements an object type, and i64 is not one",
            "3:46 implements-fits: a class implements an object type, and Sq is not one",
        ]
    );
    let both = "interface Named { readonly name: string }
class A implements Shape, Named { name: string = \"a\"; area() { return 1.5; } grow() {} }";
    assert!(told(both).is_empty());
    let later = "class A implements Shape { area(): f64 { return twice(this); } grow() {} }
function twice(s: Shape): f64 { return s.area() * 2; }";
    assert!(told(later).is_empty());
    let circle = later.replacen("area(): f64", "area()", 1);
    let all = told(&circle);
    assert!(
        matches!(&all[..], [one] if one.starts_with("3:32 write-types: ")),
        "{all:?}"
    );
}

#[test]
fn a_method_of_a_type_is_only_called() {
    let cases = [
        ("const g = s.area; return 1;", "no-detached-method"),
        ("const { area } = s; return 1;", "no-detached-method"),
        ("s.area = () => 2; return 1;", "readonly-field-set-once"),
        ("const t = { ...s }; return 1;", "object-spread"),
        ("const { ...t } = s; return 1;", "object-spread"),
        ("return s.area(1);", "argument-count"),
        ("return s.size();", "known-method"),
        ("return JSON.stringify(s).length;", "json-types"),
        (
            "const r: Readonly<Shape> = { area: () => 1, grow() {} }; r.grow(1); return 1;",
            "readonly-no-change",
        ),
        (
            "const f: { area: () => f64 } = new Sq(); return f.area();",
            "type-mismatch",
        ),
    ];
    for (body, rule) in cases {
        let all = told(&in_run(body));
        assert!(
            matches!(&all[..], [one] if one.contains(&format!(" {rule}: "))),
            "{body}: {all:?}"
        );
    }
    assert_eq!(
        told("export function f(s: Shape): f64 { return s.area(); }"),
        [
            "3:19 stays-in-program: an object type with a method stays in the program: give the host a type with a function field, `name: () => T`"
        ]
    );
}

#[test]
fn the_methods_a_type_may_have() {
    let cases = [
        ("m?(): i64", "plain-fields"),
        ("get m(): i64", "plain-fields"),
        ("m<T>(a: T): i64", "no-generic-methods"),
        ("m(...a: i64[]): i64", "known-type-form"),
        ("m()", "write-types"),
        ("m(): i64; m(a: i64): i64", "one-definition"),
    ];
    for (member, rule) in cases {
        let all = told(&format!("interface A {{ {member} }}"));
        assert!(
            matches!(&all[..], [one] if one.contains(&format!(" {rule}: "))),
            "{member}: {all:?}"
        );
    }
}

#[test]
fn a_method_of_an_object_has_no_this() {
    let own = in_run("const o = { n: 1.5, m() { return this.n; } }; return o.m();");
    assert_eq!(
        told(&own),
        [
            "3:90 object-methods: a method written in an object has no `this`: use the names around it, or write a class"
        ]
    );
    let inner = in_run("const o = { m() { const f = () => this.n; return f(); } }; return o.m();");
    assert!(told(&inner)[0].contains("object-methods"));
}

#[test]
fn an_async_method_of_an_object_is_fixed_in_place() {
    let src = "interface Source { next(): Promise<i64> }
export async function run(): Promise<i64> {
  const s: Source = { next() { return 1; } };
  const a = await s.next();
  return a;
}";
    let e = tsw::compile(src).err().expect("next is not async");
    assert_eq!(e.rule, Some("async-matches-type"));
    let fixed = e.fix.expect("it has a fix").apply(src).expect("it applies");
    assert!(fixed.contains("{ async next() { return 1; } }"));
    tsw::compile(&fixed).expect("the fix compiles");
}

#[test]
fn instanceof_asks_what_can_be() {
    let cases = [
        (
            "return s instanceof Other ? 1 : 2;",
            "this is never true: Other does not fit Shape (it has no method `area`)",
        ),
        (
            "const n = 3; return n instanceof Sq ? 1 : 2;",
            "`instanceof` asks which class an object was made from, and this is i64",
        ),
        (
            "return s instanceof Held ? 1 : 2;",
            "the right side of `instanceof` is the name of a class that has no type parameters",
        ),
        (
            "const q = new Sq(); return q instanceof Other ? 1 : 2;",
            "this is never true: Sq is not made from Other, nor the other way round",
        ),
    ];
    for (body, why) in cases {
        let classes = "class Other { n: i64 = 1; } class Held<T> { all: T[] = []; }";
        let all = told(&format!("{classes}\n{}", in_run(body)));
        assert!(
            matches!(&all[..], [one] if one.ends_with(&format!("instanceof-classes: {why}"))),
            "{body}: {all:?}"
        );
    }
    let after = in_run("if (s instanceof Sq) return s.side; return s.side;");
    let all = told(&after);
    assert!(
        matches!(&all[..], [one] if one.ends_with("known-field: Shape has no field `side`")),
        "{all:?}"
    );
}

fn marked(src: &str) -> bool {
    let out = tsw::compile(src).expect(src);
    out.sites.iter().any(|s| s.kind == tsw::TrapKind::Changes)
}

#[test]
fn a_callback_leaves_when_one_method_of_that_name_keeps_it() {
    let sums = "interface Rows { each(f: (n: i64) => void): void }
class List implements Rows { each(f: (n: i64) => void): void { f(1); f(2); } }
export function run(): i64 {
  const all: Rows[] = [new List(), { each(f) { f(3); } }];
  let sum = 0;
  for (const r of all) r.each((n) => { sum += n; });
  return sum;
}";
    assert!(told(sums).is_empty());
    let stays = marked(sums);
    assert!(!stays, "it only runs during the call");
    let keeps = format!(
        "{sums}
class Kept {{ f: ((n: i64) => void) | null = null; each(f: (n: i64) => void): void {{ this.f = f; }} }}"
    );
    assert!(marked(&keeps));
    let field = format!("{sums}\ntype Other = {{ each: (f: (n: i64) => void) => void }};");
    assert!(marked(&field));
    let given = format!(
        "{sums}
declare function later(f: (n: i64) => void): void;
class Kept {{ each(f: (n: i64) => void): void {{ later(f); }} }}"
    );
    assert!(marked(&given));
    let host = "declare class Rows { each(f: (n: i64) => void): void; }
declare function rows(): Rows;
export function run(): i64 { let sum = 0; rows().each((n) => { sum += n; }); return sum; }";
    assert!(told(host)[0].contains(" capture-const: `sum` changes, and a function that the host"));
}

#[test]
fn a_program_checked_again_keeps_its_calls() {
    let src = "interface Shape { area(): f64 }
class Sq implements Shape { side: f64 = 1.5; area() { return this.side; } }
export function run(): string {
  const all: Shape[] = [new Sq(), { area: () => 2 }];
  const total = (xs: Shape[]) => xs.reduce((sum, s) => sum + s.area(), 0);
  let n = 0;
  n += total(all);
  return `${n}`;
}";
    tsw::compile(src).expect("the numbers become `number`");
}
