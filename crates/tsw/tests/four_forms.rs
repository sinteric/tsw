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

fn accepted(cases: &[&str]) {
    for src in cases {
        assert_eq!(errors(src), Vec::<String>::new(), "{src}");
    }
}

fn size(src: &str) -> usize {
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    tsw::strip_sites(&out.wasm).len()
}

#[test]
fn a_number_is_read_in_a_base() {
    accepted(&[
        "export function f(s: string): i64 | null { return parseI64(s, 16); }",
        "export function f(s: string, n: i64): i64 { return parseI64(s, n) ?? 0; }",
    ]);
    refused(&[
        (
            "export function f(s: string): i64 | null { return parseI64(s, 37); }",
            "number-text-count",
            "from 2 to 36",
        ),
        (
            "export function f(s: string): i64 | null { return parseI64(s, 1); }",
            "number-text-count",
            "from 2 to 36",
        ),
        (
            "export function f(s: string): i64 | null { return parseI64(s, \"16\"); }",
            "type-mismatch",
            "got string",
        ),
    ]);
    fixed(&[
        (
            "export function f(s: string): i64 | null { return parseInt(s, 16); }",
            "export function f(s: string): i64 | null { return parseI64(s, 16); }",
        ),
        (
            "export function f(s: string): i64 | null { return Number.parseInt(s, 2); }",
            "export function f(s: string): i64 | null { return parseI64(s, 2); }",
        ),
        (
            "export function f(s: string): i64 | null { return parseInt(s, 10); }",
            "export function f(s: string): i64 | null { return parseI64(s); }",
        ),
    ]);
}

#[test]
fn text_for_an_address_is_text() {
    refused(&[
        (
            "export function f(n: i64): string { return encodeURIComponent(n); }",
            "type-mismatch",
            "got i64",
        ),
        (
            "export function f(s: string): string { return encodeURI(s); }",
            "known-name",
            "encodeURI",
        ),
    ]);
    accepted(&[
        "export function f(s: string): string { try { return decodeURIComponent(s); } catch (e) { return e instanceof URIError ? \"broken\" : \"other\"; } }",
        "export function f(): void { throw new URIError(\"mine\"); }",
        "class E extends URIError {}\nexport function f(): void { throw new E(\"a\"); }",
    ]);
}

#[test]
fn keys_that_are_numbers_are_all_there() {
    let within = |body: &str| {
        format!(
            "type S = 1 | 2 | 3;\nconst R: Record<S, string> = {{ 1: \"a\", 2: \"b\", 3: \"c\" }};\nexport function f(n: i64, s: S): string {{ {body} }}"
        )
    };
    for good in [
        "return R[s] + R[1];",
        "return n === 2 ? R[n] : \"\";",
        "const { 1: one, 3: three } = R; return one + three;",
        "const p: Partial<Record<S, string>> = {}; p[s] = \"x\"; delete p[2]; return p[s] ?? \"\";",
        "const r: Record<-1 | 1, string> = { [-1]: \"a\", 1: \"b\" }; return r[-1];",
        "const r: Record<1 | 2, string> = { 1: \"a\", 2: \"b\" }; return Object.keys(r).join();",
        "const r = { ...R, [s]: \"z\" }; return r[s];",
        "const by = Object.groupBy([n], (x) => (x > 1 ? 1 : 2) as S); return `${by[3]?.length ?? 0}`;",
        "const k: keyof typeof R = s; return R[k];",
        "const t = { 1: \"a\", 2: \"b\" } satisfies Record<1 | 2, string>; return t[1];",
    ] {
        accepted(&[&within(good)]);
    }
    let bad = |body: &str, rule: &'static str, says: &'static str| {
        refused(&[(&within(body), rule, says)]);
    };
    bad("return R[n];", "known-literal", "expected 1 | 2 | 3");
    bad(
        "const r: Record<S, string> = { 1: \"a\", 2: \"b\" }; return r[1];",
        "every-field",
        "missing field `3`",
    );
    bad(
        "const r: Record<1 | 2, string> = { 1: \"a\", 2: \"b\", 3: \"c\" }; return r[1];",
        "known-field",
        "has no `3`",
    );
    bad(
        "const r: Record<1 | 2, string> = { 1: \"a\", 1: \"b\", 2: \"c\" }; return r[1];",
        "one-definition",
        "`1` given twice",
    );
    bad(
        "const r: Record<i64, string> = {}; return r[1] ?? \"\";",
        "record-keys",
        "Map<i64, string>",
    );
    bad(
        "const r: Record<0.5 | 1, string> = {}; return r[1] ?? \"\";",
        "record-keys",
        "whole numbers",
    );
    bad(
        "const r = { ...R }; delete r[1]; return r[2];",
        "known-operator",
        "has a value for every key",
    );
    bad(
        "const { 4: four } = R; return four;",
        "known-field",
        "has no `4`",
    );
    bad(
        "const { 0: first } = [\"a\"]; return first;",
        "destructure-names",
        "name the field",
    );
    bad("return { 1: \"a\" }[1];", "record-keys", "Record");
}

#[test]
fn a_generic_record_says_which_keys_it_takes() {
    accepted(&[
        "function read<K extends 1 | 2, V>(r: Record<K, V>, k: K): V { return r[k]; }",
        "function read<K extends 1 | 2, V>(r: Readonly<Record<K, V>>, k: K): V { return r[k]; }",
        "function read<K extends string>(r: Partial<Record<K, string>>, k: K): string { return r[k] ?? \"\"; }",
        "function set<K extends 1 | 2, V>(r: Record<K, V>, k: K, v: V): void { r[k] = v; }",
    ]);
    refused(&[
        (
            "function read<K, V>(r: Record<K, V>, k: K): V { return r[k]; }",
            "record-keys",
            "not K",
        ),
        (
            "function read<K extends i64, V>(r: Record<K, V>, k: K): V { return r[k]; }",
            "record-keys",
            "not K",
        ),
        (
            "function read<K extends 1 | 2, V>(r: Record<K, V>, k: K): V { return r[1]; }",
            "keys-of-a-type",
            "may not be a key",
        ),
        (
            "function set<K extends 1 | 2>(r: Readonly<Record<K, i64>>, k: K): void { r[k] = 1; }",
            "readonly-no-change",
            "does not change",
        ),
        (
            "function set<K extends \"a\" | \"b\">(r: Readonly<Record<K, i64>>, k: K): void { r[k] = 1; }",
            "readonly-no-change",
            "does not change",
        ),
    ]);
}

#[test]
fn a_function_keeps_the_numbers_it_gives() {
    let within = |body: &str| {
        format!(
            "type S = 1 | 2;\nfunction s(n: i64): S {{ return n > 1 ? 1 : 2; }}\nfunction by<K, T>(xs: T[], f: (x: T) => K): K[] {{ return xs.map(f); }}\nexport function f(a: S): i64 {{ {body} return 1; }}"
        )
    };
    for good in [
        "const g: () => S = () => a;",
        "const g: (() => S)[] = [() => a, () => { return a; }];",
        "const all: S[] = by([3], (n) => s(n));",
        "const m: Map<S, i64[]> = Map.groupBy([1], (n) => s(n));",
        "const m = Object.groupBy([1], s); m[a] = [];",
    ] {
        accepted(&[&within(good)]);
    }
    refused(&[(
        &within("const m = Object.groupBy([1], (n) => n);"),
        "record-keys",
        "make a `Map` of it",
    )]);
}

const BAG: &str = "class Bag<T> {
  #all: T[] = [];
  add(x: T): void { this.#all.push(x); }
  *[Symbol.iterator](): Generator<T> { yield* this.#all; }
}
class Plain { *items() { yield 1; } }
";

#[test]
fn a_loop_goes_over_an_object_by_its_class() {
    let within = |body: &str| {
        format!(
            "{BAG}export function f(bag: i64): i64 {{ const b = new Bag<i64>(); b.add(bag); {body} return 1; }}"
        )
    };
    for good in [
        "for (const x of b) { b.add(x); break; }",
        "const all: i64[] = [...b, 1];",
        "const all: i64[] = Array.from(b);",
        "const all: string[] = Array.from(b, (x) => `${x}`);",
        "const all = new Set(b); const m = new Map([...b].map((x) => [x, x] as const));",
        "const top = Math.max(0, ...b);",
        "const later = () => { let n = 0; for (const x of b) n += x; return n; }; later();",
    ] {
        accepted(&[&within(good)]);
    }
    let bad = |body: &str, rule: &'static str, says: &'static str| {
        refused(&[(&within(body), rule, says)]);
    };
    bad(
        "for (const x of new Plain()) {}",
        "for-of-arrays",
        "give the class a generator `*[Symbol.iterator]()",
    );
    bad(
        "const [x] = b;",
        "destructure-names",
        "take them from a list of it, `[...x]`",
    );
    bad(
        "const m: Bag<i64> | null = bag > 0 ? b : null; for (const x of m) {}",
        "index-is-nullable",
        "may be null",
    );
}

#[test]
fn a_walk_is_a_generator_without_parameters() {
    let says = "a generator without parameters";
    refused(&[
        (
            "class A { [Symbol.iterator]() { return [1].values(); } }",
            "plain-members",
            says,
        ),
        (
            "class A { static *[Symbol.iterator]() { yield 1; } }",
            "plain-members",
            says,
        ),
        (
            "class A { private *[Symbol.iterator]() { yield 1; } }",
            "plain-members",
            says,
        ),
        (
            "class A { *[Symbol.iterator](n: i64) { yield n; } }",
            "plain-members",
            says,
        ),
        (
            "class A { *[Symbol.iterator](): i64 { yield 1; } }",
            "generator-type",
            "Generator<i64>",
        ),
    ]);
    fixed(&[(
        "class A implements Iterable<i64> { *[Symbol.iterator](): Generator<i64> { yield 1; } }",
        "class A { *[Symbol.iterator](): Generator<i64> { yield 1; } }",
    )]);
}

#[test]
fn a_module_holds_only_the_forms_it_uses() {
    let none = size("export function f(s: string): string { return s.trim(); }");
    let sent =
        size("export function f(s: string): string { return encodeURIComponent(s.trim()); }");
    let base = size("export function f(s: string): i64 { return parseI64(s, 16) ?? 0; }");
    let plain = size("export function f(s: string): i64 { return parseI64(s) ?? 0; }");
    assert!(sent > none && sent < none + 1500, "{none} {sent}");
    assert!(base < plain + 1500, "{plain} {base}");
}

#[test]
fn a_list_kept_in_another_form_is_copied() {
    let within = |arg: &str| {
        format!(
            "function sum(xs: readonly number[]): number {{ return xs.length; }}\nexport function f(a: readonly i64[], s: (1 | 2)[]): number {{ return sum({arg}); }}"
        )
    };
    for (given, copied) in [
        ("a", "[...a]"),
        ("s", "[...s]"),
        ("a.slice(1)", "[...a.slice(1)]"),
    ] {
        fixed(&[(&within(given), &within(copied))]);
    }
}
