const TYPES: &str = "type Menu = { title: string; items: string[] };
type Fixed = { title: string; items: readonly string[] };
type Row = { id: i64; tags: string[] };
const ITEMS: string[] = [\"a\"];
const BASE: Row = { id: 1, tags: [\"b\"] };
function size(m: Readonly<Menu>): i64 { return m.items.length; }
function read(f: () => Readonly<Row>): i64 { return f().id; }
function made(f: () => Row): i64 { return f().id; }
function given(f: (r: Row) => i64): i64 { return f({ id: 1, tags: [] }); }
function shown(f: (r: Readonly<Row>) => i64): i64 { return f(BASE); }
";

fn compiled(body: &str) -> Result<(), tsw::CompileError> {
    tsw::compile(&format!("{TYPES}{body}\n")).map(|_| ())
}

fn refused(body: &str, rule: &str, part: &str) {
    let e = compiled(body).expect_err(body);
    assert_eq!(e.rule, Some(rule), "{body}: {e}");
    assert!(e.to_string().contains(part), "{body}: {e}");
}

#[test]
fn a_list_written_readonly_goes_only_where_the_type_says_so() {
    let written = "goes only to a type written with it";
    refused(
        "export function f(xs: readonly string[]): i64 { return size({ title: \"\", items: xs }); }",
        "readonly-value",
        written,
    );
    refused(
        "export function f(b: boolean, xs: readonly string[]): i64 { return size({ title: \"\", items: b ? xs : ITEMS }); }",
        "readonly-value",
        written,
    );
    refused(
        "export function f(k: Fixed): i64 { return size(k); }",
        "type-mismatch",
        "write it readonly in Menu too, or copy it",
    );
    refused(
        "export function f(k: Fixed): i64 { return size({ ...k, title: \"x\" }); }",
        "object-spread",
        "the spread gives `items` as readonly string[]",
    );
    refused(
        "export function f(xs: readonly string[]): i64 { const m = { title: \"\", items: xs }; return size(m); }",
        "type-mismatch",
        "write it readonly in Menu too, or copy it",
    );
}

#[test]
fn a_literal_for_a_readonly_place_takes_readonly_values() {
    for body in [
        "export function f(): i64 { return size({ title: \"\", items: ITEMS }); }",
        "export function f(): i64 { const m: Readonly<Menu> | null = { title: \"\", items: ITEMS }; return m === null ? 0 : size(m); }",
        "export function f(k: Fixed): i64 { const m: Fixed = { ...k, title: \"\" }; return m.items.length; }",
    ] {
        compiled(body).unwrap_or_else(|e| panic!("{body}: {e}"));
    }
    refused(
        "export function f(): i64 { const m: Menu = { title: \"\", items: ITEMS }; return m.items.length; }",
        "readonly-value",
        "could be changed",
    );
}

#[test]
fn a_function_fits_when_it_reads_no_more_and_gives_no_less() {
    for body in [
        "export function f(): i64 { const g: () => Row = () => ({ id: 1, tags: [] }); return read(g); }",
        "function base(): Readonly<Row> { return BASE; }\nexport function f(): i64 { return read(base); }",
        "export function f(): i64 { const g: (r: Readonly<Row>) => i64 = (r) => r.id; return given(g) + shown(g); }",
        "export function f(): i64 { return given((r: Readonly<Row>) => r.id); }",
        "export function f(): i64 { return shown((r: Row) => r.id); }",
        "function first(r: Row): i64 { return r.id; }\nexport function f(): i64 { return shown(first); }",
    ] {
        compiled(body).unwrap_or_else(|e| panic!("{body}: {e}"));
    }
    for body in [
        "function base(): Readonly<Row> { return BASE; }\nexport function f(): i64 { return made(base); }",
        "export function f(): i64 { return shown((r: Row) => { r.id = 2; return r.id; }); }",
        "function first(r: Row): i64 { r.id = 2; return r.id; }\nexport function f(): i64 { return shown(first); }",
        "export function f(): i64 { const g: () => Readonly<Row> = () => BASE; return made(g); }",
        "export function f(): i64 { return shown((r) => { r.id = 2; return 1; }); }",
    ] {
        assert!(compiled(body).is_err(), "{body}");
    }
}
