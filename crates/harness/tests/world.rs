use tsw::{Wit, World, WorldExport};

const WORLD: &str = "
world app {
  import log: func(s: string);
  record row { id: s64, name: string }
  enum tone { quiet, loud }
  resource doc;
  type rows = list<row>;
  export total: func(n: s64) -> s64;
  export fetch: async func(k: s64) -> option<string>;
  export pick: func(xs: rows, t: tone, d: borrow<doc>) -> bool;
  export tick: func();
}
";

fn world() -> World {
    World::parse(WORLD).expect("parses")
}

fn fails(src: &str, w: &World) -> tsw::CompileError {
    match tsw::compile_for(src, w) {
        Ok(_) => panic!("compiled:\n{src}"),
        Err(e) => e,
    }
}

#[test]
fn parse_reads_exports_and_types() {
    let w = world();
    let row = Wit::Record(vec![
        ("id".to_owned(), Wit::S64),
        ("name".to_owned(), Wit::String),
    ]);
    assert_eq!(
        w.exports,
        vec![
            WorldExport {
                name: "total".to_owned(),
                params: vec![Wit::S64],
                result: Some(Wit::S64),
                is_async: false,
            },
            WorldExport {
                name: "fetch".to_owned(),
                params: vec![Wit::S64],
                result: Some(Wit::Option(Box::new(Wit::String))),
                is_async: true,
            },
            WorldExport {
                name: "pick".to_owned(),
                params: vec![
                    Wit::List(Box::new(row)),
                    Wit::Enum(
                        "tone".to_owned(),
                        vec!["quiet".to_owned(), "loud".to_owned()]
                    ),
                    Wit::Handle("doc".to_owned()),
                ],
                result: Some(Wit::Bool),
                is_async: false,
            },
            WorldExport {
                name: "tick".to_owned(),
                params: vec![],
                result: None,
                is_async: false,
            },
        ]
    );
}

#[test]
fn parse_reports_what_it_cannot_read() {
    for (text, want) in [
        (
            "world a { export f: func() -> u8; }",
            "the world uses `u8` before it defines it",
        ),
        (
            "world a { variant v { x } }",
            "the world has `variant`, which tsw does not read",
        ),
        (
            "world a { export f: func() }",
            "the world has `}` where `;` goes",
        ),
        ("world a { export f: func();", "the world ends too early"),
        (
            "world a { } world b { }",
            "the world has `world` after its end",
        ),
    ] {
        assert_eq!(World::parse(text).expect_err(text), want, "{text}");
    }
}

const SMALL: &str = "
world app {
  export total: func(n: s64) -> s64;
  export fetch: async func(k: s64) -> s64;
}
";

const FETCH: &str = "declare function loadNum(k: i64): Promise<i64>;

export async function fetch(k: i64): Promise<i64> {
  const v = await loadNum(k);
  return v;
}
";

#[test]
fn a_program_that_matches_compiles() {
    let w = World::parse(SMALL).expect("parses");
    let src = format!("{FETCH}\nexport function total(n: i64): i64 {{\n  return n + 1;\n}}\n");
    let out = tsw::compile_for(&src, &w).expect("compiles");
    assert!(out.interface.export("total").is_some());
    assert!(out.interface.export("fetch").is_some());
    tsw::compile(&src).expect("compiles with no world");
}

#[test]
fn a_missing_export_is_named() {
    let w = World::parse(SMALL).expect("parses");
    let e = fails(FETCH, &w);
    assert_eq!(e.rule, Some("export-matches-world"));
    assert_eq!(
        e.msg,
        "the host calls `total` as (a0: i64) => i64: add `export function total(...)`"
    );
}

#[test]
fn an_extra_export_gets_a_fix() {
    let w = World::parse(SMALL).expect("parses");
    let src = format!(
        "{FETCH}\nexport function total(n: i64): i64 {{\n  return n;\n}}\n\nexport function more(n: i64): i64 {{\n  return n;\n}}\n"
    );
    let e = fails(&src, &w);
    assert_eq!(e.rule, Some("export-matches-world"));
    assert_eq!(
        e.msg,
        "the host does not call `more`: its world has no export by that name, so drop `export`"
    );
    let fixed = e.fix.expect("has a fix").apply(&src);
    assert!(fixed.contains("\nfunction more("));
    tsw::compile_for(&fixed, &w).expect("fix compiles");
}

#[test]
fn async_where_the_host_wants_sync() {
    let w = World::parse(SMALL).expect("parses");
    let src = format!(
        "{FETCH}\nexport async function total(n: i64): Promise<i64> {{\n  const v = await loadNum(n);\n  return v;\n}}\n"
    );
    let e = fails(&src, &w);
    assert_eq!(e.line, 8);
    assert!(
        e.msg
            .starts_with("`total` is async, but the host calls it as (a0: i64) => i64")
    );
}

#[test]
fn sync_where_the_host_waits() {
    let w = World::parse(SMALL).expect("parses");
    let src = "export function total(n: i64): i64 {
  return n;
}

export function fetch(k: i64): i64 {
  return k;
}
";
    let e = fails(src, &w);
    assert_eq!(
        e.msg,
        "the host calls `fetch` as (a0: i64) => Promise<i64> and waits for it: declare it `export async function fetch(...): Promise<...>`"
    );
}

#[test]
fn a_type_mismatch_shows_both_shapes() {
    let w = World::parse(SMALL).expect("parses");
    let src = format!("{FETCH}\nexport function total(n: f64): i64 {{\n  return 1;\n}}\n");
    let e = fails(&src, &w);
    assert_eq!(
        e.msg,
        "the host calls `total` as (a0: i64) => i64, but it is (a0: f64) => i64"
    );
    let src = "declare function loadNum(k: i64): Promise<i64>;\n\nexport async function fetch(k: i64): Promise<string> {\n  const v = await loadNum(k);\n  return \"x\";\n}\n\nexport function total(n: i64): i64 {\n  return n;\n}\n";
    let e = fails(src, &w);
    assert_eq!(
        e.msg,
        "the host calls `fetch` as (a0: i64) => Promise<i64>, but it is (a0: i64) => Promise<string>"
    );
}

#[test]
fn records_and_lists_match_by_shape() {
    let w = World::parse(
        "world app {
  record item { id: s64, tags: list<string> }
  export first: func(xs: list<item>) -> option<item>;
}",
    )
    .expect("parses");
    let src = "type Item = { id: i64; tags: string[] };

export function first(xs: Item[]): Item | null {
  if (xs.length === 0) {
    return null;
  }
  return xs[0];
}
";
    tsw::compile_for(src, &w).expect("compiles");
}

#[test]
fn only_the_entry_file_is_checked() {
    let w = World::parse(SMALL).expect("parses");
    let files = [
        (
            "main.ts",
            "import { inc } from \"./lib.ts\";\ndeclare function loadNum(k: i64): Promise<i64>;\n\nexport function total(n: i64): i64 {\n  return inc(n);\n}\n\nexport async function fetch(k: i64): Promise<i64> {\n  const v = await loadNum(k);\n  return v;\n}\n",
        ),
        (
            "lib.ts",
            "export function inc(n: i64): i64 {\n  return n + 1;\n}\n",
        ),
    ];
    let read = |p: &str| {
        files
            .iter()
            .find(|(n, _)| *n == p)
            .map(|(_, s)| (*s).to_owned())
    };
    tsw::compile_files_for("main.ts", &read, &w).expect("compiles");
    let w = World::parse("world app { export total: func(n: s64) -> s64; }").expect("parses");
    let e = match tsw::compile_files_for("main.ts", &read, &w) {
        Ok(_) => panic!("compiled"),
        Err(e) => e,
    };
    assert_eq!(e.file.as_deref(), Some("main.ts"));
    assert!(e.msg.starts_with("the host does not call `fetch`"));
}
