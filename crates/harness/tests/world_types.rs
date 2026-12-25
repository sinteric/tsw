use tsw::{Field, Wit, World, WorldType};

const RUN: &str = "export function run(): void {}\n";

fn parse(text: &str) -> World {
    World::parse(text).expect("parses")
}

fn fits(src: &str, w: &World) {
    if let Err(e) = tsw::compile_for(src, w) {
        panic!("{e} for:\n{src}");
    }
}

#[test]
fn a_record_is_declared_by_its_name() {
    let w = parse(
        "world app { record row { a: s64, b: string } import show: func(r: row); export run: func(); }",
    );
    let d = w.declarations();
    assert_eq!(
        d,
        "type row = { a: i64; b: string };\ndeclare function show(r: Readonly<row>): void;\nexport declare function run(): void;\n"
    );
    fits(RUN, &w);
    assert_eq!(
        World::from_declarations(&d)
            .expect("reads back")
            .declarations(),
        d
    );
}

#[test]
fn a_nested_record_is_declared_after_the_one_it_holds() {
    let w = parse(
        "world app { record pt { x: s64 } record seg { a: pt, b: list<pt> } import link: func(s: seg) -> option<pt>; export run: func(); }",
    );
    let d = w.declarations();
    assert_eq!(
        d,
        "type pt = { x: i64 };\ntype seg = { a: pt; b: pt[] };\ndeclare function link(s: Readonly<seg>): pt | null;\nexport declare function run(): void;\n"
    );
    fits(RUN, &w);
    assert_eq!(
        World::from_declarations(&d)
            .expect("reads back")
            .declarations(),
        d
    );
}

#[test]
fn an_enum_is_declared_as_a_string_union() {
    let w = parse(
        "world app { enum color { red, green } import apply: func(c: color) -> list<color>; export run: func(); }",
    );
    let d = w.declarations();
    assert_eq!(
        d,
        "type color = \"red\" | \"green\";\ndeclare function apply(c: color): color[];\nexport declare function run(): void;\n"
    );
    fits("export function run(): void {\n  apply(\"red\");\n}\n", &w);
}

#[test]
fn a_generic_handle_names_its_record() {
    let w = parse(
        "world app { record row { a: s64 } resource Cell<T> { get: func() -> T; } import useRow: func(s: Cell<row>); import useRows: func(s: Cell<list<row>>); export run: func(); }",
    );
    assert_eq!(
        w.import("useRow").expect("has useRow").params[0].ty,
        Wit::Handle("Cell<row>".to_owned())
    );
    assert_eq!(
        w.import("useRows").expect("has useRows").params[0].ty,
        Wit::Handle("Cell<row[]>".to_owned())
    );
    let d = w.declarations();
    assert!(
        d.contains("declare function useRow(s: Cell<row>): void;"),
        "{d}"
    );
    fits(RUN, &w);
    assert_eq!(
        World::from_declarations(&d)
            .expect("reads back")
            .declarations(),
        d
    );
}

#[test]
fn a_list_of_options_is_written_in_parentheses() {
    let w = parse(
        "world app { variant src { value(string), num(s64) } import srcs: func() -> list<option<string>>; import one: func(x: src); import many: func(xs: list<src>); export run: func(); }",
    );
    let d = w.declarations();
    assert!(d.contains("srcs(): (string | null)[]"), "{d}");
    assert!(d.contains("one(x: Readonly<src>)"), "{d}");
    assert!(d.contains("many(xs: readonly Readonly<src>[])"), "{d}");
    assert_eq!(
        World::from_declarations(&d)
            .expect("reads back")
            .declarations(),
        d
    );
}

#[test]
fn a_generic_import_serves_the_script() {
    let w = parse(
        "world app { resource Cell<T> { get: func() -> T; set: func(v: T); } import cell<T>: func(key: string, v: T) -> Cell<T>; import later: func(f: func(n: s64) -> s64); export run: func(); }",
    );
    let d = w.declarations();
    fits(RUN, &w);
    assert_eq!(
        World::from_declarations(&d)
            .expect("reads back")
            .declarations(),
        d
    );
    let uses = "export function run(): void {\n  const s = cell<row>(\"k\", { a: 1 });\n  s.set({ a: s.get().a + 1 });\n  later((n) => n + 1);\n}\n";
    let w = World {
        types: vec![WorldType::plain(
            "row",
            Wit::Record(vec![Field::new("a", Wit::S64)]),
        )],
        ..w
    };
    fits(uses, &w);
}

#[test]
fn nullable_numbers_fit_as_fields_and_elements() {
    let w = parse(
        "world app { record item { count: option<s64>, done: option<bool> } import items: func() -> list<item>; import ws: func(xs: list<option<f64>>) -> list<option<s64>>; export run: func(); }",
    );
    let d = w.declarations();
    assert!(
        d.contains("type item = { count: i64 | null; done: boolean | null };"),
        "{d}"
    );
    assert!(
        d.contains("ws(xs: readonly (f64 | null)[]): (i64 | null)[]"),
        "{d}"
    );
    fits(RUN, &w);
    assert_eq!(
        World::from_declarations(&d)
            .expect("reads back")
            .declarations(),
        d
    );
}
