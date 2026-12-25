use tsw::World;
use tsw_host::{
    Cx, Engine, Error, Generic, GuestFn, Host, HostFn, Kept, Program, Record, Res, Resource,
    ts_name,
};

#[derive(Record, Debug, PartialEq, Clone)]
struct Row {
    id: i64,
    tags: Vec<String>,
}

struct Doc {
    rows: Vec<Row>,
}

impl Resource for Doc {
    fn name() -> String {
        "Doc".into()
    }
}

struct Cell<V> {
    v: V,
}

impl<V: tsw_host::Value + Send + 'static> Resource for Cell<V> {
    fn name() -> String {
        format!("Cell<{}>", ts_name::<V>())
    }
}

type Slot = Cell<Generic<0>>;

#[derive(Default)]
struct St {
    saved: Vec<Row>,
    kept: Vec<Kept<(i64,), Vec<Row>>>,
    cells: Vec<String>,
}

fn host(engine: Engine) -> Host<St> {
    let mut h = Host::new(engine);
    h.func("save", |cx: &mut Cx<'_, St>, r: Row| {
        cx.data_mut().saved.push(r);
        Ok(())
    })
    .params(&["row"]);
    h.func(
        "saveAll",
        |cx: &mut Cx<'_, St>, rs: Vec<Row>, first: Option<Row>| {
            let n = rs.len() + usize::from(first.is_some());
            cx.data_mut().saved.extend(first.into_iter().chain(rs));
            Ok(n as i64)
        },
    )
    .params(&["rows", "first?"]);
    h.func(
        "onList",
        |cx: &mut Cx<'_, St>, f: GuestFn<(i64,), Vec<Row>>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept.push(k);
            Ok(())
        },
    )
    .params(&["list"]);
    h.func("source", |_: &mut Cx<'_, St>, id: i64| {
        Ok(HostFn::new(move |_: &mut Cx<'_, St>, n: i64| {
            let row = Row {
                id,
                tags: vec!["host".into()],
            };
            Ok(vec![row; n as usize])
        }))
    });
    h.func("doc", |cx: &mut Cx<'_, St>| {
        cx.new_res(Doc { rows: vec![] })
    });
    h.resource::<Doc>()
        .method("put", |cx: &mut Cx<'_, St>, d: Res<Doc>, r: Row| {
            let doc = cx.res(d)?;
            doc.rows.push(r);
            Ok(doc.rows.len() as i64)
        })
        .params(&["row"]);
    h.func(
        "cell",
        |cx: &mut Cx<'_, St>, v: Generic<0>| -> Result<Res<Slot>, Error> {
            let name = cx.res_name::<Slot>();
            cx.data_mut().cells.push(name);
            cx.new_res(Cell { v })
        },
    );
    h.resource::<Slot>().method(
        "get",
        |cx: &mut Cx<'_, St>, s: Res<Slot>| -> Result<Generic<0>, Error> {
            Ok(cx.res(s)?.v.clone())
        },
    );
    h.open_exports();
    h
}

const DECLS: &str = r#"type Row = { id: i64; tags: string[] };
declare class Cell<T> {
  get(): T;
}
declare class Doc {
  put(row: Readonly<Row>): i64;
}
declare function cell<T>(a: T): Cell<T>;
declare function doc(): Doc;
declare function onList(list: (a: i64) => readonly Readonly<Row>[]): void;
declare function save(row: Readonly<Row>): void;
declare function saveAll(rows: readonly Readonly<Row>[], first?: Readonly<Row>): i64;
declare function source(a: i64): (a: i64) => Row[];
export * from "app";
"#;

const APP: &str = r#"
const BASE: Row = { id: 1, tags: ["base"] };
const TAGS: string[] = ["a", "b"];

export function constants(rows: Row[]): i64 {
  save(BASE);
  save({ id: 2, tags: TAGS });
  save({ ...BASE, id: 3 });
  const read: readonly Readonly<Row>[] = rows;
  return saveAll(read, BASE) * 10 + doc().put(BASE);
}

export function handlers(rows: Row[], tags: string[]): void {
  onList(() => rows);
  onList((n) => {
    save({ id: n, tags });
    saveAll(rows);
    return [{ id: n, tags }, BASE];
  });
  const own: (n: i64) => Row[] = (n) => [{ id: n, tags: [] }];
  onList(own);
  onList(source(9));
}

export function base(): Readonly<Row> {
  return BASE;
}

type Read = (n: i64) => readonly Readonly<Row>[];

export function through(n: i64): i64 {
  const all: Read[] = [source(5), (k) => [{ id: k, tags: TAGS }]];
  let sum: i64 = 0;
  for (const f of all) {
    for (const r of f(n)) {
      sum += r.id * 10 + r.tags.length;
    }
  }
  return sum;
}

export function cells(tags: readonly string[]): i64 {
  return cell(tags).get().length * 10 + cell(TAGS).get().length + cell(["z"]).get().length;
}
"#;

fn row(id: i64, tags: &[&str]) -> Row {
    Row {
        id,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
    }
}

fn each(f: impl Fn(Program<St>)) {
    for engine in Engine::ALL {
        let h = host(*engine);
        let out = tsw::compile_for(APP, &h.world().expect("world"));
        let out = out.unwrap_or_else(|e| panic!("{e}"));
        f(h.instantiate(&out, St::default()).expect("instantiates"));
    }
}

#[test]
fn a_world_says_what_the_host_only_reads() {
    let w = host(Engine::Wasmi).world().expect("world");
    assert_eq!(w.declarations(), DECLS);
    let again = World::from_declarations(DECLS).expect("reads");
    assert_eq!(again.declarations(), DECLS);
    let plain = DECLS
        .replace("readonly ", "")
        .replace("Readonly<Row>", "Row");
    let plain = World::from_declarations(&plain).expect("reads");
    assert_eq!(plain, again);
    let long = DECLS.replace("readonly Readonly<Row>[]", "ReadonlyArray<Row>");
    assert_eq!(World::from_declarations(&long).expect("reads"), again);
}

#[test]
fn readonly_stands_only_on_what_the_program_gives() {
    for text in [
        "declare function rows(): readonly i64[];",
        "declare function on(f: (xs: readonly i64[]) => void): void;",
        "type Row = { tags: readonly string[] };",
        "type Row = { id: i64 };\nexport declare function run(r: Readonly<Row>): void;",
        "declare function rows(): Promise<ReadonlyArray<i64>>;",
    ] {
        let err = World::from_declarations(text).expect_err(text);
        assert!(
            err.contains("only what the program gives the host is written readonly"),
            "{text}: {err}"
        );
    }
    let twice = format!(
        "declare function f(x: {}i64[]): void;",
        "readonly ".repeat(100_000)
    );
    let err = World::from_declarations(&twice).expect_err("said twice");
    assert!(err.contains("once"), "{err}");
    let err = World::from_declarations("declare function f(x: readonly i64): void;");
    let err = err.expect_err("not a list");
    assert!(err.contains("readonly T[]"), "{err}");
}

#[test]
fn constants_and_readonly_values_go_to_the_host_as_they_are() {
    each(|mut p| {
        let rows = vec![row(4, &[]), row(5, &["c"])];
        assert_eq!(p.call::<_, i64>("constants", (rows,)).expect("runs"), 31);
        let ids: Vec<i64> = p.data().saved.iter().map(|r| r.id).collect();
        assert_eq!(ids, [1, 2, 3, 1, 4, 5]);
        assert_eq!(p.data().saved[1], row(2, &["a", "b"]));
        assert_eq!(p.data().saved[2], row(3, &["base"]));
        let base: Row = p.call("base", ()).expect("runs");
        assert_eq!(base, row(1, &["base"]));
    });
}

#[test]
fn a_kept_function_gives_what_it_captured() {
    each(|mut p| {
        let rows = vec![row(4, &["d"])];
        p.call::<_, ()>("handlers", (rows.clone(), vec!["t".to_owned()]))
            .expect("runs");
        let kept = std::mem::take(&mut p.data_mut().kept);
        let mut got = vec![];
        for f in &kept {
            got.push(p.run(f, (2,)).expect("runs"));
        }
        assert_eq!(got[0], rows);
        assert_eq!(got[1], [row(2, &["t"]), row(1, &["base"])]);
        assert_eq!(got[2], [row(2, &[])]);
        assert_eq!(got[3], [row(9, &["host"]), row(9, &["host"])]);
        assert_eq!(p.data().saved, [row(2, &["t"]), row(4, &["d"])]);
    });
}

#[test]
fn a_host_function_stands_where_its_result_is_only_read() {
    each(|mut p| {
        assert_eq!(
            p.call::<_, i64>("through", (2_i64,)).expect("runs"),
            102 + 22
        );
    });
}

#[test]
fn a_generic_host_function_names_a_readonly_type_plainly() {
    each(|mut p| {
        let tags = vec!["x".to_owned(); 3];
        assert_eq!(p.call::<_, i64>("cells", (tags,)).expect("runs"), 33);
        assert_eq!(p.data().cells, ["Cell<string[]>"; 3]);
    });
}

#[test]
fn two_types_of_one_shape_share_the_functions_that_cross() {
    let src = r#"
type Row = { id: i64; tags: string[] };
type Wide = { extra: string; tags: string[]; id: i64 };
type Same = { id: i64; tags: string[] };
declare function onList(list: (n: i64) => Row[]): void;
declare function saveAll(rows: readonly Readonly<Row>[], first: Readonly<Row> | null): i64;
declare function source(id: i64): (n: i64) => Same[];
export function run(): i64 {
  const wide: Wide = { extra: "e", tags: ["w"], id: 6 };
  const narrow: Same = wide;
  onList((n) => [{ id: n, tags: ["r"] }]);
  const f = source(3);
  let sum: i64 = narrow.id;
  for (const s of f(2)) {
    sum += s.id * 10 + s.tags.length;
  }
  return sum;
}
"#;
    for engine in Engine::ALL {
        let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e}"));
        let mut p = host(*engine)
            .instantiate(&out, St::default())
            .expect("instantiates");
        assert_eq!(p.call::<_, i64>("run", ()).expect("runs"), 6 + 62);
        let kept = std::mem::take(&mut p.data_mut().kept);
        assert_eq!(p.run(&kept[0], (8,)).expect("runs"), [row(8, &["r"])]);
    }
}
