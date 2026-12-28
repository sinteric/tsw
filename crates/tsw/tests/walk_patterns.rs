fn errors(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{} {}: {}", e.line, e.rule.unwrap_or("-"), e.msg))
        .collect()
}

const PARTS: &str = "class Row { *[Symbol.iterator](): Generator<i64> { yield 1; } }
class Plain { n = 1; }
function* steps(): Generator<i64> { yield 1; }
";

fn within(body: &str) -> String {
    format!(
        "{PARTS}export function f(n: i64, s: string, m: Map<string, i64>, u: Set<i64>): void {{\n{body}\n}}"
    )
}

#[test]
fn a_pattern_takes_what_a_loop_goes_over() {
    for body in [
        "const [a] = s; const b: string | null = a;",
        "const [a = \"\"] = s; const b: string = a;",
        "const [a] = m; const b: [string, i64] | null = a;",
        "const [[key, count] = [\"\", 0]] = m; const b = `${key}${count}`;",
        "const [a, ...rest] = u; const b: i64[] = rest;",
        "const [a = 0] = new Row(); const b: i64 = a;",
        "const [a = 0] = steps(); const b: i64 = a;",
        "const [a] = s.matchAll(/x/g); const b: string = a?.[0] ?? \"\";",
        "let a: i64 = 0; [a = 1] = u;",
        "for (const [first = \"\"] of [s]) { const b: string = first; }",
        "const g = ([first = 0]: Set<i64>): i64 => first; const b: i64 = g(u);",
    ] {
        assert_eq!(errors(&within(body)), Vec::<String>::new(), "{body}");
    }
}

#[test]
fn it_says_what_a_pattern_does_not_take() {
    for (body, rule, says) in [
        ("const [a] = n;", "destructure-names", "i64"),
        ("const [a] = new Plain();", "destructure-names", "Plain"),
        (
            "const [a] = m; const b = a[0];",
            "index-is-nullable",
            "null",
        ),
        (
            "const [a] = u; const b: i64 = a;",
            "index-is-nullable",
            "null",
        ),
        ("const [a] = m.get(s);", "index-is-nullable", "null"),
    ] {
        let all = errors(&within(body));
        let first = all.first().map_or("", String::as_str);
        assert!(
            first.contains(&format!(" {rule}: ")) && first.contains(says),
            "{body}\n{all:?}"
        );
    }
}

#[test]
fn the_value_of_a_next_may_be_missing_before_a_test() {
    for (body, want) in [
        ("const a: i64 = u.values().next().value ?? 0;", ""),
        (
            "const r = u.values().next(); if (!r.done) { const a: i64 = r.value; }",
            "",
        ),
        (
            "const a: i64 = u.values().next().value;",
            "index-is-nullable",
        ),
        (
            "const a = new Set<i64 | null>([n, null]).values().next().value;",
            "check-kind-first",
        ),
        (
            "const r = new Set<i64 | null>([n, null]).values().next(); if (!r.done) { const a: i64 | null = r.value; }",
            "",
        ),
        (
            "const r = u.values().next(); if (r.done) { const a: i64 = r.value; }",
            "index-is-nullable",
        ),
    ] {
        let all = errors(&within(body));
        let first = all.first().map_or("", String::as_str);
        assert!(
            first.contains(want) && first.is_empty() == want.is_empty(),
            "{body}\n{all:?}"
        );
    }
}

#[test]
fn a_function_is_told_from_a_part_of_any_object() {
    let of = |given: &str, test: &str| {
        errors(&format!(
            "function put<S extends object>(state: S, next: {given}): boolean {{
  return {test};
}}
export function run(): boolean {{ return put<Counter>({{ count: 1, label: \"\" }}, {{ count: 2, label: \"\" }}); }}
type Counter = {{ count: i64; label: string }};"
        ))
    };
    for given in [
        "Partial<S> | ((s: S) => S)",
        "Required<S> | ((s: S) => S)",
        "Partial<S> | string",
    ] {
        let test = "typeof next === \"object\"";
        assert_eq!(of(given, test), Vec::<String>::new(), "{given}");
    }
    let calls = "typeof next === \"function\" ? next(state) === state : next === null";
    let all = of("Partial<S> | ((s: S) => S) | null", calls);
    assert_eq!(all, Vec::<String>::new(), "a call after the test");
}

#[test]
fn only_a_program_with_a_pattern_over_a_text_holds_its_characters() {
    let size = |body: &str| {
        let src = format!("export function f(xs: string[], s: string): i64 {{ {body} }}");
        let out = tsw::compile(&src).unwrap_or_else(|e| panic!("{src}: {}", e.msg));
        out.wasm.len()
    };
    let list = size("const [a = \"\"] = xs; return a.length;");
    let text = size("const [a = \"\"] = s; return a.length;");
    assert!(list < text, "{list} {text}");
    assert!(text < list + 700, "{list} {text}");
}
