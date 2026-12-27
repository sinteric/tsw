struct Case {
    code: &'static str,
    rule: &'static str,
    says: &'static str,
    fixed: Option<&'static str>,
}

const fn refused(code: &'static str, rule: &'static str, says: &'static str) -> Case {
    Case {
        code,
        rule,
        says,
        fixed: None,
    }
}

const fn fixed(
    code: &'static str,
    rule: &'static str,
    says: &'static str,
    to: &'static str,
) -> Case {
    Case {
        code,
        rule,
        says,
        fixed: Some(to),
    }
}

const TYPES: &str = "type P = { n: i64; q: P | null; due?: string; max?: i64 };
type W = { k: \"a\" | \"b\" };
type Q = { n: i64 };
declare function loadNum(n: i64): Promise<i64>;
class A {
  n: i64 = 1;
  async load(): Promise<i64> {
    const v = await loadNum(this.n);
    return v;
  }
}
";

fn check(cases: &[Case]) {
    for c in cases {
        let src = format!("{TYPES}{}\n", c.code);
        let Err(e) = tsw::compile(&src) else {
            panic!("compiles: {}", c.code);
        };
        assert_eq!(e.rule, Some(c.rule), "{}: {e}", c.code);
        assert!(e.msg.contains(c.says), "{}: {e}", c.code);
        let Some(want) = c.fixed else {
            assert!(e.fix.is_none(), "{}: {e}", c.code);
            continue;
        };
        let fix = e.fix.unwrap_or_else(|| panic!("no fix: {}", c.code));
        let got = fix.apply(&src).expect("the fix applies");
        assert_eq!(got, format!("{TYPES}{want}\n"), "{}", c.code);
        if let Err(e) = tsw::compile(&got) {
            panic!("the fix does not compile: {want}: {e}");
        }
    }
}

#[test]
fn a_missing_value_is_not_tested_as_null() {
    check(&[
        fixed(
            "function f(p: P): boolean { return p.q?.n !== null; }",
            "missing-is-not-null",
            "write `!= null`, which finds both",
            "function f(p: P): boolean { return p.q?.n != null; }",
        ),
        fixed(
            "function f(p: P): boolean { return null === p.due; }",
            "missing-is-not-null",
            "write `== null`, which finds both",
            "function f(p: P): boolean { return null == p.due; }",
        ),
        fixed(
            "function f(p: P): boolean { return p.due === undefined; }",
            "no-undefined",
            "`== null` finds a value that is missing",
            "function f(p: P): boolean { return p.due == null; }",
        ),
        fixed(
            "function f(p: P): boolean { return undefined !== p.q?.n; }",
            "no-undefined",
            "`!= null` finds a value that is missing",
            "function f(p: P): boolean { return null != p.q?.n; }",
        ),
        refused(
            "function f(p: P): i64 { switch (p.max) { case null: return 1; default: return 2; } }",
            "missing-is-not-null",
            "leave it to `default`",
        ),
        fixed(
            "function f(p: W | null): i64 { switch (p?.k) { case \"a\": case \"b\": return 1; case undefined: return 2; } }",
            "no-undefined",
            "leave a missing one to `default`",
            "function f(p: W | null): i64 { switch (p?.k) { case \"a\": case \"b\": return 1; default: return 2; } }",
        ),
        refused(
            "function f(p: W | null): i64 { switch (p?.k) { case \"a\": return 1; case undefined: return 2; } return 3; }",
            "no-undefined",
            "name the other values",
        ),
        refused(
            "function f(p: W | null): i64 { switch (p?.k) { case undefined: return 2; case \"a\": case \"b\": return 1; } }",
            "no-undefined",
            "name the other values",
        ),
        refused(
            "function f(p: P): boolean { return p.q?.q === p.q; }",
            "comparable-values",
            "give each side a value with `??` first",
        ),
    ]);
}

#[test]
fn a_missing_value_and_null_do_not_mix() {
    check(&[
        fixed(
            "function f(p: P): string | null { return p.due; }",
            "missing-is-not-null",
            "so write `p.due ?? null`",
            "function f(p: P): string | null { return (p.due ?? null); }",
        ),
        refused(
            "function f(p: P): void { p.due = null; }",
            "missing-is-not-null",
            "leave it out, or write its type with `| null`",
        ),
        refused(
            "function f(p: P): void { p.due = undefined; }",
            "no-undefined",
            "leave the value out",
        ),
        refused(
            "function f(p: P): void { delete p.due; }",
            "known-operator",
            "set it to `null`",
        ),
        refused(
            "function g(n?: i64): i64 { return n ?? 1; } export function f(): i64 { return g(null); }",
            "missing-is-not-null",
            "leave it out",
        ),
        refused(
            "type R = { a?: string | null };",
            "one-missing-value",
            "`a?: T`, or `a: T | null`",
        ),
        refused(
            "declare class Cell<T> { get(): T; } declare function cell<T>(v: T): Cell<T>; export function f(n: i64): void { const p: P = { n, q: null }; const c = cell(p.due); }",
            "missing-is-not-null",
            "`cell<string | undefined>` belongs to the host",
        ),
    ]);
}

#[test]
fn a_question_mark_stands_only_where_it_does_something() {
    check(&[
        fixed(
            "function f(p: P): i64 { return p?.n; }",
            "never-null",
            "write it without the `?`",
            "function f(p: P): i64 { return p.n; }",
        ),
        fixed(
            "function g(n: i64): i64 { return n; } function f(p: P): i64 { return g?.(p.n); }",
            "never-null",
            "`g` is never null",
            "function g(n: i64): i64 { return n; } function f(p: P): i64 { return g(p.n); }",
        ),
        refused(
            "export async function f(n: i64): Promise<i64> { const a: A | null = n > 0 ? new A() : null; const v = await a?.load(); return v ?? 0; }",
            "await-async-only",
            "test the value with `if` first",
        ),
        refused(
            "function f(p: P): string { return `${p.due}`; }",
            "template-not-null",
            "only what is there can be written",
        ),
    ]);
}

#[test]
fn an_object_has_room_for_what_may_be_left_out() {
    check(&[
        refused(
            "function g(p: P): i64 { return p.n; } function f(q: { n: i64; q: P | null }): i64 { return g(q); }",
            "type-mismatch",
            "copy it, `{ ...x }`",
        ),
        refused(
            "type R = { due: string }; function f(p: P): R { return { ...p }; }",
            "every-field",
            "the spread may leave `due` out",
        ),
        refused(
            "type R = { due?: string }; function f(p: { n: i64 }): R { return { ...p }; }",
            "object-spread",
            "nothing copied here is a field of R, which has `due`",
        ),
        refused(
            "function f({ q = null }: P): void {}",
            "destructure-names",
            "may also be `null`",
        ),
        refused(
            "function f({ n = 1 }: Q): i64 { return n; }",
            "destructure-names",
            "the default is never used",
        ),
    ]);
}

#[test]
fn an_assignment_with_a_test_can_do_something() {
    check(&[
        refused(
            "function f(q: Q): void { q.n ??= 1; }",
            "never-null",
            "i64 is never null, so `??=` never sets it",
        ),
        refused(
            "export function f(n: i64): void { let q: Q = { n }; q ||= { n: 1 }; }",
            "never-null",
            "Q is never null, so this test is always true",
        ),
        refused(
            "function f(p: P): void { p.max ??= null; }",
            "missing-is-not-null",
            "leave it out",
        ),
        refused(
            "async function f(q: Q): Promise<void> { q.n += await loadNum(1); }",
            "wait-before-change",
            "a change made to it while this waits is lost",
        ),
        refused(
            "function f(xs: Q[]): Q[] { return xs.filter((x) => x); }",
            "never-null",
            "Q is never null, so this test is always true",
        ),
    ]);
}

#[test]
fn a_condition_does_not_take_zero_as_missing() {
    let rule = "zero-is-not-missing";
    check(&[
        fixed(
            "export function f(n: i64 | null): i64 { return n ? n : 1; }",
            rule,
            "write `n !== null`, or `(n ?? 0) !== 0` if you mean that",
            "export function f(n: i64 | null): i64 { return n !== null ? n : 1; }",
        ),
        fixed(
            "function f(p: P): i64 { if (!p.due) { return 1; } return p.due.length; }",
            rule,
            "write `p.due == null`",
            "function f(p: P): i64 { if (p.due == null) { return 1; } return p.due.length; }",
        ),
        fixed(
            "export function f(s: string | null): boolean { return !!s; }",
            rule,
            "write `s === null`",
            "export function f(s: string | null): boolean { return !(s === null); }",
        ),
        fixed(
            "export function f(xs: i64[] | null): boolean { return !xs?.length; }",
            rule,
            "write `(xs?.length ?? 0) === 0`",
            "export function f(xs: i64[] | null): boolean { return (xs?.length ?? 0) === 0; }",
        ),
        fixed(
            "export function f(s: string | null, n: i64): string { return s || (n > 1 && n < 5 ? \"a\" : \"b\"); }",
            rule,
            "and `||` would replace empty text too",
            "export function f(s: string | null, n: i64): string { return (s ?? (n > 1 && n < 5 ? \"a\" : \"b\")); }",
        ),
        fixed(
            "export function f(a: string | null, b: string): string { return a || b || \"none\"; }",
            rule,
            "write `a ?? b`",
            "export function f(a: string | null, b: string): string { return (a ?? b) || \"none\"; }",
        ),
        fixed(
            "export function f(n: i64 | null): i64 | null { let k = n; k ||= 3; return k; }",
            rule,
            "write `k ??= 3`",
            "export function f(n: i64 | null): i64 | null { let k = n; k ??= 3; return k; }",
        ),
        fixed(
            "export function f(n: i64 | null): i64 | null { let k = n; k &&= 3; return k; }",
            rule,
            "write `if (k !== null) k = 3`",
            "export function f(n: i64 | null): i64 | null { let k = n; if (k !== null) k = 3; return k; }",
        ),
        fixed(
            "export function f(s: \"a\" | \"\" | null): i64 { return s ? 1 : 0; }",
            rule,
            "an empty value",
            "export function f(s: \"a\" | \"\" | null): i64 { return s !== null ? 1 : 0; }",
        ),
    ]);
}

#[test]
fn a_condition_takes_what_is_never_empty_as_it_is() {
    for code in [
        "export function f(s: \"a\" | \"b\" | null): i64 { return s ? 1 : 0; }",
        "export function f(b: boolean | null): i64 { return b ? 1 : 0; }",
        "function f(p: P): i64 { return p.q ? p.q.n : 0; }",
        "export function f(s: string, n: i64): string { return n ? s || \"none\" : \"zero\"; }",
        "export function f(n: i64 | null): i64 { return n !== null && n ? n : 1; }",
    ] {
        let r = tsw::compile(&format!("{TYPES}{code}\n"));
        assert!(r.is_ok(), "{code}: {:?}", r.err().map(|e| e.msg));
    }
}

#[test]
fn a_test_of_a_constant_holds_as_for_a_local_one() {
    let head = "const TITLE: string | null = \"a\"; const LEVEL: 1 | 2 | 3 = 1;";
    let rules = |body: &str| -> Vec<String> {
        let src = format!("{head} export function run(): i64 {{ {body} }}");
        let Err(e) = tsw::compile(&src) else {
            return vec![];
        };
        e.all().map(|e| e.rule.unwrap_or("-").to_owned()).collect()
    };
    for (body, want) in [
        ("return TITLE === null ? 0 : TITLE.length;", None),
        (
            "if (TITLE === null) { return 0; } const f = () => TITLE.length; return f();",
            None,
        ),
        (
            "if (TITLE === null) { return 0; } function f(): i64 { return TITLE.length; } return f();",
            Some("index-is-nullable"),
        ),
        (
            "if (TITLE !== null) { return 0; } return TITLE.length;",
            Some("known-field"),
        ),
        (
            "if (LEVEL === 1) { return 0; } return LEVEL === 1 ? 2 : 3;",
            Some("known-literal"),
        ),
        (
            "const TITLE: string | null = null; return TITLE === null ? 0 : 1;",
            None,
        ),
    ] {
        let want: Vec<&str> = want.into_iter().collect();
        assert_eq!(rules(body), want, "{body}");
    }
}

#[test]
fn undefined_is_written_as_null() {
    check(&[
        fixed(
            "function f(n: i64): string | undefined { return n > 0 ? \"a\" : null; }",
            "no-undefined",
            "use `T | null`",
            "function f(n: i64): string | null { return n > 0 ? \"a\" : null; }",
        ),
        fixed(
            "function f(n: i64): undefined | string | null { return null; }",
            "no-undefined",
            "use `T | null`",
            "function f(n: i64): string | null { return null; }",
        ),
        fixed(
            "function f(n: i64): string | null | undefined { return null; }",
            "no-undefined",
            "use `T | null`",
            "function f(n: i64): string | null { return null; }",
        ),
        fixed(
            "function f(n: i64): string | null { return undefined; }",
            "no-undefined",
            "use `null`",
            "function f(n: i64): string | null { return null; }",
        ),
        fixed(
            "class Box { #word: string | null; get(): string | null { return this.#word; } }",
            "field-needs-value",
            "is never set",
            "class Box { #word: string | null = null; get(): string | null { return this.#word; } }",
        ),
        refused(
            "class Box { word: string; } function f(b: Box): string { return b.word; }",
            "field-needs-value",
            "is never set",
        ),
    ]);
}

#[test]
fn a_place_in_a_list_says_how_to_read_what_is_always_there() {
    let hint = "or `xs[n]!` when it is always there";
    let cases = [
        "function f(xs: string[], n: i64): string { return xs[n]; }",
        "function f(xs: { a: i64 }[], n: i64): i64 { return xs[n].a; }",
        "function f(xs: string[], n: i64): string { return xs[n].trim(); }",
        "function f(xs: string[], n: i64): i64 { return xs[n].length; }",
        "function f(xs: i64[][], n: i64): i64 { return xs[n][0] ?? 0; }",
    ];
    for c in cases {
        let e = tsw::compile(c).err().expect("the program is refused");
        assert!(e.msg.contains(hint), "{e}");
    }
    let cases = [
        "function f(p: { a: string | null }): string { return p.a; }",
        "function f(p: { a: i64 | null }): i64 { return p.a + 1; }",
    ];
    for c in cases {
        let e = tsw::compile(c).err().expect("the program is refused");
        assert!(!e.msg.contains("always there"), "{e}");
    }
}
