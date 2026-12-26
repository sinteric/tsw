const HEAD: &str = "class Point {
  x: i64 = 0;
}
type Holder = { at: Point; n: i64 };
type Fine = { a: i64; b?: string };
function run(text: string, m: Map<string, i64>, s: Set<i64>, p: Point, d: Fine | null, n?: i64): void {
";

const TAIL: &str = "
}
export function go(): void {
  run(\"\", new Map<string, i64>(), new Set<i64>(), new Point(), null);
}
";

fn errors(line: &str) -> Vec<(usize, &'static str, String)> {
    let src = format!("{HEAD}{line}{TAIL}");
    let Err(e) = tsw::compile(&src) else {
        return vec![];
    };
    e.all()
        .map(|e| (e.col, e.rule.unwrap_or("-"), e.msg.clone()))
        .collect()
}

fn size(src: &str) -> usize {
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e:?}"));
    tsw::strip_sites(&out.wasm).len()
}

#[test]
fn a_text_is_read_against_a_written_type() {
    for (line, col, says) in [
        (
            "const a = parseJson(text);",
            11,
            "`parseJson<Settings>(text)`",
        ),
        (
            "const a = JSON.parse(text);",
            11,
            "`parseJson<Settings>(text)`",
        ),
        (
            "const a = JSON.parse(text) as Fine;",
            11,
            "`parseJson<Fine>(text)`",
        ),
        (
            "const a = parseJson<Fine, Holder>(text);",
            11,
            "`parseJson<Settings>(text)`",
        ),
    ] {
        let all = errors(line);
        assert_eq!(all.len(), 1, "{line} {all:?}");
        assert_eq!((all[0].0, all[0].1), (col, "json-needs-type"), "{line}");
        assert!(all[0].2.contains(says), "{line} {}", all[0].2);
    }
    let src = "type Fine = { a: i64 };\nexport function run(text: string): boolean {\n  const a = JSON.parse(text) as Fine;\n  return a.ok;\n}\n";
    let e = tsw::compile(src).err().expect("the program is refused");
    let fixed = e.fix.expect("a fix").apply(src).expect("it fits");
    assert!(
        fixed.contains("const a = parseJson<Fine>(text);"),
        "{fixed}"
    );
    tsw::compile(&fixed).expect("the fixed program compiles");
}

#[test]
fn a_type_without_a_form_in_json_is_refused() {
    for (line, col, says) in [
        ("JSON.stringify(m);", 16, "`Object.fromEntries(m)`"),
        (
            "JSON.stringify({ inner: [s] });",
            16,
            "`inner[0]` is Set<i64>",
        ),
        ("JSON.stringify(p);", 16, "Point has no form in JSON"),
        (
            "JSON.stringify((x: i64) => x);",
            16,
            "(i64) => i64 has no form",
        ),
        ("JSON.stringify(n);", 16, "`x ?? null`"),
        ("JSON.stringify(/a/);", 16, "`x.source`"),
        ("JSON.stringify(new Error(text));", 16, "its `message`"),
        (
            "const a = parseJson<Map<string, i64>>(text);",
            21,
            "a `Record`",
        ),
        (
            "const a = parseJson<Holder[]>(text);",
            21,
            "`[0].at` is Point",
        ),
        (
            "const a = parseJson<unknown>(text);",
            21,
            "unknown has no form",
        ),
    ] {
        let line = if line.starts_with("const") {
            line.to_owned()
        } else {
            format!("const t = {line}")
        };
        let col = if line.starts_with("const t") {
            col + 10
        } else {
            col
        };
        let all = errors(&line);
        assert_eq!(all.len(), 1, "{line} {all:?}");
        assert_eq!((all[0].0, all[0].1), (col, "json-types"), "{line}");
        assert!(all[0].2.contains(says), "{line} {}", all[0].2);
    }
}

#[test]
fn other_calls_are_refused() {
    for (line, rule) in [
        ("const a = JSON.stringify(d, [\"a\"]);", "argument-count"),
        ("const a = JSON.stringify(d, null, 2, 3);", "argument-count"),
        (
            "const a = JSON.stringify(d, null, 1.5);",
            "no-mixed-numbers",
        ),
        ("const a = JSON.rawJSON(text);", "known-name"),
        ("const a = parseJson<Fine>(text).value;", "check-kind-first"),
        ("const a = parseJson<Fine>(5);", "type-mismatch"),
        ("const a = JSON.stringify;", "no-detached-method"),
    ] {
        let all = errors(line);
        assert_eq!(all.len(), 1, "{line} {all:?}");
        assert_eq!(all[0].1, rule, "{line}");
    }
}

#[test]
fn a_module_holds_only_the_parts_it_uses() {
    let head = "type Row = { id: i64; name: string; tags: string[] };\n";
    let none = size(&format!(
        "{head}export function f(r: Row): string {{\n  return r.name;\n}}\n"
    ));
    let write = size(&format!(
        "{head}export function f(r: Row): string {{\n  return JSON.stringify(r);\n}}\n"
    ));
    let read = size(&format!(
        "{head}export function f(t: string): string {{\n  const r = parseJson<Row>(t);\n  return r.ok ? r.value.name : r.error;\n}}\n"
    ));
    assert!(write - none < 6_000, "{none} {write}");
    assert!(read - none < 20_000, "{none} {read}");
}

#[test]
fn a_program_cannot_take_the_name_parse_json() {
    let src = "function parseJson(text: string): i64 {\n  return text.length;\n}\nexport function f(t: string): i64 {\n  return parseJson(t);\n}\n";
    let e = tsw::compile(src).err().map(|e| e.rule);
    assert_eq!(e, Some(Some("one-definition")));
}
