use tsw::{Item, Output, Wit, World};

fn build(src: &str) -> Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

fn shown(out: &Output, item: &Item) -> String {
    let func = Wit::Func(Box::new(item.func.clone()));
    format!("{}{}", item.name, out.interface.ts_type(&func))
}

fn export<'o>(out: &'o Output, name: &str) -> &'o Item {
    out.interface
        .export(name)
        .unwrap_or_else(|| panic!("no export {name}"))
}

const MAIL: &str = r#"
type Mail = { id: i64; from: string; state: State };
type State = "new" | "read" | "archived";
type Found = { kind: "none" } | { kind: "one"; mail: Mail };
interface Page<T> { rows: T[]; next: i64 | null }
type Held<T> = { kind: "empty" } | { kind: "full"; value: T };
type Only = { inside: i64 };

declare function load(query: string, limit: i64): Promise<Mail[]>;
declare function save(mail: Mail): void;

export async function list(state: State, { inside: a }: Only, b: i64): Promise<Page<Mail>> {
  const all = await load(state, a + b);
  return { rows: all.filter((m) => m.state === state), next: null };
}
export function find(id: i64, or: Found): Found { return id > 0 ? or : { kind: "none" }; }
export function hold(m: Mail): Held<Page<i64>> {
  save(m);
  return { kind: "full", value: { rows: [m.id], next: 3 } };
}
export function plain(at: { x: i64; y: i64 }, how: State): string { return how; }
"#;

#[test]
fn an_export_keeps_its_parameter_names_and_its_types_names() {
    let out = build(MAIL);
    let of = |n: &str| shown(&out, export(&out, n));
    assert_eq!(
        of("list"),
        "list(state: State, a: Only, b: i64) => Promise<Page<Mail>>"
    );
    assert_eq!(of("find"), "find(id: i64, or: Found) => Found");
    assert_eq!(of("hold"), "hold(m: Mail) => Held<Page<i64>>");
    assert_eq!(
        of("plain"),
        "plain(at: { x: i64; y: i64 }, how: State) => string"
    );
    let load = out.interface.import("load").expect("load");
    assert_eq!(
        shown(&out, load),
        "load(query: string, limit: i64) => Promise<Mail[]>"
    );
}

#[test]
fn the_types_read_back_as_a_worlds() {
    let out = build(MAIL);
    let names: Vec<&str> = out.interface.types.iter().map(|t| &*t.name).collect();
    assert_eq!(names, ["State", "Mail", "Only", "Page", "Found", "Held"]);
    let world = World {
        types: out.interface.types.clone(),
        ..World::default()
    };
    let text = world.declarations();
    let read = World::from_declarations(&text).expect("reads");
    assert_eq!(read, world, "{text}");
}

#[test]
fn a_program_for_a_world_names_the_worlds_types() {
    let text = "type Row = { id: i64; name: string };\ntype Pair<T> = { a: T; b: T };\ndeclare function rows(limit: i64): Row[];\nexport * from \"app\";\n";
    let world = World::from_declarations(text).expect("reads");
    let src = "export function firstTwo(): Pair<Row> | null {\n  const all = rows(2);\n  const a = all[0];\n  const b = all[1];\n  return a && b ? { a, b } : null;\n}\n";
    let out = tsw::compile_for(src, &world).expect("compiles");
    assert_eq!(out.interface.types, world.types);
    assert_eq!(
        shown(&out, export(&out, "firstTwo")),
        "firstTwo() => Pair<Row> | null"
    );
}

const REACH: &str = r#"
type Row = { id: i64; name: string };
type Watch = { run: (id: i64) => void };
declare class Doc { title(): string; rename(to: string): void; }
declare namespace db { function open(id: i64): Doc; }
declare function read(id: i64): Row;
declare function fetchRow(id: i64): Promise<Row>;
declare function save(row: Row): void;
declare function remove(id: i64): void;
declare function later(f: (row: Row) => void): void;
declare function picked(): (id: i64) => void;
declare function never(): void;

function one(id: i64): Row { return read(id); }
function two(id: i64): Row { return one(id); }
class Store {
  readonly first: Row;
  constructor(id: i64) { this.first = two(id); }
  put(): void { save(this.first); }
}
function twice(f: (id: i64) => i64): i64 { return f(1) + f(2); }

function through(f: (g: (id: i64) => i64) => i64): i64 { return f((id) => id + 1); }

export function pure(x: i64): i64 { return twice((k) => k * x); }
export function inside(x: i64): i64 { return through((g) => g(x)); }
export function counts(): i64 { return twice((id) => read(id).id); }
export function reads(id: i64): string { return two(id).name; }
export function made(id: i64): i64 { return new Store(id).first.id; }
export function puts(id: i64): void { new Store(id).put(); }
export function each(ids: i64[]): void { ids.forEach(remove); }
export function kept(id: i64): void { later((row) => { if (row.id === id) { save(row); } }); }
export function docs(id: i64): string { const d = db.open(id); const t = d.title(); drop(d); return t; }
export async function waits(id: i64): Promise<Row> {
  try { return await fetchRow(id); } catch (e) { return one(id); }
}
export function gives(): Watch { return { run: (id) => { remove(id); } }; }
export function takes(w: Watch): void { w.run(1); }
export function picks(): void { const f = picked(); f(3); }
"#;

#[test]
fn an_export_names_the_host_functions_it_can_reach() {
    let out = build(REACH);
    let hosts = |n: &str| export(&out, n).hosts.join(", ");
    assert_eq!(hosts("pure"), "");
    assert_eq!(hosts("inside"), "", "a function value that stays inside");
    assert_eq!(hosts("counts"), "read");
    assert_eq!(hosts("reads"), "read");
    assert_eq!(hosts("made"), "read");
    assert_eq!(hosts("puts"), "read, save");
    assert_eq!(hosts("each"), "remove");
    assert_eq!(hosts("kept"), "later, save");
    assert_eq!(
        hosts("docs"),
        "[method]Doc.title, [resource-drop]Doc, db.open"
    );
    assert_eq!(hosts("waits"), "fetchRow, read");
    assert_eq!(hosts("gives"), "remove");
}

#[test]
fn a_function_that_comes_in_may_be_one_the_program_gave_out() {
    let out = build(REACH);
    let hosts = |n: &str| export(&out, n).hosts.join(", ");
    let value = "[call-host](a: i64) => void";
    assert_eq!(hosts("takes"), format!("{value}, remove"));
    assert_eq!(hosts("picks"), format!("{value}, picked, remove"));
    assert_eq!(hosts("[call](a: i64) => void"), format!("{value}, remove"));
    assert!(out.interface.imports.iter().all(|i| i.hosts.is_empty()));
}
