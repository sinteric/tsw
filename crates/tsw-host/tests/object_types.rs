use tsw_host::{Cx, Engine, Error, Host, Kept, Program, Record, Tagged, Val, Value};

#[derive(Tagged, Debug, Clone, PartialEq)]
#[tsw(tag = "ok")]
enum Reply {
    #[tsw(name = true)]
    Found { row: Row },
    #[tsw(name = false)]
    Failed { reason: String },
}

#[derive(Tagged, Debug, Clone, PartialEq)]
#[tsw(tag = "type")]
enum Block {
    Heading { level: i64, text: String },
    Rule,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Row {
    id: i64,
    name: String,
}

#[derive(Default)]
struct St {
    seen: Vec<String>,
    kept: Vec<Kept<(i64,), String>>,
}

const DECLS: &str = "type Row = { id: i64; name: string };
type Reply = { ok: true; row: Row } | { ok: false; reason: string };
type Block = { type: \"heading\"; level: i64; text: string } | { type: \"rule\" };
declare function find(a: i64): Reply;
declare function later(a: (a: i64) => string): void;
declare function save(a: Readonly<Row>): void;
declare function show(a: readonly Readonly<Block>[]): void;
export declare function check(a: Reply): string;
export declare function blocks(a: i64): readonly Readonly<Block>[];
export declare function run(a: i64): string;
";

const APP: &str = r#"
type Task = { done: boolean; name: string; tags: string[]; id: i64; note: string | null };

interface Named {
  readonly name: string;
}

function label(x: Named): string {
  return x.name;
}

function rename(x: { name: string }): void {
  x.name = `${x.name}!`;
}

export function check(r: Reply): string {
  return r.ok ? r.row.name : r.reason;
}

export function blocks(n: i64): Block[] {
  const all: Block[] = [{ type: "rule" }, { type: "heading", text: "t", level: n }];
  show(all);
  return all;
}

export function run(n: i64): string {
  const task: Task = { id: n, name: "write", done: false, tags: ["a", "b"], note: null };
  save(task);
  const { done, tags, ...row } = task;
  save({ ...row, name: "copy" });
  later((k) => {
    return `${label(task)} ${task.tags.length + k} ${row.name} ${done}${tags.length}`;
  });
  rename(task);
  const r = find(n);
  if (!r.ok) {
    return r.reason;
  }
  return `${label(r.row)}${label(task)}`;
}
"#;

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func("find", |_: &mut Cx<'_, St>, id: i64| {
        Ok::<_, Error>(if id > 0 {
            let name = format!("row {id}");
            Reply::Found {
                row: Row { id, name },
            }
        } else {
            Reply::Failed {
                reason: "none".to_owned(),
            }
        })
    });
    h.func("save", |cx: &mut Cx<'_, St>, r: Row| {
        cx.data_mut().seen.push(format!("{} {}", r.id, r.name));
        Ok::<_, Error>(())
    });
    h.func("show", |cx: &mut Cx<'_, St>, all: Vec<Block>| {
        cx.data_mut().seen.push(format!("{all:?}"));
        Ok::<_, Error>(())
    });
    h.func(
        "later",
        |cx: &mut Cx<'_, St>, f: tsw_host::GuestFn<(i64,), String>| {
            let kept = cx.keep(&f)?;
            cx.data_mut().kept.push(kept);
            Ok::<_, Error>(())
        },
    );
    h.export::<(Reply,), String>("check")
        .export::<(i64,), Vec<Block>>("blocks")
        .export::<(i64,), String>("run");
    h
}

fn program(e: Engine) -> Program<St> {
    let h = host(e);
    let w = h.world().unwrap_or_else(|err| panic!("{e:?}: {err}"));
    let out = tsw::compile_for(APP, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn the_world_declares_any_tag_and_reads_it_back() {
    let w = host(Engine::Wasmi).world().expect("world");
    assert_eq!(w.declarations(), DECLS);
    let again = tsw::World::from_declarations(DECLS).expect("reads back");
    assert_eq!(again.declarations(), DECLS);
    assert_eq!(again.types, w.types);
}

#[test]
fn unions_with_a_boolean_or_another_tag_cross_both_ways() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let bad = Reply::Failed {
            reason: "no".to_owned(),
        };
        let row = Row {
            id: 4,
            name: "four".to_owned(),
        };
        let good = Reply::Found { row };
        let got = p.call::<(Reply,), String>("check", (bad,)).expect("check");
        assert_eq!(got, "no", "{e:?}");
        let got = p.call::<(Reply,), String>("check", (good,)).expect("check");
        assert_eq!(got, "four", "{e:?}");
        let blocks = p
            .call::<(i64,), Vec<Block>>("blocks", (3,))
            .expect("blocks");
        let heading = Block::Heading {
            level: 3,
            text: "t".to_owned(),
        };
        assert_eq!(blocks, [Block::Rule, heading], "{e:?}");
        assert_eq!(p.data().seen, [format!("{blocks:?}")], "{e:?}");
        let failed = Val::Tagged(
            "false".to_owned(),
            vec![("reason".to_owned(), Val::String("late".to_owned()))],
        );
        let got = p.call::<Vec<Val>, Option<Val>>("check", vec![failed]);
        assert_eq!(got.expect("check"), Some(Val::String("late".to_owned())));
    }
}

#[test]
fn an_object_with_more_fields_goes_where_fewer_are_asked() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), String>("run", (2,)).expect("run");
        assert_eq!(got, "row 2write!", "{e:?}");
        assert_eq!(p.data().seen, ["2 write", "2 copy"], "{e:?}");
        assert_eq!(p.call::<(i64,), String>("run", (0,)).expect("run"), "none");
        let kept = std::mem::take(&mut p.data_mut().kept);
        for round in 0..3 {
            p.compact().expect("compact");
            let got = p.run(&kept[0], (round,)).expect("kept");
            assert_eq!(got, format!("write! {} write false2", round + 2), "{e:?}");
        }
    }
}

#[test]
fn a_union_with_another_tag_does_not_link() {
    #[derive(Tagged, Debug)]
    #[tsw(tag = "kind")]
    enum Block {
        Heading { level: i64, text: String },
        Rule,
    }
    let src = "type Block = { type: \"heading\"; level: i64; text: string } | { type: \"rule\" };\ndeclare function show(all: Block[]): void;\nexport function run(): void { show([{ type: \"rule\" }]); }\n";
    let out = tsw::compile(src).expect("compiles");
    for e in Engine::ALL {
        let mut h = Host::<St>::new(*e);
        h.func("show", |_: &mut Cx<'_, St>, all: Vec<Block>| {
            assert!(all.is_empty());
            Ok::<_, Error>(())
        });
        match h.instantiate(&out, St::default()) {
            Err(Error::Link(m)) => assert!(m.contains("show"), "{e:?}: {m}"),
            Err(err) => panic!("{e:?}: {err}"),
            Ok(_) => panic!("{e:?}: linked"),
        }
    }
    assert_ne!(<Block as Value>::wit(), <self::Block as Value>::wit());
}
