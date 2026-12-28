use tsw::{Wit, compile};

fn errors(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}", e.line, e.col, e.rule.unwrap_or("-")))
        .collect()
}

fn message(src: &str) -> String {
    tsw::compile(src).err().expect("the program is refused").msg
}

const FIRST: &str = "function first<K, V>(all: readonly (readonly [K, V])[]): V | null {
  return all[0]?.[1] ?? null;
}
";

fn with_first(body: &str) -> String {
    format!("{FIRST}export function run(n: i64): i64 {{\n{body}\n}}\n")
}

#[test]
fn a_tuple_holds_as_many_values_as_its_type_names() {
    let src = "export function run(n: i64): i64 {
  const a: [i64, string] = [n];
  const b: [i64, string] = [n, \"x\", 3];
  const c: [i64, string] = [n, 4];
  const xs = [n, n];
  const d: [i64, i64] = [...xs];
  const e: [i64, string] = { a: n };
  return 1;
}
";
    assert_eq!(
        errors(src),
        [
            "2:28 tuple-values",
            "3:28 tuple-values",
            "4:32 type-mismatch",
            "6:26 tuple-values",
            "7:28 tuple-values",
        ]
    );
}

#[test]
fn a_value_of_a_tuple_is_set_by_a_number_written_in_place() {
    let src = "export function run(n: i64): i64 {
  const t: [i64, string] = [n, \"x\"];
  const a = t[n];
  const b = t[2];
  const c = t[-1];
  t[2] = 5;
  t[n] = 5;
  return t[0] + t[1].length + t.length;
}
";
    assert_eq!(
        errors(src),
        [
            "4:13 tuple-index",
            "5:13 tuple-index",
            "6:3 tuple-index",
            "7:5 tuple-index",
        ]
    );
}

#[test]
fn a_tuple_keeps_its_values_in_their_places() {
    let src = "export function run(n: i64): i64 {
  const t: [i64, i64] = [n, 2];
  t.push(3);
  t.sort((a, b) => a - b);
  const [c, d, ...e] = t;
  const f = { ...t };
  const g: i64[] = t;
  const h = [...t];
  const i = h as [i64, i64];
  return 1;
}
";
    let all = errors(src);
    let lines: Vec<&str> = all.iter().map(|e| &e[..1]).collect();
    assert_eq!(lines, ["3", "4", "5", "6", "7", "9"], "{all:?}");
}

#[test]
fn a_readonly_tuple_does_not_change() {
    let src = "type Row = { n: i64 };
export function run(n: i64): i64 {
  const t: [i64, Row] = [n, { n }];
  const kept: readonly [i64, Row] = t;
  kept[1].n = 5;
  kept[0] = 5;
  const back: [i64, Row] = kept;
  return kept[0];
}
";
    assert_eq!(
        errors(src),
        ["6:3 readonly-no-change", "7:28 type-mismatch"]
    );
    assert!(message(src).ends_with(
        "copy it into a local, `const copy: [i64, Row] = [kept[0], kept[1]];`, and change the copy"
    ));
}

#[test]
fn a_list_of_mixed_values_names_the_tuple_to_write() {
    let src = "export function run(n: i64): i64 {
  const all = [1, 2].map((x) => [{ a: x }, { b: x }]);
  return all.length;
}
";
    assert_eq!(errors(src), ["2:44 type-mismatch"]);
    assert!(message(src).ends_with("write that type, `[{ a: i64 }, { b: i64 }]`"));
}

#[test]
fn a_generic_function_finds_the_types_of_a_tuple() {
    for body in [
        "return first([[\"a\", n], [\"b\", 2]]) ?? 0;",
        "return first([[\"a\", null], [\"b\", n]]) ?? 0;",
        "return first([1, 2].map((x) => [`${x}`, x])) ?? 0;",
        "return first([1, 2].map((x) => { if (x > n) return [\"a\", x]; return [\"b\", n]; })) ?? 0;",
        "return first(n > 0 ? [[\"a\", n]] : [[\"b\", 1]]) ?? 0;",
        "const x: number | null = first([[\"a\", 1], [\"b\", 2]]);\nreturn x === null ? 0 : 1;",
        "const x = first([[\"a\", 1], [\"b\", 2.5]]);\nreturn (x ?? 0) > 1.5 ? 0 : 1;",
        "const x = first<string, i64 | null>([[\"a\", null]]);\nreturn x ?? 1;",
    ] {
        assert_eq!(errors(&with_first(body)), Vec::<String>::new(), "{body}");
    }
    for (body, want) in [
        (
            "return first([[\"a\", n], [\"b\", \"c\"]]);",
            "5:25 type-mismatch",
        ),
        (
            "const x = first([]);\nreturn 0;",
            "5:11 write-type-arguments",
        ),
        (
            "const x = first([[\"a\", null]]);\nreturn 0;",
            "5:17 null-with-a-type",
        ),
        (
            "const x = first([[\"a\", 1, 2]]);\nreturn 0;",
            "5:18 tuple-values",
        ),
    ] {
        assert_eq!(errors(&with_first(body)), [want], "{body}");
    }
}

#[test]
fn a_list_checked_twice_leaves_no_function_behind() {
    let short =
        "const f = first([[\"a\", (x: i64) => x + 1], [\"b\", null]]);\nreturn f?.(n) ?? 0;";
    let long = "const f = first<string, ((x: i64) => i64) | null>([[\"a\", (x: i64) => x + 1], [\"b\", null]]);\nreturn f?.(n) ?? 0;";
    let size = |body: &str| {
        let out = tsw::compile(&with_first(body)).expect("the program compiles");
        tsw::strip_sites(&out.wasm).len()
    };
    assert_eq!(size(short), size(long));
}

#[test]
fn as_const_makes_a_tuple_of_values_with_types_of_their_own() {
    let src = "const CODES = [[\"ok\", 200], [\"missing\", 404]] as const;
const ONE = [\"a\", 1] as const;
export function run(n: i64): i64 {
  let sum = n;
  for (const [text, code] of CODES) sum += code + text.length;
  const name: \"a\" | \"b\" = ONE[0];
  return sum + ONE[1] + ONE.length;
}
";
    assert_eq!(errors(src), Vec::<String>::new());
}

#[test]
fn a_tuple_crosses_to_the_host() {
    let src = "declare function give(p: [i64, string | null]): void;
export function take(rows: [string, i64][]): [i64, boolean] {
  give([rows.length, null]);
  return [1, true];
}
";
    let iface = compile(src).unwrap_or_else(|e| panic!("{e}")).interface;
    let given = Wit::Tuple(vec![Wit::S64, Wit::Option(Box::new(Wit::String))]);
    assert_eq!(iface.imports[0].func.params[0].ty, given);
    let row = Wit::Tuple(vec![Wit::String, Wit::S64]);
    assert_eq!(iface.exports[0].func.params[0].ty, Wit::List(Box::new(row)));
    assert_eq!(
        iface.exports[0].func.result,
        Some(Wit::Tuple(vec![Wit::S64, Wit::Bool]))
    );
    let own = "class Row { id: i64 = 0; }
export function take(row: [i64, Row]): void {}
";
    assert_eq!(errors(own), ["2:22 no-classes-across"]);
}
