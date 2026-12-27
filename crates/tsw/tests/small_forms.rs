fn errors(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{} {}: {}", e.line, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

fn refused(cases: &[(&str, &str, &str)]) {
    for (src, rule, says) in cases {
        let all = errors(src);
        let first = all.first().map_or("", String::as_str);
        assert!(
            first.contains(&format!(" {rule}: ")) && first.contains(says),
            "{src}\n{all:?}"
        );
    }
}

fn fixed(cases: &[(&str, &str)]) {
    for (src, want) in cases {
        let e = tsw::compile(src).err().expect("the program is refused");
        let fix = e
            .fix
            .unwrap_or_else(|| panic!("a fix for {src}: {}", e.msg));
        let done = fix.apply(src).expect("the fix lies inside the text");
        assert_eq!(done, *want, "{src}");
        assert_eq!(errors(&done), Vec::<String>::new(), "{done}");
    }
}

const ASYNC: &str = "declare function load(n: i64): Promise<i64>;
function plain(): i64 { return 1; }
async function go(f: () => Promise<i64>): Promise<i64> { return await f(); }
async function quiet(f: () => Promise<void>): Promise<void> { await f(); }
async function any<T>(f: () => Promise<T>): Promise<T> { return await f(); }
export async function run(): Promise<i64> {
";

#[test]
fn an_arrow_that_passes_a_call_on_waits_for_an_async_one() {
    let within = |body: &str| format!("{ASYNC}{body}\nreturn 1;\n}}");
    for good in [
        "const n: i64 = await go(() => load(1));",
        "const n: i64 = await any(() => load(1));",
        "const n: i64 = await any(() => (any(() => load(1))));",
    ] {
        assert_eq!(errors(&within(good)), Vec::<String>::new(), "{good}");
    }
    let bad = |body: &str, rule: &'static str, says: &'static str| {
        refused(&[(&within(body), rule, says)]);
    };
    bad(
        "await go(() => plain());",
        "async-matches-type",
        "`plain` is not async",
    );
    bad(
        "await any(() => plain());",
        "async-matches-type",
        "`plain` is not async",
    );
    bad(
        "await any(() => { return load(1); });",
        "async-matches-type",
        "this place wants an async function",
    );
    bad(
        "await quiet(() => load(1));",
        "type-mismatch",
        "expected void, got i64",
    );
    fixed(&[(
        &within("await go(() => plain());"),
        &within("await go(async () => plain());"),
    )]);
}

const TASK: &str = "type Task = { id: i64; tags: string[] };\n";

#[test]
fn as_const_leaves_the_types_of_values_as_they_are() {
    let within = |body: &str| format!("{TASK}export function run(t: Task): void {{\n{body}\n}}");
    for good in [
        "const p = [t.id, t] as const; p[1].tags.push(\"x\"); const back: Task = p[1];",
        "const o = { a: t, b: [t, t] } as const; o.a.id += 1; o.b[0].id += 1; const [x] = o.b; x.id += 1;",
        "const m = new Map([t].map((t) => [t.id, t] as const)); const back: Task | null = m.get(1) ?? null;",
        "const m = new Map([[\"a\", t] as const, [\"b\", t] as const]); const back: Task = m.get(\"a\")!;",
        "const o = { a: t, n: 1 } as const; const r: { readonly a: Task } = o;",
    ] {
        assert_eq!(errors(&within(good)), Vec::<String>::new(), "{good}");
    }
    let bad = |body: &str, rule: &'static str, says: &'static str| {
        refused(&[(&within(body), rule, says)]);
    };
    bad(
        "const p = [t.id, t] as const; p[0] = 2;",
        "readonly-no-change",
        "readonly [i64, Task]",
    );
    bad(
        "const o = { a: t } as const; o.a = t;",
        "readonly-field-set-once",
        "`a` is a readonly field",
    );
    bad(
        "const o = { a: { b: t, c: [1] } } as const; o.a.b = t;",
        "readonly-field-set-once",
        "`b` is a readonly field",
    );
    bad(
        "const o = { a: { b: t, c: [1] } } as const; o.a.c.push(2);",
        "readonly-no-change",
        "readonly [1]",
    );
    bad(
        "const o = { a: t, c: \"x\" } as const; const r: { readonly c: string } = o;",
        "type-mismatch",
        "copy it, `{ ...x }`",
    );
}

#[test]
fn a_type_with_readonly_values_stays_readonly_in_as_const() {
    refused(&[(
        "type Task = { id: i64 };
export function run(t: Readonly<Task>): void { const p = [t.id, t] as const; p[1].id = 4; }",
        "readonly-no-change",
        "Readonly<Task>",
    )]);
}

const ROW: &str = "type Row = { id: string; note?: string; size: number; kind?: \"a\" | \"b\" };\n";

#[test]
fn a_spread_adds_fields_only_sometimes() {
    let within =
        |body: &str| format!("{ROW}export function run(n: i64, s: string): void {{\n{body}\n}}");
    for good in [
        "const r: Row = { id: \"a\", size: 1, ...(n > 1 && { note: s, kind: \"a\" }) };",
        "const r: Row = { id: \"a\", size: 1, ...(s && { note: s }) };",
        "const r: Row = { id: \"a\", size: 1, ...(n > 1 ? { size: 2 } : {}) };",
        "const r: Row = { id: \"a\", size: 1, ...(n > 1 ? null : { size: 2 }) };",
        "const m = n > 1 ? { note: s } : null; const r: Row = { id: \"a\", size: 1, ...m };",
        "const r = { id: 1, ...(n > 1 && { note: s }) }; const t: string = r.note ?? \"-\";",
    ] {
        assert_eq!(errors(&within(good)), Vec::<String>::new(), "{good}");
    }
    let bad = |body: &str, rule: &'static str, says: &'static str| {
        refused(&[(&within(body), rule, says)]);
    };
    bad(
        "const r: Row = { id: \"a\", ...(n > 1 && { size: 1 }) };",
        "every-field",
        "the spread may leave `size` out",
    );
    bad(
        "const r = { id: 1, ...(n > 1 && { note: s }) }; const t: string = r.note;",
        "index-is-nullable",
        "expected string",
    );
    bad(
        "const r: Row = { id: \"a\", size: 1, ...(n > 1 && { nott: s }) };",
        "known-field",
        "Row has no field `nott`",
    );
    bad(
        "const r = { k: 5, ...(n > 1 && { k: s }) }; const k: i64 = r.k;",
        "typeof-first",
        "i64",
    );
    bad(
        "const o: string | null = n > 1 ? s : null; const r: Row = { id: \"a\", size: 1, ...(o && { note: o }) };",
        "zero-is-not-missing",
        "`o !== null`",
    );
}

#[test]
fn undefined_in_a_field_becomes_a_spread() {
    let within = |field: &str| {
        format!(
            "{ROW}export function run(n: i64): Row {{ return {{ id: \"a\", {field}, size: 1 }}; }}"
        )
    };
    fixed(&[
        (
            &within("note: n > 1 ? \"x\" : undefined"),
            &within("...(n > 1 ? { note: \"x\" } : {})"),
        ),
        (
            &within("\"note\": n > 1 || n < 0 ? undefined : \"x\""),
            &within("...(n > 1 || n < 0 ? {} : { \"note\": \"x\" })"),
        ),
    ]);
}

#[test]
fn this_is_the_class_in_the_types_of_its_methods() {
    let good = "class Query<T> {
  parts: T[] = [];
  where(p: T): this { this.parts.push(p); return this; }
  both<K>(k: K, show: (k: K) => T): this { return this.where(show(k)); }
}
class Other { q(x: Query<string>): Query<string> { return x.both(1, (k) => `${k}`); } }
export function run(): i64 { return new Other().q(new Query<string>().where(\"a\")).parts.length; }";
    assert_eq!(errors(good), Vec::<String>::new());
    refused(&[
        (
            "interface A { m(): this }\nexport function run(a: A): void {}",
            "known-type-form",
            "only in a method of a class",
        ),
        (
            "class C { static s(): this { return new C(); } }\nexport function run(): void { C.s(); }",
            "known-type-form",
            "only in a method of a class",
        ),
    ]);
}

#[test]
fn a_class_with_a_mistake_gives_one_error() {
    let src = "class Cache {
  constructor(readonly size: i64) {}
  get(k: Nope): i64 { return 1; }
  put(k: string): void {}
}
export function run(): i64 { const c = new Cache(3); c.put(\"a\"); return c.get(\"a\"); }";
    let all = errors(src);
    assert_eq!(all.len(), 1, "{all:?}");
    assert!(
        all[0].starts_with("3 known-name: unknown type `Nope`"),
        "{all:?}"
    );
}

#[test]
fn fixes_for_null_exports_and_empty_maps() {
    fixed(&[
        (
            "export function run(n: i64): i64 { let x: i64 | null; if (n > 1) x = n; return x ?? 0; }",
            "export function run(n: i64): i64 { let x: i64 | null = null; if (n > 1) x = n; return x ?? 0; }",
        ),
        (
            "export function run(n: i64): string { let x: unknown; if (n > 1) x = n; return `${x}`; }",
            "export function run(n: i64): string { let x: unknown = null; if (n > 1) x = n; return `${x}`; }",
        ),
        (
            "export function same<T>(x: T): T { return x; }\nexport function run(): i64 { return same(1); }",
            "function same<T>(x: T): T { return x; }\nexport function run(): i64 { return same(1); }",
        ),
        (
            "export const same = <T,>(x: T): T => x;\nexport function run(): i64 { return same(1); }",
            "const same = <T,>(x: T): T => x;\nexport function run(): i64 { return same(1); }",
        ),
        (
            "export function run(m: Map<string, Map<string, i64>>): i64 { let s = 0; for (const [k, v] of m.get(\"a\") ?? []) s += v; return s; }",
            "export function run(m: Map<string, Map<string, i64>>): i64 { let s = 0; for (const [k, v] of m.get(\"a\") ?? new Map()) s += v; return s; }",
        ),
        (
            "export function run(m: Map<string, Set<i64>>): i64 { let s = 0; for (const v of m.get(\"a\") ?? []) s += v; return s; }",
            "export function run(m: Map<string, Set<i64>>): i64 { let s = 0; for (const v of m.get(\"a\") ?? new Set()) s += v; return s; }",
        ),
    ]);
    let e = tsw::compile("export function run(): i64 { let x: i64; return x; }").err();
    assert!(e.expect("it is refused").fix.is_none(), "`null` is no i64");
}

#[test]
fn a_field_whose_type_differs_by_kind_is_read_and_not_set() {
    let head = "type S = { u: \"a\"; v: string; n: i64; l: string[] } | { u: \"b\"; v: i64; n: f64; l: i64[] };
type F = { ok: true; v: string } | { ok: false; v: i64 };\n";
    let within = |body: &str| format!("{head}export function run(s: S): void {{\n{body}\n}}");
    for good in [
        "const v: string | i64 = s.v;",
        "const n: number = s.n; const v = s.u === \"a\" ? s.v.length : s.v;",
        "const v = s.v; const t: string = typeof v === \"string\" ? v : `${v}`;",
    ] {
        assert_eq!(errors(&within(good)), Vec::<String>::new(), "{good}");
    }
    let bad = |body: &str, rule: &'static str, says: &'static str| {
        refused(&[(&within(body), rule, says)]);
    };
    bad(
        "const v: string = s.v;",
        "typeof-first",
        "typeof s.v === \"string\"",
    );
    bad("s.v = \"x\";", "check-kind-first", "test `.u` first");
    bad("s.n = 1;", "check-kind-first", "test `.u` first");
    bad(
        "const n = s.l.length;",
        "check-kind-first",
        "test `.u` first",
    );
    bad("const n: i64 = s.n;", "no-mixed-numbers", "toI64(s.n)");
}
