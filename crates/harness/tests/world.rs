use tsw::{Field, Wit, World, WorldExport};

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
        Field::new("id", Wit::S64),
        Field::new("name", Wit::String),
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
                        Some("tone".to_owned()),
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
            "world a { export f: func() -> char; }",
            "the world uses `char` before it defines it",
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
  import loadNum: async func(k: s64) -> s64;
  export total: func(n: s64) -> s64;
  export fetch: async func(k: s64) -> s64;
}
";

const FETCH: &str = "export async function fetch(k: i64): Promise<i64> {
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
    let fixed = e
        .fix
        .expect("has a fix")
        .apply(&src)
        .expect("the fix applies");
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
    assert_eq!(e.line, 6);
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
    let src = "export async function fetch(k: i64): Promise<string> {\n  const v = await loadNum(k);\n  return \"x\";\n}\n\nexport function total(n: i64): i64 {\n  return n;\n}\n";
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
            "import { inc } from \"./lib.ts\";\n\nexport function total(n: i64): i64 {\n  return inc(n);\n}\n\nexport async function fetch(k: i64): Promise<i64> {\n  const v = await loadNum(k);\n  return v;\n}\n",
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
    let w = World::parse(
        "world app { import loadNum: async func(k: s64) -> s64; export total: func(n: s64) -> s64; }",
    )
    .expect("parses");
    let e = match tsw::compile_files_for("main.ts", &read, &w) {
        Ok(_) => panic!("compiled"),
        Err(e) => e,
    };
    assert_eq!(e.file.as_deref(), Some("main.ts"));
    assert!(e.msg.starts_with("the host does not call `fetch`"));
}

#[test]
fn what_the_entry_file_exports_again_is_checked() {
    let fetch =
        "export async function fetch(k: i64): Promise<i64> {\n  return await loadNum(k);\n}\n";
    let compiled = |total: &str, main: &str| {
        let lib = format!("{total}\n{fetch}");
        let read = |p: &str| match p {
            "main.ts" => Some(main.to_owned()),
            "lib.ts" => Some(lib.clone()),
            _ => None,
        };
        tsw::compile_files_for("main.ts", &read, &World::parse(SMALL).expect("parses"))
    };
    let total = "export function total(n: i64): i64 {\n  return n;\n}\n";
    let out = compiled(total, "export * from \"./lib.ts\";\n").expect("compiles");
    let mut names: Vec<&str> = out
        .interface
        .exports
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["fetch", "total"]);
    let hides = "import * as lib from \"./lib.ts\";\n\nexport { total } from \"./lib.ts\";\n\nexport async function fetch2(total: i64): Promise<i64> {\n  return lib.total(total) + await lib.fetch(total);\n}\n";
    let refused = |total: &str, main: &str| match compiled(total, main) {
        Ok(_) => panic!("compiled"),
        Err(e) => e,
    };
    let e = refused(total, hides);
    assert!(e.msg.starts_with("the host does not call `fetch2`"), "{e}");
    let e = refused(
        &total.replace("i64", "f64"),
        "export * from \"./lib.ts\";\n",
    );
    assert_eq!(e.file.as_deref(), Some("lib.ts"));
    assert_eq!(e.rule, Some("export-matches-world"));
    let more = format!("{total}export function more(): i64 {{\n  return 1;\n}}\n");
    let e = refused(&more, "export * from \"./lib.ts\";\n");
    assert!(e.fix.is_none(), "{e}");
    assert!(e.msg.starts_with("the host does not call `more`"), "{e}");
}

const HOST: &str = "
world app {
  resource Cell<T> { get: func() -> T; set: func(v: T); }
  import useCell<T>: func(key: string, init: T) -> Cell<T>;
  resource Item { price: func() -> s64; onSold: func(f: func()) -> Item; }
  import getItem: func(k: s64) -> Item;
  import laterWith: func(f: func(n: s64) -> s64);
  import laterAsync: func(f: async func() -> s64);
  import loadNum: async func(k: s64) -> s64;
  export arm: func(k: s64);
}
";

const ARM: &str = "export function arm(k: i64): void {\n  return;\n}\n";

fn host() -> World {
    World::parse(HOST).expect("parses")
}

#[test]
fn parse_reads_imports_and_resources() {
    let w = host();
    let names: Vec<&str> = w.imports.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        ["useCell", "getItem", "laterWith", "laterAsync", "loadNum"]
    );
    let later = w.import("laterAsync").expect("has laterAsync");
    let Wit::Func(cb) = &later.params[0].ty else {
        panic!("a function parameter: {:?}", later.params[0].ty);
    };
    assert!(cb.is_async);
    assert_eq!(cb.result, Some(Wit::S64));
    assert!(cb.params.is_empty());
    let sig = w.import("useCell").expect("has useCell");
    assert_eq!(sig.type_params, ["T"]);
    assert_eq!(sig.result, Some(Wit::Handle("Cell<T>".to_owned())));
    let item = w.resource("Item").expect("has Item");
    assert_eq!(item.methods.len(), 2);
    assert!(w.import("loadNum").expect("has loadNum").is_async);
}

const HOST_TEXT: &str = "declare class Cell<T> {\n  get(): T;\n  set(v: T): void;\n}\ndeclare class Item {\n  price(): i64;\n  onSold(f: () => void): Item;\n}\ndeclare function useCell<T>(key: string, init: T): Cell<T>;\ndeclare function getItem(k: i64): Item;\ndeclare function laterWith(f: (n: i64) => i64): void;\ndeclare function laterAsync(f: () => Promise<i64>): void;\ndeclare function loadNum(k: i64): Promise<i64>;\nexport declare function arm(a: i64): void;\n";

const USES: &str = "export function arm(k: i64): void {\n  const s = useCell<i64>(\"n\", k);\n  s.set(s.get() + 1);\n  laterWith((n) => n + k);\n  laterAsync(async () => {\n    const v = await loadNum(k);\n    return v;\n  });\n  const it = getItem(k).onSold(() => {});\n  drop(it);\n}\n";

#[test]
fn the_world_declarations_are_the_prelude() {
    let w = host();
    assert_eq!(w.declarations(), HOST_TEXT);
    tsw::compile_for(USES, &w).expect("the script sees the world's declarations");
    let e = fails(
        &format!("{USES}\nfunction bad(): i64 {{\n  return true;\n}}\n"),
        &w,
    );
    assert_eq!((e.line, e.file), (14, None));
}

#[test]
fn trap_sites_count_from_the_script() {
    let w = World::parse("world app { export div: func(a: s64, b: s64) -> s64; }").expect("parses");
    let w = World {
        imports: host().imports,
        resources: host().resources,
        ..w
    };
    let src = "export function div(a: i64, b: i64): i64 {\n  return idiv(a, b);\n}\n";
    let out = tsw::compile_for(src, &w).expect("compiles");
    let site = out
        .sites
        .iter()
        .find(|s| s.kind == tsw::TrapKind::Divide)
        .expect("a division site");
    assert_eq!((site.line, site.col), (2, 10));
    assert_eq!(&src[site.start..site.end], "idiv(a, b)");
}

#[test]
fn the_declarations_read_back_as_the_world() {
    let w = host();
    let again = World::from_declarations(&w.declarations()).expect("reads back");
    assert_eq!(again, w);
    assert_eq!(again.declarations(), w.declarations());
    let w = world();
    let again = World::from_declarations(&w.declarations()).expect("reads back");
    assert_eq!(again.declarations(), w.declarations());
    assert_eq!(again.exports, w.exports);
    tsw::compile_for(USES, &World::from_declarations(HOST_TEXT).expect("reads"))
        .expect("compiles against the world read back");
}

#[test]
fn every_cut_of_the_declarations_reads_or_fails_cleanly() {
    let text = world().declarations() + HOST_TEXT;
    for (i, _) in text.char_indices() {
        let _ = World::from_declarations(&text[..i]);
    }
    let deep = format!(
        "declare function f(a: {}i64{}): void;\n",
        "(".repeat(100),
        ")".repeat(100)
    );
    assert_eq!(
        World::from_declarations(&deep).expect_err("too deep"),
        "line 1: a type nests more than 64 deep"
    );
}

#[test]
fn reading_declarations_names_the_line() {
    for (text, want) in [
        (
            "declare function f(): i64;\ndeclare function f(): i64;\n",
            "line 2: `f` is declared twice",
        ),
        (
            "declare function f(): i64;\ndeclare function g(a i64): i64;\n",
            "line 2: expected `:`, found `i64`",
        ),
        (
            "type T = { a: i64 };\nconst x = 1;\n",
            "line 2: expected `declare`, found `const`",
        ),
        ("type T = \"a\" | \"b;\n", "line 1: a string is not closed"),
        (
            "type T = {\n  a?: i64 | null };\n",
            "line 2: `a?:` may be left out, and its type takes `null` too: write `a?: T`, or `a: T | null`",
        ),
        (
            "declare function f(a: i64[] | string[]): i64;\n",
            "line 1: nothing tells the kinds of `i64[] | string[]` apart: a union takes one kind of each, text, number, boolean, list, object, .., or objects that each have a field that the others lack, or cases that one field tells apart",
        ),
        (
            "declare function f(a: { kind: \"x\" } | { kind: \"x\"; n: i64 }): i64;\n",
            "line 1: a union has two cases with the kind \"x\"",
        ),
        (
            "type T = string[];\n",
            "line 1: `T` names a record, a set of texts in quotes, a set of numbers, a text type, a union of cases that one field tells apart or a union of kinds, `string | f64`",
        ),
        (
            "type T = string | i64 | null;\n",
            "line 1: `T` names a type without `null`: write `T | null` where it is used",
        ),
        (
            "type T = string | T[];\n",
            "line 1: `T` holds itself with no named object type between: write `type Item = { .. }` and use `Item` in `T`",
        ),
        (
            "type T = i64 | { below: T };\n",
            "line 1: `T` holds itself with no named object type between: write `type Item = { .. }` and use `Item` in `T`",
        ),
        (
            "type T<A> = { value: A; below: T<A[]>[] };\ndeclare function f(a: T<i64>): i64;\n",
            "line 1: `T` holds itself with other type arguments each time, so it has no end",
        ),
    ] {
        assert_eq!(
            World::from_declarations(text).expect_err(text),
            want,
            "{text}"
        );
    }
}

#[test]
fn a_world_with_unions_of_kinds_and_trees_reads_back() {
    for text in [
        "declare function f(a: \"x\" | i64 | null): string | boolean;\n",
        "type Cell = string | f64 | boolean;\ndeclare function f(a: Cell): Cell | null;\nexport declare function g(a: (Cell | null)[]): Readonly<{ v: Cell }>;\n",
        "type Node = { name: string; kids: Node[] };\ndeclare function f(a: Readonly<Node>): Node;\n",
        "type A = { b: B[] };\ntype B = { a: A | null };\ndeclare function f(a: Readonly<A>): B;\n",
        "type Tree<T> = { value: T; kids: Tree<T>[] };\ndeclare function f(a: Readonly<Tree<i64>>): Tree<string>;\n",
        "type Block = string | Section;\ntype Section = { title: string; blocks: Block[] };\ndeclare function f(a: readonly (string | Readonly<Section>)[]): Block;\n",
        "type Shape = { kind: \"leaf\"; n: i64 } | { kind: \"pair\"; left: Shape; right: Shape };\ndeclare function f(a: Readonly<Shape>): Shape;\n",
    ] {
        let w = World::from_declarations(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(w.declarations(), text);
        let src = "export function g(): i64 { return 1; }";
        let open = World::from_declarations(&format!("{text}export * from \"app\";\n"));
        let open = open.expect("reads with open exports");
        if !text.contains("export") {
            tsw::compile_for(src, &open).unwrap_or_else(|e| panic!("{text}: {e}"));
        }
    }
}

#[test]
fn a_program_uses_the_unions_and_trees_of_its_world() {
    let w = World::from_declarations(
        "type Section = { title: string; blocks: Block[] };\ntype Block = string | Section;\ndeclare function load(k: i64): Block;\nexport declare function run(from: Section): Readonly<Section>;\n",
    )
    .expect("reads");
    let src = "export function run(from: Section): Section {\n  const b = load(1);\n  if (typeof b === \"string\") return { title: b, blocks: [from] };\n  b.blocks.push(\"end\");\n  return b;\n}\n";
    let out = tsw::compile_for(src, &w).expect("compiles");
    let run = &out.interface.export("run").expect("an export").func;
    let result = run.result.as_ref().expect("a result");
    assert_eq!(out.interface.ts_type(result), "Section");
    let other = src.replace("[from]", "[1]");
    let e = tsw::compile_for(&other, &w)
        .err()
        .expect("a number is no block");
    assert_eq!(e.line, 3, "{e}");
}

#[test]
fn a_world_type_fits_by_its_shape() {
    let w = World::parse(
        "world app { enum tone { calm, loud } record query { text: string, limit: option<s64>, tone: option<tone> } export find: func(q: query, tone: tone, n: option<s64>) -> s64; }",
    )
    .expect("parses");
    let src = "type Query = { text: string; limit?: i64; tone?: \"calm\" | \"loud\" };\nexport function find(q: Query, tone: \"calm\" | \"loud\", n?: i64): i64 {\n  return q.limit ?? n ?? 0;\n}\n";
    tsw::compile_for(src, &w).expect("compiles");
    let e = tsw::compile_for(&src.replace("text: string", "text: i64"), &w);
    let e = e.err().expect("another type");
    assert_eq!(e.rule, Some("export-matches-world"), "{e}");
}

#[test]
fn a_declaration_the_world_has_is_dropped() {
    for (decl, what) in [
        (
            "declare function loadNum(k: i64): Promise<i64>;",
            "function `loadNum`",
        ),
        ("declare class Item {\n  price(): i64;\n}", "class `Item`"),
        (
            "declare function useCell<T>(key: string, init: T): Cell<T>;",
            "function `useCell`",
        ),
    ] {
        let src = format!("{decl}\n\n{ARM}");
        let e = fails(&src, &host());
        assert_eq!(e.rule, Some("host-from-world"));
        assert_eq!(e.line, 1);
        assert_eq!(
            e.msg,
            format!(
                "the host's world already declares {what}, and the app sees the world's declarations: drop this declaration"
            )
        );
        let fixed = e
            .fix
            .expect("has a fix")
            .apply(&src)
            .expect("the fix applies");
        tsw::compile_for(&fixed, &host()).expect("fix compiles");
    }
    let w = World::parse("world app { record row { id: s64 } import first: func() -> row; export arm: func(k: s64); }")
        .expect("parses");
    let e = fails(&format!("type row = {{ id: i64 }};\n\n{ARM}"), &w);
    assert!(
        e.msg
            .starts_with("the host's world already declares type `row`"),
        "{}",
        e.msg
    );
    let w = World::parse("world app { import app: interface { scale: func(n: s64) -> s64; } export arm: func(k: s64); }")
        .expect("parses");
    let e = fails(
        &format!("declare namespace app {{\n  function scale(n: i64): i64;\n}}\n\n{ARM}"),
        &w,
    );
    assert!(
        e.msg
            .starts_with("the host's world already declares function `app.scale`"),
        "{}",
        e.msg
    );
}

#[test]
fn a_function_the_world_lacks_is_named_with_choices() {
    let src = format!("declare function runAsync(f: () => Promise<i64>): void;\n\n{ARM}");
    let e = fails(&src, &host());
    assert_eq!(e.rule, Some("host-from-world"));
    assert_eq!((e.line, e.col), (1, 18));
    assert_eq!(
        e.msg,
        "the host gives no function `runAsync`: an app calls only the functions its host's world gives, so call one of those or write this step in the app. It gives `laterAsync`, `loadNum`, `useCell`, `getItem`, `laterWith`."
    );
    assert!(e.fix.is_none());
}

#[test]
fn a_world_without_imports_takes_no_host_declarations() {
    let w = World::parse("world app { export arm: func(k: s64); }").expect("parses");
    let src = format!("declare function getNum(k: i64): i64;\n\n{ARM}");
    let e = fails(&src, &w);
    assert_eq!(e.rule, Some("host-from-world"));
    assert!(e.msg.starts_with("the host gives no function `getNum`"));
}

#[test]
fn a_resource_the_world_lacks_is_named() {
    let src = format!("declare class Order {{\n  total(): i64;\n}}\n\n{ARM}");
    let e = fails(&src, &host());
    assert_eq!(
        e.msg,
        "the host gives no resource `Order`: an app uses only the resources its host's world gives. It gives `Item`, `Cell`."
    );
}

#[test]
fn parse_reports_bad_imports() {
    for (text, want) in [
        (
            "world a { import f: func(); import f: func(); }",
            "the world imports `f` twice",
        ),
        (
            "world a { resource r { constructor: func(); } }",
            "the world has `constructor` in resource `r`: tsw resources only have methods, so make it an import that returns `r`",
        ),
        (
            "world a { resource s<T>; import f: func() -> s<s64, s64>; }",
            "the world gives `s` 2 type arguments where it takes 1",
        ),
        (
            "world a { resource r { m: func(); m: func(); } }",
            "the world has method `m` twice in resource `r`",
        ),
    ] {
        assert_eq!(World::parse(text).expect_err(text), want, "{text}");
    }
}

#[test]
fn a_variant_in_the_world_is_a_tagged_union() {
    let w = World::parse(
        "world app {
  resource Cell<T> { get: func() -> T; }
  variant textSource { value(string), cell(Cell<string>), none }
  import label: func(v: textSource) -> s64;
  export arm: func(k: s64);
}",
    )
    .expect("parses");
    let label = w.import("label").expect("has label");
    assert_eq!(
        label.params[0].ty,
        Wit::Tagged(
            Some("textSource".to_owned()),
            tsw::Tag::default(),
            vec![
                ("value".to_owned(), vec![Field::new("value", Wit::String)]),
                (
                    "cell".to_owned(),
                    vec![Field::new("cell", Wit::Handle("Cell<string>".to_owned()))]
                ),
                ("none".to_owned(), vec![]),
            ]
        )
    );
    let d = w.declarations();
    assert!(
        d.contains(
            "type textSource = { kind: \"value\"; value: string } | { kind: \"cell\"; cell: Cell<string> } | { kind: \"none\" };"
        ),
        "{d}"
    );
    assert!(
        d.contains("declare function label(v: Readonly<textSource>): i64;"),
        "{d}"
    );
    let src = "export function arm(k: i64): void {\n  label({ kind: \"value\", value: \"x\" });\n  return;\n}\n";
    tsw::compile_for(src, &w).expect("compiles");
    assert_eq!(World::from_declarations(&d).expect("reads back"), w);
}

#[test]
fn a_world_with_open_exports_takes_exports_it_does_not_name() {
    let text = "world app {
  import loadNum: async func(k: s64) -> s64;
  export total: func(n: s64) -> s64;
  export *;
}";
    let w = World::parse(text).expect("parses");
    assert!(w.open_exports);
    let total = "export function total(n: i64): i64 {\n  return n;\n}\n";
    let own = "type Mail = { id: i64; subject: string };\n\nexport async function inbox(k: i64): Promise<Mail[]> {\n  const v = await loadNum(k);\n  return [{ id: v, subject: \"a\" }];\n}\n";
    let out = tsw::compile_for(&format!("{total}{own}"), &w).expect("compiles");
    let inbox = out
        .interface
        .export("inbox")
        .expect("the interface has the export");
    assert_eq!(
        inbox.func.result,
        Some(Wit::List(Box::new(Wit::Record(vec![
            Field::new("id", Wit::S64),
            Field::new("subject", Wit::String),
        ]))))
    );
    assert!(inbox.func.is_async, "the host waits for it");
    let e = fails(own, &w);
    assert_eq!(e.rule, Some("export-matches-world"));
    let e = fails(&total.replace("i64", "f64"), &w);
    assert_eq!(e.rule, Some("export-matches-world"));
    let closed = World::parse(&text.replace("  export *;\n", "")).expect("parses");
    let e = fails(&format!("{total}{own}"), &closed);
    assert_eq!(e.rule, Some("export-matches-world"));

    let d = w.declarations();
    assert!(d.ends_with("export * from \"app\";\n"), "{d}");
    assert_eq!(World::from_declarations(&d).expect("reads back"), w);
    assert_eq!(
        World::from_declarations("\nexport * from \"lib\";\n").expect_err("another module"),
        "line 2: a world whose program may export anything writes it `export * from \"app\";`"
    );
}
