const HEAD: &str = "type Row = { id: i64; name: string };
type Listener = (n: i64) => void;
type Other = { at: string };
class Box { constructor(readonly id: i64) {} }
";

fn told(body: &str) -> Vec<(String, String, Option<String>)> {
    let src = format!(
        "{HEAD}function run(a: Row, b: Row | null, xs: Row[], f: Listener): boolean {{\n{body}\n}}\nexport function main(): void {{ run({{ id: 1, name: \"\" }}, null, [], () => {{}}); }}"
    );
    let Err(e) = tsw::compile(&src) else {
        return vec![];
    };
    e.all()
        .map(|e| {
            let fixed = e.fix.as_ref().and_then(|fix| fix.apply(&src));
            let line = fixed.and_then(|s| Some(s.lines().nth(e.line - 1)?.to_owned()));
            (e.rule.unwrap_or("-").to_owned(), e.msg.clone(), line)
        })
        .collect()
}

fn one(body: &str) -> (String, String, Option<String>) {
    let mut all = told(body);
    assert_eq!(all.len(), 1, "{body}: {all:?}");
    all.remove(0)
}

#[test]
fn objects_lists_and_functions_are_compared() {
    for body in [
        "return a === b;",
        "return b !== a && b !== null;",
        "return xs[0] === a || xs === xs.slice();",
        "return f === f;",
        "const g: Listener | null = null; return g === f;",
        "const box = new Box(1); const all = [box]; return all[0] === box;",
        "const m: string | Row = b ?? \"none\"; return m === a;",
        "return new Set([a]).has(a) && new Map([[f, a]]).get(f) === a;",
        "return xs.includes(a) || xs.indexOf(a, 1) > 0 || xs.lastIndexOf(a) > 0;",
        "return new Set<string | Row>([\"a\", a]).has(\"a\");",
        "const s = new Set(xs); return s.union(new Set([a])).size > 1;",
        "return new Map([[xs, 1]]).has(xs);",
        "const m = Map.groupBy(xs, (x) => x); return m.size > 0;",
    ] {
        assert_eq!(told(body), [], "{body}");
    }
}

#[test]
fn a_new_one_is_never_the_same() {
    for (body, what) in [
        ("return a === { id: 1, name: \"a\" };", "object"),
        ("return { id: 1, name: \"a\" } !== a;", "object"),
        ("return xs === [];", "list"),
        ("return xs === [a];", "list"),
        ("return f === ((n) => {});", "function"),
        (
            "const box = new Box(1); return box === new Box(1);",
            "object",
        ),
        ("return new Set(xs).has({ id: 1, name: \"a\" });", "object"),
        (
            "return new Map([[a, 1]]).delete({ id: 1, name: \"a\" });",
            "object",
        ),
    ] {
        let (rule, msg, _) = one(body);
        assert_eq!(rule, "new-is-never-the-same", "{body}: {msg}");
        assert!(
            msg.contains(&format!("makes a new {what}")),
            "{body}: {msg}"
        );
    }
    let (rule, msg, _) = one("return xs.includes({ id: 1, name: \"a\" });");
    assert_eq!(rule, "search-compares-values", "{msg}");
    assert!(msg.contains("`xs.some(x => ...)`"), "{msg}");
}

#[test]
fn what_is_not_compared_says_what_to_write() {
    for (body, want) in [
        (
            "const o: Other = { at: \"\" }; return a === o;",
            "cannot compare Row with Other",
        ),
        ("return a === \"a\";", "cannot compare Row with string"),
        ("return f === a;", "cannot compare"),
    ] {
        let (rule, msg, _) = one(body);
        assert_eq!(rule, "comparable-values", "{body}: {msg}");
        assert!(msg.contains(want), "{body}: {msg}");
    }
    let (_, _, fixed) = one(
        "const d = Temporal.PlainDate.from(\"2026-01-01\"); const e = d.add({ days: 1 }); return d === e;",
    );
    assert!(
        fixed.is_some_and(|l| l.ends_with("return d.equals(e);")),
        "dates have their own"
    );
    let (rule, msg, _) = one("const all = new Set<Temporal.PlainDate>(); return all.size > 0;");
    assert_eq!(rule, "keys-are-values", "{msg}");
}

#[test]
fn object_is_becomes_a_plain_test() {
    for (body, want) in [
        ("return Object.is(a, b);", "return (a === b);"),
        (
            "if (Object.is(a, b)) return true; return false;",
            "if (a === b) return true; return false;",
        ),
        ("return !Object.is(a, b ?? a);", "return !(a === (b ?? a));"),
        (
            "return Object.is(a.id, xs[0]?.id);",
            "return (a.id === (xs[0]?.id));",
        ),
    ] {
        let (rule, _, fixed) = one(body);
        assert_eq!(rule, "known-name", "{body}");
        assert_eq!(fixed.as_deref(), Some(want), "{body}");
    }
    let (_, _, fixed) = one("const x: number = 0.5; return Object.is(x, 0.5);");
    assert_eq!(fixed, None, "`NaN` and `-0` differ there");
}

#[test]
fn a_map_or_a_set_found_by_object_stays_in_the_program() {
    for (ty, want) in [
        ("Set<Row>", "it holds each object once by which one it is"),
        (
            "Map<Row, i64>",
            "its keys are found by which object they are",
        ),
        (
            "Map<Listener, i64>",
            "its keys are found by which object they are",
        ),
        (
            "Set<string | Row>",
            "it holds each object once by which one it is",
        ),
        (
            "{ all: Set<i64[]> }",
            "it holds each object once by which one it is",
        ),
    ] {
        let src = format!("{HEAD}export function main(x: {ty}): void {{}}");
        let Err(e) = tsw::compile(&src) else {
            panic!("{ty} crossed");
        };
        assert_eq!(e.rule, Some("stays-in-program"), "{ty}: {}", e.msg);
        assert!(e.msg.contains(want), "{ty}: {}", e.msg);
    }
}

fn size(src: &str) -> usize {
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{src}: {e:?}"));
    tsw::strip_sites(&out.wasm).len()
}

#[test]
fn a_program_that_compares_no_functions_holds_no_table_of_them() {
    let of = |last: &str| {
        size(&format!(
            "function a(n: i64): i64 {{ return n; }}
function b(n: i64): i64 {{ return n + 1; }}
export function main(n: i64): i64 {{ const fs = [a, b]; let c: i64 = 0; for (const f of fs) {last} return c; }}"
        ))
    };
    let called = of("c += f(n);");
    let compared = of("c += f === a ? 1 : f(n);");
    assert!(
        compared - called > 20 && compared - called < 200,
        "{called} against {compared}"
    );
}
