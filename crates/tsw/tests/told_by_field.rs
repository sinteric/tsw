const HEAD: &str = "interface Cond { field: string; op: i64 }
type N = Cond | { and: N[] } | { or: N[] };
interface A { a: string }
interface B { b: i64 }
interface W { a: string; b: i64 }
type U = A | B;
function t(u: U): string { return \"a\" in u ? u.a : `${u.b}`; }
function w(): W { return { a: \"x\", b: 1 }; }
";

fn told(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(&format!("{HEAD}{src}")) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}: {}", e.line, e.col, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn body(text: &str) -> Vec<String> {
    told(&format!(
        "export function run(x: string): string {{\n{text}\nreturn \"\";\n}}"
    ))
}

fn one_error(got: &[String], rule: &str, has: &str, of: &str) {
    let [one] = got else {
        panic!("{of}: {got:?}");
    };
    assert!(one.contains(&format!(" {rule}: ")), "{of}: {one}");
    assert!(one.contains(has), "{of}: {one}");
}

const IN: &str = "in-asks-a-member";
const DOUBLE: &str = "one-member-at-a-time";

#[test]
fn a_union_whose_members_have_fields_of_their_own_is_one() {
    for ty in [
        "{ a: i64 } | { b: i64 }",
        "{ a: i64 } | { a: i64; b: i64 }",
        "{ a: i64; s: string } | { b: i64; s: boolean; more?: i64 }",
        "{ s: 200; a: i64 } | { s: 404; b: i64 }",
        "N | string | null | i64[]",
        "Partial<{ x: i64 }> | { b: i64 }",
    ] {
        let got = body(&format!("const f = (y: {ty}): i64 => 1;"));
        assert_eq!(got, Vec::<String>::new(), "{ty}");
    }
    for ty in [
        "{ a: i64 } | { a: string }",
        "{ a: i64 } | { a: i64; b?: i64 }",
        "{ a?: i64 } | { b?: i64 }",
        "{ toString: i64 } | { valueOf: i64 }",
    ] {
        let got = body(&format!("const f = (y: {ty}): i64 => 1;"));
        one_error(&got, "tag-in-unions", "none of these may be left out", ty);
    }
}

#[test]
fn a_literal_is_one_member() {
    one_error(
        &body("const n: N = { and: [], or: [] };"),
        "tag-in-unions",
        "no one member of N has `and` and `or`",
        "two",
    );
    one_error(
        &body("const n: N = { field: \"a\" };"),
        "every-field",
        "missing field `op`",
        "one field",
    );
    one_error(&body("const n: N = {};"), "tag-in-unions", "N", "none");
}

#[test]
fn in_asks_which_member_it_is() {
    let n = "const all: N[] = [{ and: [] }];\nconst n = all[0]!;\n";
    for (text, has) in [
        ("if (\"more\" in n) {}", "N has no field `more`"),
        ("if (\"toString\" in n) {}", "every object has `toString`"),
        (
            "if (\"and\" in n) {} else if (\"and\" in n) {}",
            "has no field `and`",
        ),
        (
            "if (\"and\" in n && \"and\" in n) {}",
            "always has `and`, so this is always true",
        ),
        (
            "const m = all[1];\nif (\"and\" in m) {}",
            "ask first whether it is there, `x != null && \"and\" in x`",
        ),
        (
            "if (x in n) {}",
            "is the name of a field, written as a text",
        ),
        (
            "const c = { a: 1 };\nif (\"a\" in c) {}",
            "{ a: i64 } always has `a`",
        ),
        (
            "if (\"length\" in x) {}",
            "`in` asks an object that is one of several",
        ),
    ] {
        one_error(&body(&format!("{n}{text}")), IN, has, text);
    }
    one_error(
        &told(
            "type K = { kind: \"a\"; x: i64 } | { kind: \"b\"; y: i64 };
export function run(k: K): boolean { return \"x\" in k; }",
        ),
        IN,
        "told apart another way: test `.kind`",
        "kind",
    );
    one_error(
        &body(&format!("{n}const a = n.and;")),
        "check-kind-first",
        "test which it is with `\"and\" in x` first",
        "before a test",
    );
}

#[test]
fn a_question_to_a_record_or_an_optional_field_has_a_fix() {
    let fixed = |src: &str| {
        let e = tsw::compile(src).err().expect("an error");
        e.fix
            .as_ref()
            .expect("a fix")
            .apply(src)
            .expect("in the text")
    };
    let record =
        "export function run(r: Record<string, i64>, k: string): boolean { return k in r; }";
    let got = fixed(record);
    assert!(got.contains("return Object.hasOwn(r, k);"), "{got}");
    assert!(tsw::compile(&got).is_ok(), "{got}");
    let note = "type Note = { text: string; due?: string };
export function run(note: Note): boolean { return !(\"due\" in note); }";
    let got = fixed(note);
    assert!(got.contains("return !(note.due != null);"), "{got}");
    assert!(tsw::compile(&got).is_ok(), "{got}");
}

#[test]
fn an_object_with_the_fields_of_two_members_is_refused_on_every_way() {
    for text in [
        "x = t(w());",
        "const a: A = w(); x = t(a);",
        "const f: () => A = w; x = t(f());",
        "const f: () => W = w; const g: () => A = f; x = t(g());",
        "const f = (g: (w: W) => string): string => g(w()); x = f(t);",
        "const f = (g: (w: W) => string): string => g(w()); x = f((a: A) => t(a));",
        "const m = new Map<string, A>(); m.set(\"k\", w()); x = t(m.get(\"k\")!);",
        "const m: ReadonlyMap<string, A> = new Map<string, W>([[\"k\", w()]]); x = t(m.get(\"k\")!);",
        "const all: W[] = [w()]; const some: readonly A[] = all; x = some.map(t).join();",
        "const p: readonly [A, i64] = [w(), 1]; x = t(p[0]);",
        "const id = <T extends A>(y: T): A => y; x = t(id(w()));",
        "const a: A = w(); const b = { ...a, a: \"q\" }; x = t(b);",
        "const h: { h: A } = { h: w() }; x = t(h.h);",
        "const u: U[] = []; u.push(w());",
        "const u: Record<string, U> = {}; u[\"k\"] = w();",
        "x = t(w() as A);",
        "const a: A = x === \"\" ? w() : { a: x }; x = t(a);",
        "const o: { a: string; b?: i64 } = { a: x }; x = t(o);",
        "const q: { a: string; z: i64 } = { ...w(), z: 1 }; const { z, ...rest } = q; x = t(rest);",
    ] {
        let got = body(text);
        assert_eq!(got.len(), 1, "{text}: {got:?}");
        one_error(&got, DOUBLE, "write a new object here", text);
    }
    for (class, text) in [
        ("class K { a = \"k\"; b: i64 = 2; }", "x = t(new K());"),
        (
            "class K { a = \"k\"; private b: i64 = 2; m(): i64 { return this.b; } }",
            "x = t(new K());",
        ),
        (
            "class K { a = \"k\"; get b(): i64 { return 2; } }",
            "x = t(new K());",
        ),
        (
            "class K { a = \"k\"; b(): i64 { return 2; } }",
            "const a: A = new K(); x = t(a);",
        ),
        (
            "interface S { get(): U }\nclass K { get(): W { return w(); } }",
            "const s: S = new K(); x = t(s.get());",
        ),
        (
            "interface S { put(y: W): string }\nclass K { put(y: A): string { return t(y); } }",
            "const s: S = new K(); x = s.put(w());",
        ),
    ] {
        let got = told(&format!(
            "{class}\nexport function run(x: string): string {{ {text} return x; }}"
        ));
        one_error(&got, DOUBLE, "write a new object here", class);
    }
}

#[test]
fn the_error_names_the_place_that_made_it_wider() {
    let got = body("const a: A = w();\nx = t(a);");
    assert_eq!(
        got,
        [
            "11:7 one-member-at-a-time: this A may be the W of 10:14, which also has `b`, which tells another member of U apart: write a new object here with the fields of one member"
        ]
    );
}

#[test]
fn a_wider_object_that_fits_one_member_goes_in() {
    for text in [
        "const c: { a: string; more: i64 } = { a: x, more: 1 }; x = t(c);",
        "const c = { b: 1, more: 1 }; x = t(c);",
        "const both = w(); x = t({ a: both.a });",
        "const { b, ...rest } = w(); x = t(rest);",
        "const a: A = w(); x = a.a;",
        "const some: { a: i64 } | { a: i64; b: i64 } = x === \"\" ? { a: 1, b: 2 } : { a: 1 }; if (\"b\" in some) x = `${some.b}`;",
    ] {
        assert_eq!(body(text), Vec::<String>::new(), "{text}");
    }
}

#[test]
fn it_crosses_as_one_union_whatever_the_order() {
    let wit = |of: &str| {
        let src = format!("export function run(x: {of}): boolean {{ return \"and\" in x; }}");
        let out = tsw::compile(&src).unwrap_or_else(|e| panic!("{e}"));
        let item = out.interface.export("run").expect("an export");
        item.func.params[0].ty.clone()
    };
    let one = wit("{ and: i64[] } | { or: i64[]; id: i64 } | { not: string }");
    let other = wit("{ not: string } | { and: i64[] } | { id: i64; or: i64[] }");
    let tsw::Wit::Union(kinds) = &one else {
        panic!("{one:?}")
    };
    let first = |w: &tsw::Wit| match w {
        tsw::Wit::Record(fs) => fs[0].name.clone(),
        w => panic!("{w:?}"),
    };
    let names: Vec<String> = kinds.members().iter().map(first).collect();
    assert_eq!(names, ["and", "or", "not"]);
    let tsw::Wit::Union(turned) = &other else {
        panic!("{other:?}")
    };
    let names: Vec<String> = turned.members().iter().map(first).collect();
    assert_eq!(names, ["and", "id", "not"]);
    assert!(kinds.told_apart(&[]) && turned.told_apart(&[]));
}

#[test]
fn an_object_with_the_fields_of_two_does_not_reach_the_host() {
    one_error(
        &told(
            "declare function show(n: N): void;\nexport function run(): void { const no: N[] = []; const x = { and: no, or: no }; show(x); }",
        ),
        "one-member-at-a-time",
        "",
        "both",
    );
}

#[test]
fn a_program_without_such_a_test_holds_nothing_of_it() {
    let size = |text: &str| {
        let src = format!("export function run(n: i64): i64 {{ {text} }}");
        tsw::compile(&src).expect("compiles").wasm.len()
    };
    let by_kind = size(
        "const all: ({ kind: \"a\"; a: i64 } | { kind: \"b\"; b: i64 })[] = [{ kind: \"a\", a: n }, { kind: \"b\", b: n }]; const x = all[n % 2]!; return x.kind === \"a\" ? x.a : -x.b;",
    );
    let by_field = size(
        "const all: ({ a: i64 } | { b: i64 })[] = [{ a: n }, { b: n }]; const x = all[n % 2]!; return \"a\" in x ? x.a : -x.b;",
    );
    assert!(by_field <= by_kind + 40, "{by_field} {by_kind}");
}
