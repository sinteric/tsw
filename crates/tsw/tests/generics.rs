fn told(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}: {}", e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn size(src: &str) -> usize {
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{src}\n{e:?}"));
    out.wasm.len()
}

#[test]
fn a_generic_that_nothing_uses_is_checked_for_every_type() {
    for (src, says) in [
        (
            "function f<T>(x: T): string { return x.name; }",
            "type-constraints: `T` may be any type, so it may be one that has no `name`: say what it needs, `<T extends { name: ... }>`",
        ),
        (
            "function f<T>(x: T): T { return x + 1; }",
            "type-constraints: `T` may be any type, so it may be one that is no number: say what it needs, `<T extends number>`",
        ),
        (
            "class Box<T> { v: T; constructor(v: T) { this.v = v; } size(): i64 { return this.v.length; } }",
            "type-constraints: `T` may be any type, so it may be one that has no `length`: say what it needs, `<T extends { length: ... }>`",
        ),
        (
            "function f<T extends { id: i64 }>(x: T): T { return { id: 1 }; }",
            "type-mismatch: expected T, got { id: i64 }",
        ),
        (
            "function f<T extends { id: i64 }>(x: T): i64 { return x.name; }",
            "known-field: { id: i64 } has no field `name`",
        ),
        (
            "function f<T>(x: T): T { const y: T = 0; return y; }",
            "type-mismatch: expected T, got i64",
        ),
        (
            "function f<T extends { n: i64 }>(patch: Partial<T>): i64 { return patch.n; }",
            "index-is-nullable: expected i64, got i64 | undefined (check `!= null` first, or use `??`)",
        ),
        (
            "function f<T, K extends string>(x: T, k: K): T[K] { return x[k]; }",
            "keys-of-a-type: K is not a key of T: write a field, `T[\"name\"]`, or `T[number]` for what a list holds",
        ),
        (
            "function f<T extends U, U extends T>(x: T): i64 { return 1; }",
            "type-constraints: `T` extends itself, which says nothing: write what it needs, or `<T>`",
        ),
    ] {
        assert_eq!(told(src).first().map(String::as_str), Some(says), "{src}");
    }
}

#[test]
fn a_type_argument_that_does_not_keep_the_constraint_is_refused_where_it_is_given() {
    for (head, line, says) in [
        (
            "type Same<T extends string> = { v: T };",
            "const s: Same<i64> = { v: 1 };",
            "outside-constraint: `T` of `Same` extends string, and i64 is not one",
        ),
        (
            "class Repo<T extends { id: i64 }> { all: T[] = []; }",
            "const r = new Repo<string>();",
            "outside-constraint: `T` of `Repo` extends { id: i64 }, and string is not one",
        ),
        (
            "function pick<T, K extends keyof T>(x: T, k: K): T[K] { return x[k]; }",
            "const n = pick({ id: 1, name: \"a\" }, \"nam\");",
            "outside-constraint: `K` of `pick` extends \"id\" | \"name\", and \"nam\" is not one",
        ),
        (
            "function f<T extends { n: i64 }>(x: T): void { x.n = 1; }",
            "const c: { readonly n: i64 } = { n: 1 };\nf(c);",
            "outside-constraint: `T` of `f` extends { n: i64 }, and { readonly n: i64 } is not one",
        ),
        (
            "function f<T extends i64 = string>(x: T): T { return x; }",
            "",
            "outside-constraint: `T` extends i64, and string is not one",
        ),
        (
            "type Two<A = i64, B> = { a: A; b: B };",
            "",
            "type-argument-count: `B` comes after a type parameter with a default: give it one too, or write it first",
        ),
        (
            "type Box<T, L = i64> = { v: T; l: L };",
            "const b: Box<i64, i64, i64> = { v: 1, l: 1 };",
            "type-argument-count: `Box` takes 1 to 2 type argument(s), got 3",
        ),
        (
            "type Box<T, L = i64> = { v: T; l: L };",
            "const b: Box = { v: 1, l: 1 };",
            "generic-needs-arguments: `Box` is generic: write its type arguments, `Box<...>`",
        ),
    ] {
        let src = format!("{head}\nexport function run(): void {{\n{line}\n}}");
        assert_eq!(told(&src).first().map(String::as_str), Some(says), "{src}");
    }
}

#[test]
fn a_use_that_its_body_cannot_take_names_the_use() {
    let src = "function label<T>(x: T): string { return `${x}`; }
export function run(): string { return label(1) + label([1]); }";
    let all = told(src);
    let [one] = all.as_slice() else {
        panic!("{all:?}");
    };
    let start = "template-scalars: in `label<i64[]>` called at 2:51: ";
    assert!(one.starts_with(start), "{one}");
}

#[test]
fn a_fault_in_a_used_generic_is_told_once() {
    let src = "function f<T>(x: T): string { return x.name; }
export function run(): string { return f({ name: \"a\" }) + f({ name: \"b\", n: 1 }) + f(1); }";
    assert_eq!(told(src).len(), 1, "{:?}", told(src));
}

#[test]
fn the_check_for_every_type_leaves_nothing_in_the_module() {
    let run = "export function run(n: i64): i64 { return n + 1; }";
    let unused = "function f<T extends { n: i64 }>(xs: T[]): T[] {
  return xs.filter((x) => x.n > 1).map((x) => ({ ...x, n: 2 }));
}
class Store<T, K extends keyof T> {
  all: T[] = [];
  key: K;
  constructor(key: K) { this.key = key; }
  put(x: T): void { this.all.push(x); }
}
";
    assert_eq!(size(&format!("{run}\n{unused}")), size(run));
}

#[test]
fn what_is_never_true_for_one_type_argument_is_left_out() {
    let told = |rest: &str| {
        format!(
            "function told<T>(x: T): i64 {{
  if (typeof x === \"string\") {{ return x.length; }}
{rest}
  return 0;
}}
export function run(n: i64): i64 {{ return told(n); }}"
        )
    };
    let more = "  if (Array.isArray(x)) { return 7; }
  if (typeof x === \"boolean\") { return 9; }";
    let (one, all) = (size(&told("")), size(&told(more)));
    assert!(all < one + 40, "{one} {all}");
}
