use tsw::{MapKind, Wit, compile};

fn errors(src: &str) -> Vec<String> {
    let Err(e) = tsw::compile(src) else {
        return vec![];
    };
    e.all()
        .map(|e| format!("{}:{} {}", e.line, e.col, e.rule.unwrap_or("-")))
        .collect()
}

fn refused(src: &str) -> tsw::CompileError {
    tsw::compile(src).err().expect("the program is refused")
}

fn fixed(src: &str) -> String {
    let e = refused(src);
    let fix = e.fix.unwrap_or_else(|| panic!("a fix: {}", e.msg));
    fix.apply(src).expect("the fix is inside the text")
}

fn body(text: &str) -> String {
    format!("export function run(n: i64): i64 {{\n{text}\n  return n;\n}}\n")
}

#[test]
fn a_key_is_something_that_is_found_again() {
    let src = "type P = { x: i64 };
type Key = \"a\" | \"b\";
class C {}
export function run(n: i64, ps: P[]): i64 {
  const a = new Set<P>();
  const b = new Map<i64[], i64>();
  const c = new Map([[{ x: 1 }, 1]]);
  const d = Map.groupBy(ps, (p) => p);
  const e: ReadonlySet<C> = new Set();
  const f = new Set<[i64, i64]>();
  const g = new Map<Key | null, P>();
  const h = new Set<decimal>();
  const i = new Set<Temporal.PlainDate>();
  const j = new Map<RegExp, i64>();
  const k = new Set<string | Temporal.PlainDate>();
  const l = new Set<unknown>();
  return a.size + b.size + c.size + d.size + e.size + f.size + g.size;
}
";
    assert_eq!(
        errors(src),
        [
            "12:13 keys-are-values",
            "13:13 keys-are-values",
            "14:13 keys-are-values",
            "15:13 keys-are-values",
            "16:13 keys-are-values",
        ]
    );
}

#[test]
fn a_field_that_may_be_left_out_is_a_key_when_read() {
    let src = "type Row = { id?: string };
export function run(rows: Row[]): i64 {
  return new Set(rows.map((r) => r.id ?? null)).size;
}
";
    assert_eq!(errors(src), [""; 0]);
}

#[test]
fn an_empty_one_needs_its_types() {
    let src = body("  const m = new Map();\n  const s = new Set();");
    assert_eq!(
        errors(&src),
        ["2:13 write-type-arguments", "3:13 write-type-arguments"]
    );
    assert_eq!(
        refused(&src).msg,
        "cannot tell `K` from the arguments of `new Map`: write the type arguments, `new Map<K, V>(...)`"
    );
    let placed = "type Store = { rows: Map<string, i64>; seen: Set<string> };
function store(): Store {
  return { rows: new Map(), seen: new Set() };
}
export function run(on: boolean): i64 {
  const some: Map<string, i64> | null = on ? new Map() : null;
  return store().rows.size + (some?.size ?? 0);
}
";
    assert_eq!(errors(placed), [""; 0]);
}

#[test]
fn what_is_not_there_is_named() {
    let src = body(
        "  const m = new Map<string, i64>();
  m.push(1);
  m.filter(([, v]) => v > 0);
  m.values().map((v) => v + 1);
  m.length;
  m.table;
  m[\"a\"] = 1;
  const f = m.get;",
    );
    assert_eq!(
        errors(&src),
        [
            "3:3 known-method",
            "4:3 known-method",
            "5:3 known-method",
            "6:3 statement-does-something",
            "7:3 statement-does-something",
            "8:3 known-field",
            "9:13 no-detached-method",
        ]
    );
}

#[test]
fn a_fix_leads_to_what_is_there() {
    let on = |x: &str| {
        body(&format!(
            "  const m = new Map<string, i64>();\n  const x = {x};"
        ))
    };
    for (given, want) in [
        ("m.length", "m.size"),
        (
            "m.values().map((v) => v + n)",
            "[...m.values()].map((v) => v + n)",
        ),
        (
            "m.filter(([, v]) => v > n)",
            "[...m].filter(([, v]) => v > n)",
        ),
        ("Set<i64>([n])", "new Set<i64>([n])"),
        ("new ReadonlySet<i64>([n])", "new Set<i64>([n])"),
    ] {
        assert_eq!(fixed(&on(given)), on(want));
        assert_eq!(errors(&on(want)), [""; 0]);
    }
    let src = "function size(m: Readonly<Map<string, i64>>): i64 {\n  return m.size;\n}\n";
    let want = "function size(m: ReadonlyMap<string, i64>): i64 {\n  return m.size;\n}\n";
    assert_eq!(fixed(src), want);
}

#[test]
fn a_readonly_one_does_not_change() {
    let src = "const STOP = new Set([\"a\"]);
function add(s: Set<string>): void {
  s.add(\"b\");
}
function read(s: ReadonlySet<string>): boolean {
  s.add(\"b\");
  return s.has(\"a\");
}
export function run(): boolean {
  STOP.add(\"b\");
  add(STOP);
  const mine = new Set(STOP);
  add(mine);
  return read(STOP) && read(mine);
}
";
    assert_eq!(
        errors(src),
        [
            "6:3 readonly-no-change",
            "10:3 constants-do-not-change",
            "11:7 readonly-value",
        ]
    );
}

#[test]
fn what_a_readonly_map_holds_is_as_it_was_written() {
    let src = "type P = { x: i64 };
function change(m: ReadonlyMap<string, P>): void {
  const p = m.get(\"a\");
  if (p) p.x = 1;
}
const HELD = new Map<string, P>([[\"a\", { x: 1 }]]);
export function run(): void {
  change(new Map<string, P>());
  const p = HELD.get(\"a\");
  if (p) p.x = 1;
}
";
    assert_eq!(errors(src), ["10:10 readonly-no-change"]);
}

#[test]
fn it_is_made_with_new_and_not_spread_into_an_object() {
    let src = body(
        "  const a: Map<string, i64> = {};
  const b: Set<i64> = { size: 1 };
  const m = new Map<string, i64>();
  const c = { ...m };",
    );
    assert_eq!(
        errors(&src),
        [
            "2:31 new-for-classes",
            "3:23 new-for-classes",
            "5:18 object-spread",
        ]
    );
}

#[test]
fn both_cross_to_the_host_and_a_walk_does_not() {
    let src = "type Row = { tags: Set<string> };
declare function send(s: Set<i64>): void;
export function run(r: Row): Map<string, i64> {
  send(new Set([r.tags.size]));
  return new Map();
}
";
    let iface = compile(src).unwrap_or_else(|e| panic!("{e}")).interface;
    assert_eq!(
        iface.imports[0].func.params[0].ty,
        Wit::Set(Box::new(Wit::S64))
    );
    assert_eq!(
        iface.exports[0].func.result,
        Some(Wit::Map(
            MapKind::Map,
            Box::new(Wit::String),
            Box::new(Wit::S64)
        ))
    );
    let src = "class Row { id: i64 = 0; }
export function all(n: i64): Map<string, Row> {
  return new Map();
}
";
    assert_eq!(errors(src), ["2:28 no-classes-across"]);
    let src = "export function all(m: Map<string, i64>) {
  return m.keys();
}
";
    let e = compile(src).err().expect("a walk stays in the program");
    assert_eq!(e.rule, Some("stays-in-program"), "{e}");
}

#[test]
fn a_program_may_have_types_of_these_names() {
    let src = "type Map<T> = { at: T };
class Set {
  readonly n: i64;
  constructor(n: i64) {
    this.n = n;
  }
}
export function run(n: i64): i64 {
  const m: Map<i64> = { at: n };
  return m.at + new Set(n).n;
}
";
    assert_eq!(errors(src), [""; 0]);
}

#[test]
fn a_constant_one_brings_only_what_reads_it() {
    let size = |src: &str| {
        let wasm = tsw::compile(src).expect("the program compiles").wasm;
        tsw::strip_sites(&wasm).len()
    };
    let held = "const STOP = new Set([\"a\", \"b\"]);\nexport function run(s: string): boolean {\n  return STOP.has(s);\n}\n";
    let made = "export function run(s: string): boolean {\n  const stop = new Set([\"a\", \"b\"]);\n  return stop.has(s);\n}\n";
    assert!(size(held) + 1500 < size(made));
}

#[test]
fn a_list_of_two_maps_with_other_key_types_is_refused() {
    for (one, other) in [
        ("Map<string, i64>", "Map<\"a\" | \"b\", i64>"),
        ("Set<string>", "Set<\"a\">"),
        ("Record<string, i64[]>", "Record<`${i64}-${i64}`, i64[]>"),
        ("Temporal.PlainDate", "Temporal.PlainTime"),
    ] {
        let src = format!(
            "export function run(a: {one}, b: {other}): i64 {{ const c = [a, b]; return c.length; }}\n"
        );
        let e = refused(&src);
        assert_eq!(e.rule, Some("type-mismatch"), "{e}");
        assert!(e.msg.contains("share one type"), "{e}");
    }
    let e = refused(
        "type A = { readonly next: A | null; readonly v: 1 | 2 };
type B = { readonly next: B | null; readonly v: 3 };
export function run(a: A, b: B): i64 { const c = [a, b]; return c.length; }
",
    );
    assert_eq!(e.rule, Some("type-mismatch"), "{e}");
}
