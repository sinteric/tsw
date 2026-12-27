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

const GENERICS: &str = "type Tree<T> = { value: T; kids: Tree<T>[] };
type Kept<T> = { list: T[]; spare: T | null };
function depth<T>(t: Tree<T>): i64 { return t.kids.length; }
function last<T>(k: Kept<T>): T | null { return k.list.at(-1) ?? k.spare; }
function by<T>(k: (x: T) => i64): (a: T, b: T) => i64 { return (a, b) => k(a) - k(b); }
function turned<T>(f: (a: T, b: T) => i64): (a: T, b: T) => i64 { return (a, b) => f(b, a); }
type Row = { id: i64 };
export function run(n: i64): i64 {
";

fn within(body: &str) -> String {
    format!("{GENERICS}{body}\nreturn 1;\n}}")
}

#[test]
fn what_stands_beside_an_empty_list_or_null_tells_the_type() {
    for good in [
        "depth({ value: 4, kids: [] });",
        "depth({ value: 4, kids: [{ value: n, kids: [] }] });",
        "const x: string | null = last({ list: [\"a\"], spare: null });",
        "const x: i64 | null = last({ list: [], spare: n });",
        "const xs = [{ id: 1, tags: [] }, { id: 2, tags: [\"a\"] }];\nconst t: string[] = xs[0]!.tags;",
        "const xs = [1, 2].reduce((all: i64[], x) => [...all, x], []);\nconst t: i64[] = xs;",
        "const rows: Row[] = [];\nrows.sort(by((r) => r.id));",
        "const rows: Row[] = [];\nrows.sort(turned(by((r) => r.id)));",
        "const r: \"a\" | \"b\" = last({ list: [\"a\"], spare: null }) ?? \"b\";",
    ] {
        accepted(&[&within(good)]);
    }
    for (bad, rule, says) in [
        (
            "last({ list: [], spare: null });",
            "write-type-arguments",
            "`last<T>(...)`",
        ),
        (
            "last({ list: [1], spare: \"a\" });",
            "write-type-arguments",
            "from another",
        ),
        (
            "depth({ value: 4, kids: [], more: null });",
            "known-field",
            "more",
        ),
    ] {
        refused(&[(&within(bad), rule, says)]);
    }
}

#[test]
fn a_first_look_at_an_argument_leaves_nothing_in_the_module() {
    let program = |types: &str| {
        format!(
            "declare function later(f: () => void): void;
type Box<T> = {{ value: T; kids: string[] }};
function open<T>(b: Box<T>): T {{ return b.value; }}
export function run(n: i64): i64 {{
  return open{types}({{
    value: {{ f: (x: i64) => {{ later(() => {{ let q = x; q += 1; }}); return x + n; }} }},
    kids: [],
  }}).f(2);
}}"
        )
    };
    let size = |src: &str| {
        let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e:?}"));
        tsw::strip_sites(&out.wasm).len()
    };
    assert_eq!(
        size(&program("")),
        size(&program("<{ f: (x: i64) => i64 }>")),
        "the module with the type written out is as large"
    );
}

#[test]
fn void_never_and_object_as_type_arguments() {
    accepted(&[
        "function twice<T>(f: () => T): T { f(); return f(); }
export function run(xs: i64[]): void { twice(() => { xs.push(1); }); twice<void>(() => { xs.push(2); }); }",
        "type Result<T> = { ok: true; value: T } | { ok: false; error: string };
function fail(error: string): Result<never> { return { ok: false, error }; }
export function run(n: i64): string { const r: Result<i64> = n > 0 ? { ok: true, value: n } : fail(\"no\"); return r.ok ? `${r.value}` : r.error; }",
        "function same<T extends object>(x: T): T { return x; }
export function run(n: i64): i64 { return same({ n }).n + same([n]).length; }",
    ]);
    refused(&[
        (
            "function twice<T>(f: () => T): T { return f(); }
export function run(): i64 { const x = twice(() => {}); return 1; }",
            "void-is-not-a-value",
            "",
        ),
        (
            "function same<T extends object>(x: T): T { return x; }
export function run(n: i64): i64 { return same(n); }",
            "outside-constraint",
            "extends object, and i64 is not one",
        ),
        (
            "type Row = { at: never };\nexport function run(n: i64): i64 { return n; }",
            "never-in-functions",
            "",
        ),
    ]);
}

#[test]
fn constants_hold_functions() {
    accepted(&[
        "const OPS: Record<string, (a: i64) => i64> = { twice: (a) => a * two(), none: () => OPS[\"twice\"]!(1) };
function two(): i64 { return 2; }
export function run(n: i64): i64 { return OPS[\"twice\"]!(n); }",
        "const ALL = { f: (n: i64) => g(n), at: 2 };
const g = (n: i64): i64 => n + ALL.at;
export function run(n: i64): i64 { return ALL.f(n); }",
    ]);
    refused(&[
        (
            "const T = { f: (n: i64) => n };\nexport function run(n: i64): i64 { T.f = (x) => x; return n; }",
            "constants-do-not-change",
            "",
        ),
        (
            "const T = { v: ((n: i64) => n)(2) };\nexport function run(n: i64): i64 { return T.v; }",
            "constants-from-literals",
            "",
        ),
        (
            "const ALL = { f: (n: i64) => g(n), at: 2 };\nconst g = (n: i64) => n + ALL.at;
export function run(n: i64): i64 { return ALL.f(n); }",
            "type-depth",
            "write its type",
        ),
    ]);
}

#[test]
fn a_list_of_texts_sorts_by_itself() {
    accepted(&[
        "export function run(xs: string[]): string[] { return [...xs].sort(); }",
        "type S = \"a\" | \"b\";\nexport function run(n: i64): S[] { const xs: S[] = [\"b\", \"a\"]; return xs.toSorted(); }",
    ]);
    refused(&[(
        "export function run(xs: i64[]): i64 { return xs.toSorted().length; }",
        "sort-compares",
        "right only for a list of strings",
    )]);
}

#[test]
fn keys_and_records_named_by_their_literals() {
    const TALLY: &str = "type T = { add: i64; sub: i64; name: string };
export function run(k: \"add\" | \"sub\", s: string): T { const t: T = { add: 1, sub: 2, name: \"a\" };\n";
    accepted(&[
        &format!("{TALLY}return {{ ...t, [k]: 3 }}; }}"),
        &format!("{TALLY}return {{ ...t, name: \"b\", [k]: 3, [\"sub\" as const]: 4 }}; }}"),
        "const ROLES = [\"a\", \"b\"] as const;
export function run(s: string): boolean { return (ROLES as readonly string[]).includes(s); }",
        "type K = \"a\" | \"b\";
export function run(n: i64): i64 { return (Object.fromEntries(([\"a\", \"b\"] as const).map((k) => [k, n] as const)) as Record<K, i64>).b; }",
    ]);
    refused(&[
        (
            &format!("{TALLY}return {{ ...t, [s]: 3 }}; }}"),
            "key-of-object",
            "string",
        ),
        (
            &format!("{TALLY}return {{ ...t, [k]: \"x\" }}; }}"),
            "type-mismatch",
            "i64",
        ),
    ]);
}

#[test]
fn string_and_boolean_are_functions_for_a_list() {
    accepted(&[
        "export function run(xs: i64[]): string[] { return xs.map(String); }",
        "export function run(xs: string[]): boolean[] { return xs.map(Boolean); }",
        "export function run(s: string): boolean { return Boolean(s); }",
    ]);
    refused(&[(
        "export function run(xs: (i64 | null)[]): i64 { return xs.map(Boolean).length; }",
        "zero-is-not-missing",
        "",
    )]);
}

#[test]
fn new_is_written_before_array() {
    fixed(&[(
        "export function run(n: i64): i64 { return Array<i64>(n).fill(0).length; }",
        "export function run(n: i64): i64 { return new Array<i64>(n).fill(0).length; }",
    )]);
}
