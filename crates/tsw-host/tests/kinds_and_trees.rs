use tsw_host::jiff::civil::Date;
use tsw_host::{
    Answer, Cx, Engine, Enum, Error, Field, Generic, GuestFn, Host, Kept, Kinds, MAX_DEEP, Program,
    Record, Run, Stop, Tagged, Ticket, TrapKind, Union, Val, Value, Wit, ts_name,
};

#[derive(Union, Debug, Clone, PartialEq)]
enum Cell {
    Text(String),
    Number(f64),
    Flag(bool),
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Node {
    text: String,
    at: Option<Cell>,
    kids: Vec<Node>,
    up: Option<Box<Node>>,
}

#[derive(Tagged, Debug, Clone, PartialEq)]
enum Shape {
    Leaf { n: i64 },
    Two { a: Box<Shape>, b: Box<Shape> },
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Section {
    title: String,
    blocks: Vec<Block>,
}

#[derive(Union, Debug, Clone, PartialEq)]
enum Block {
    Words(String),
    Part(Section),
    Rows(Vec<Cell>),
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Tree<T: Value> {
    value: T,
    kids: Vec<Tree<T>>,
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

#[derive(Union, Debug, Clone, PartialEq)]
enum Place {
    Side(Side),
    Day(Date),
    Cells(Vec<Option<Cell>>),
}

#[derive(Default)]
struct St {
    tickets: Vec<Ticket>,
    kept: Vec<Kept<(Node,), Cell>>,
}

fn text(s: &str) -> Cell {
    Cell::Text(s.into())
}

fn leaf(name: &str) -> Node {
    Node {
        text: name.into(),
        at: None,
        kids: vec![],
        up: None,
    }
}

fn sum(s: &Shape) -> i64 {
    match s {
        Shape::Leaf { n } => *n,
        Shape::Two { a, b } => sum(a) + sum(b),
    }
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func(
        "wrap",
        |_: &mut Cx<'_, St>, mut n: Node, at: Cell| -> Result<Node, Error> {
            n.text.push('!');
            Ok(Node {
                text: "wrap".into(),
                at: Some(at),
                up: Some(Box::new(leaf("up"))),
                kids: vec![n],
            })
        },
    )
    .params(&["n", "at"]);
    h.func(
        "turn",
        |_: &mut Cx<'_, St>, s: Shape| -> Result<Shape, Error> {
            Ok(match s {
                Shape::Two { a, b } => Shape::Two { a: b, b: a },
                Shape::Leaf { n } => Shape::Leaf { n: -n },
            })
        },
    )
    .params(&["s"]);
    h.func(
        "cells",
        |_: &mut Cx<'_, St>, cs: Vec<Cell>| -> Result<Vec<Cell>, Error> {
            Ok(cs.into_iter().rev().collect())
        },
    )
    .params(&["cs"]);
    h.func(
        "outline",
        |_: &mut Cx<'_, St>, s: Section| -> Result<Vec<Block>, Error> { Ok(s.blocks) },
    )
    .params(&["s"]);
    h.func(
        "place",
        |_: &mut Cx<'_, St>, p: Option<Place>| -> Result<Place, Error> {
            Ok(match p {
                None => Place::Side(Side::Right),
                Some(Place::Side(s)) => Place::Cells(vec![None, Some(text(&format!("{s:?}")))]),
                Some(Place::Day(d)) => {
                    Place::Day(d.tomorrow().map_err(|e| Error::host(e.to_string()))?)
                }
                Some(p) => p,
            })
        },
    )
    .params(&["p"]);
    h.func(
        "each",
        |cx: &mut Cx<'_, St>, n: Node, f: GuestFn<(Node,), Cell>| -> Result<Vec<Cell>, Error> {
            let kept = cx.keep(&f)?;
            cx.data_mut().kept.push(kept);
            n.kids.into_iter().map(|k| cx.call(&f, (k,))).collect()
        },
    )
    .params(&["n", "f"]);
    h.func_async(
        "load",
        |cx: &mut Cx<'_, St>, name: Cell| -> Result<Answer<Node>, Error> {
            let _ignored = name;
            let t = cx.defer();
            cx.data_mut().tickets.push(t);
            Ok(Answer::Later(t))
        },
    )
    .params(&["name"]);
    h.func(
        "depths",
        |_: &mut Cx<'_, St>, t: Tree<Generic<0>>| -> Result<Tree<Generic<0>>, Error> {
            Ok(Tree {
                value: t.value.clone(),
                kids: vec![t.clone(), t],
            })
        },
    )
    .params(&["t"]);
    h.open_exports();
    h
}

const DECLS: &str = "type Cell = string | f64 | boolean;
type Side = \"left\" | \"right\";
type Place = Side | (Cell | null)[] | Temporal.PlainDate;
type Shape = { kind: \"leaf\"; n: i64 } | { kind: \"two\"; a: Shape; b: Shape };
";

const APP: &str = r#"
export function node(): string {
  const n: Node = { text: "a", at: null, kids: [{ text: "b", at: true, kids: [], up: null }], up: null };
  const w = wrap(n, 2.5);
  const at = w.at;
  const inner = w.kids[0]!;
  return `${w.text} ${typeof at === "number" ? at * 2 : 0} ${inner.text} ${inner.kids[0]!.at === true} ${w.up?.text ?? "-"}`;
}
export function shape(s: Shape): Shape {
  return turn({ kind: "two", a: s, b: { kind: "leaf", n: 7 } });
}
export function row(): string {
  return cells(["a", 1.5, true]).map((c) => (typeof c === "string" ? c + "?" : String(c))).join(",");
}
export function sections(): string {
  const parts = outline({ title: "t", blocks: ["w", { title: "in", blocks: [["x", 2, false]] }] });
  let out = "";
  for (const p of parts) {
    if (typeof p === "string") out += p;
    else if (Array.isArray(p)) out += `${p.length}`;
    else {
      const b = p.blocks[0]!;
      out += p.title + (Array.isArray(b) ? b.map((c) => String(c)).join("/") : "");
    }
  }
  return out;
}
export function spots(): string {
  const seen: string[] = [];
  for (const p of [place(null), place("left"), place(Temporal.PlainDate.from("2024-02-28")), place([null, 3])]) {
    if (typeof p === "string") seen.push(p);
    else if (Array.isArray(p)) seen.push(p.map((c) => (c === null ? "-" : String(c))).join("+"));
    else seen.push(p.toString());
  }
  return seen.join(" ");
}
export function kept(tag: string): Cell[] {
  const n: Node = { text: "top", at: null, kids: [{ text: "k", at: 1, kids: [], up: null }], up: null };
  return each(n, (x) => x.at ?? tag + x.text);
}
export async function late(name: string): Promise<Node> {
  const n = await load(name);
  return { ...n, text: n.text + name };
}
export function deep(n: i64): Shape {
  let s: Shape = { kind: "leaf", n: 1 };
  for (let i = 0; i < n; i++) s = { kind: "two", a: s, b: { kind: "leaf", n: 1 } };
  return s;
}
export function add(s: Shape): i64 {
  return s.kind === "leaf" ? s.n : add(s.a) + add(s.b);
}
export function numbers(): i64 {
  const t = depths<i64>({ value: 4, kids: [{ value: 5, kids: [] }] });
  return t.kids[1]!.kids[0]!.value + t.value;
}
"#;

fn program(e: Engine) -> Program<St> {
    let h = host(e);
    let w = h.world().unwrap_or_else(|err| panic!("{e:?}: {err}"));
    let out = tsw::compile_for(APP, &w)
        .unwrap_or_else(|err| panic!("{e:?}: {err:?}\n{}", w.declarations()));
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn the_world_names_kinds_and_trees() {
    let w = host(Engine::Wasmi).world().expect("world");
    let text = w.declarations();
    for line in DECLS.lines() {
        assert!(text.contains(line), "{line}\n{text}");
    }
    let back = tsw::World::from_declarations(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(back.declarations(), text);
}

#[test]
fn kinds_and_trees_go_both_ways() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let said = |r: Result<String, Error>| r.unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(said(p.call("node", ())), "wrap 5 a! true up", "{e:?}");
        assert_eq!(said(p.call("row", ())), "true,1.5,a?", "{e:?}");
        assert_eq!(said(p.call("sections", ())), "winx/2/false", "{e:?}");
        assert_eq!(
            said(p.call("spots", ())),
            "right -+Left 2024-02-29 -+3",
            "{e:?}"
        );
        let s = Shape::Two {
            a: Box::new(Shape::Leaf { n: 1 }),
            b: Box::new(Shape::Leaf { n: 2 }),
        };
        let got: Shape = p.call("shape", (s.clone(),)).expect("shape");
        let Shape::Two { a, b } = got else {
            panic!("{e:?}: a pair comes back")
        };
        assert_eq!((*a, *b), (Shape::Leaf { n: 7 }, s), "{e:?}");
        assert_eq!(
            p.call::<_, i64>("numbers", ()).expect("numbers"),
            9,
            "{e:?}"
        );
    }
}

fn chain(depth: u32) -> Shape {
    (1..depth).fold(Shape::Leaf { n: 1 }, |s, _| Shape::Two {
        a: Box::new(s),
        b: Box::new(Shape::Leaf { n: 1 }),
    })
}

#[test]
fn a_value_nested_too_deep_stops_on_either_side() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let most = i64::from(MAX_DEEP);
        let s: Shape = p
            .call("deep", (most - 1,))
            .expect("the deepest that crosses");
        assert_eq!(sum(&s), most, "{e:?}");
        assert_eq!(p.call::<_, i64>("add", (s,)).expect("back"), most, "{e:?}");
        match p.call::<_, Shape>("deep", (most,)) {
            Err(Error::Trap(t)) => {
                assert_eq!(t.stop, Stop::Guest(TrapKind::Deep), "{e:?}");
                assert!(t.message.contains("128 deep"), "{e:?}: {}", t.message);
            }
            other => panic!("{e:?}: {other:?}"),
        }
        match p.call::<_, i64>("add", (chain(MAX_DEEP + 1),)) {
            Err(Error::Type(m)) => assert!(m.contains("128 deep"), "{e:?}: {m}"),
            other => panic!("{e:?}: {other:?}"),
        }
        assert_eq!(p.call::<_, i64>("add", (chain(3),)).expect("goes on"), 3);
    }
}

#[test]
fn a_tree_too_deep_for_the_host_names_the_call() {
    let src = "type Node = { kids: Node[] };
declare function show(n: Readonly<Node>): i64;
export function run(n: i64): i64 {
  const top: Node = { kids: [] };
  let at = top;
  for (let i = 0; i < n; i++) {
    const next: Node = { kids: [] };
    at.kids.push(next);
    at = next;
  }
  at.kids.push(top);
  return show(top);
}
";
    #[derive(Record)]
    struct Ring {
        kids: Vec<Ring>,
    }
    fn count(r: &Ring) -> i64 {
        1 + r.kids.iter().map(count).sum::<i64>()
    }
    for e in Engine::ALL {
        let mut h = Host::<St>::new(*e);
        h.func(
            "show",
            |_: &mut Cx<'_, St>, r: Ring| -> Result<i64, Error> { Ok(count(&r)) },
        );
        let out = tsw::compile(src).expect("compile");
        let mut p = h.instantiate(&out, St::default()).expect("instantiate");
        match p.call::<_, i64>("run", (2_i64,)) {
            Err(Error::Trap(t)) => {
                let at = t.site.map(|s| (s.line, s.col));
                assert_eq!((t.stop, at), (Stop::Guest(TrapKind::Deep), Some((12, 10))));
            }
            other => panic!("{e:?}: {other:?}"),
        }
    }
}

#[test]
fn a_part_shared_over_and_over_runs_into_the_memory_limit() {
    let src = "type Shape = { kind: \"leaf\"; n: i64 } | { kind: \"two\"; a: Shape; b: Shape };
export function run(n: i64): Shape {
  let s: Shape = { kind: \"leaf\", n: 1 };
  for (let i = 0; i < n; i++) s = { kind: \"two\", a: s, b: s };
  return s;
}
";
    for e in Engine::ALL {
        let mut h = Host::<St>::new(*e);
        h.max_memory(1 << 20);
        let out = tsw::compile(src).expect("compile");
        let mut p = h.instantiate(&out, St::default()).expect("instantiate");
        let s: Shape = p.call("run", (5_i64,)).expect("32 leaves");
        assert_eq!(sum(&s), 32, "{e:?}");
        match p.call::<_, Shape>("run", (60_i64,)) {
            Err(Error::Trap(t)) => assert_eq!(t.stop, Stop::Memory, "{e:?}"),
            other => panic!("{e:?}: {other:?}"),
        }
    }
}

#[test]
fn trees_go_on_after_a_wait_and_in_a_kept_function() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: Vec<Cell> = p.call("kept", ("t".to_owned(),)).expect("kept");
        assert_eq!(got, [Cell::Number(1.0)], "{e:?}");
        let kept = p.data().kept[0].clone();
        for i in 0..4 {
            p.compact().expect("compacts");
            let got = p.run(&kept, (leaf(&format!("n{i}")),)).expect("runs");
            assert_eq!(got, text(&format!("tn{i}")), "{e:?}");
        }
        let run = p
            .call_async::<_, Node>("late", ("x".to_owned(),))
            .expect("starts");
        let Run::Waiting(task) = run else {
            panic!("{e:?}: it waits")
        };
        p.compact().expect("compacts");
        let given = Node {
            kids: vec![leaf("a"), leaf("b")],
            ..leaf("top")
        };
        let ticket = task.waits()[0].ticket();
        let Run::Done(got) = p.complete(ticket, task, given.clone()).expect("goes on") else {
            panic!("{e:?}: it is done")
        };
        let want = Node {
            text: "topx".into(),
            ..given
        };
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn crossing_trees_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let mut h = host(*e);
        h.max_memory(2 << 20);
        let w = h.world().expect("world");
        let src = "export function run(n: i64): i64 {
  let seen = 0;
  for (let i = 0; i < n; i++) {
    const s = turn({ kind: \"two\", a: { kind: \"leaf\", n: i }, b: { kind: \"leaf\", n: 1 } });
    if (s.kind === \"two\" && s.b.kind === \"leaf\") seen += s.b.n;
    seen += cells([\"a\", 1.5]).length;
  }
  return seen;
}
";
        let out = tsw::compile_for(src, &w).expect("compile");
        let mut p = h.instantiate(&out, St::default()).expect("instantiate");
        for _ in 0..20 {
            assert_eq!(p.call::<_, i64>("run", (100_i64,)).expect("run"), 5150);
        }
    }
}

fn tree_of(name: &str) -> Wit {
    let node = Wit::Record(vec![
        Field::new(name, Wit::String),
        Field::new("kids", Wit::List(Box::new(Wit::Node(0)))),
    ]);
    Wit::Node(0).with_defs(&[node]).expect("a whole type")
}

fn cell_type() -> Wit {
    Wit::Union(Kinds::new([Wit::F64, Wit::String]))
}

#[test]
fn types_and_values_known_only_at_run_time() {
    fn node(t: &str, kids: Vec<Val>) -> Val {
        Val::Record(vec![
            ("text".into(), Val::String(t.into())),
            ("kids".into(), Val::List(kids)),
        ])
    }
    for e in Engine::ALL {
        let mut h = Host::<St>::new(*e);
        h.name_type("Node", tree_of("text"));
        h.name_type("Cell", cell_type());
        h.func_dyn(
            "graft",
            vec![
                Field::new("n", tree_of("text")),
                Field::new("c", cell_type()),
            ],
            Some(tree_of("text")),
            |_: &mut Cx<'_, St>, mut args: Vec<Val>| -> Result<Option<Val>, Error> {
                let c = args.remove(1);
                Ok(Some(node(&format!("{c:?}"), args)))
            },
        );
        h.open_exports();
        let w = h.world().expect("world");
        assert_eq!(
            w.declarations(),
            "type Node = { text: string; kids: Node[] };
type Cell = string | f64;
declare function graft(n: Readonly<Node>, c: Cell): Node;
export * from \"app\";
"
        );
        let src = "export function run(n: Node, c: Cell): Node {
  return graft({ text: \"mid\", kids: [n] }, typeof c === \"string\" ? 1 : \"s\");
}
export function flip(cs: (Cell | null)[]): (Cell | null)[] {
  return cs.map((c) => (c === null ? 0 : typeof c === \"string\" ? null : \"n\"));
}
";
        let out = tsw::compile_for(src, &w).expect("compile");
        let mut p = h.instantiate(&out, St::default()).expect("instantiate");
        let run = |p: &mut Program<St>, args: Vec<Val>| p.call::<_, Option<Val>>("run", args);
        let got = run(&mut p, vec![node("in", vec![]), Val::F64(2.0)]).expect("run");
        let want = node("String(\"s\")", vec![node("mid", vec![node("in", vec![])])]);
        assert_eq!(got, Some(want), "{e:?}");
        let some = |v: Val| Val::Option(Some(Box::new(v)));
        let list = Val::List(vec![
            Val::Option(None),
            some(Val::String("a".into())),
            some(Val::F64(1.0)),
        ]);
        let got = p
            .call::<Vec<Val>, Option<Val>>("flip", vec![list])
            .expect("flip");
        let want = Val::List(vec![
            some(Val::F64(0.0)),
            Val::Option(None),
            some(Val::String("n".into())),
        ]);
        assert_eq!(got, Some(want), "{e:?}");
        for wrong in [
            vec![node("in", vec![Val::F64(1.0)]), Val::F64(2.0)],
            vec![node("in", vec![]), Val::Bool(true)],
            vec![node("in", vec![]), Val::Option(None)],
        ] {
            let got = run(&mut p, wrong);
            assert!(matches!(got, Err(Error::Type(_))), "{e:?}: {got:?}");
        }
    }
}

#[test]
fn a_type_of_another_shape_does_not_link() {
    #[derive(Record)]
    struct Other {
        text: String,
        kids: Vec<Option<Other>>,
    }
    #[derive(Union)]
    enum Fewer {
        Text(String),
        Flag(bool),
    }
    let src = "type Node = { kids: Node[]; text: string };
declare function show(n: Node, c: string | number): i64;
export function run(): i64 {
  return show({ text: \"\", kids: [] }, 1);
}
";
    #[derive(Record)]
    struct Same {
        text: String,
        kids: Vec<Same>,
    }
    #[derive(Union)]
    enum Both {
        Number(f64),
        Text(String),
    }
    fn depth(s: &Same) -> usize {
        s.text.len() + s.kids.iter().map(depth).sum::<usize>()
    }
    let out = tsw::compile(src).expect("compile");
    for e in Engine::ALL {
        let mut h = Host::<St>::new(*e);
        h.func(
            "show",
            |_: &mut Cx<'_, St>, n: Same, c: Both| -> Result<f64, Error> {
                Ok(match c {
                    Both::Number(x) => x + depth(&n) as f64,
                    Both::Text(t) => t.len() as f64,
                })
            },
        );
        assert!(
            h.instantiate(&out, St::default()).is_err(),
            "{e:?}: the result differs"
        );
        h.func(
            "show",
            |_: &mut Cx<'_, St>, n: Same, c: Both| -> Result<i64, Error> {
                Ok(match c {
                    Both::Number(x) => x as i64 + depth(&n) as i64,
                    Both::Text(t) => t.len() as i64,
                })
            },
        );
        let mut p = h
            .instantiate(&out, St::default())
            .expect("fields in any order");
        assert_eq!(p.call::<_, i64>("run", ()).expect("run"), 1, "{e:?}");
        h.func(
            "show",
            |_: &mut Cx<'_, St>, n: Other, _: Both| -> Result<i64, Error> {
                Ok((n.text.len() + n.kids.len()) as i64)
            },
        );
        let got = h.instantiate(&out, St::default());
        assert!(matches!(got, Err(Error::Link(_))), "{e:?}: another tree");
        h.func(
            "show",
            |_: &mut Cx<'_, St>, _: Same, c: Fewer| -> Result<i64, Error> {
                Ok(match c {
                    Fewer::Text(t) => t.len() as i64,
                    Fewer::Flag(b) => i64::from(b),
                })
            },
        );
        let got = h.instantiate(&out, St::default());
        assert!(matches!(got, Err(Error::Link(_))), "{e:?}: another union");
    }
}

#[derive(Union)]
enum Nested {
    Text(String),
    List(Vec<Nested>),
}

#[test]
fn the_world_refuses_what_a_program_cannot_say() {
    fn refused(params: Vec<Field>, want: &str) {
        let mut h = Host::<St>::new(Engine::Wasmi);
        h.func_dyn("f", params, None, |_: &mut Cx<'_, St>, _: Vec<Val>| {
            Ok(None)
        });
        match h.world() {
            Err(Error::World(m)) => assert!(m.contains(want), "{m}"),
            other => panic!("{want}: {other:?}"),
        }
    }
    let two = |a: Wit, b: Wit| vec![Field::new("a", Wit::Union(Kinds::new([a, b])))];
    let unclear = "tells the kinds of a union apart";
    refused(two(Wit::S64, Wit::F64), unclear);
    refused(two(Wit::String, Wit::Option(Box::new(Wit::S64))), unclear);
    refused(
        two(
            Wit::List(Box::new(Wit::S64)),
            Wit::List(Box::new(Wit::String)),
        ),
        unclear,
    );
    let bare = "only with a named object type between";
    refused(vec![Field::new("n", tree_of("text"))], bare);
    refused(vec![Field::new("n", Nested::wit())], bare);
}

#[test]
fn names_of_kinds_and_trees() {
    assert_eq!(ts_name::<Node>(), "Node");
    assert_eq!(ts_name::<Vec<Tree<Cell>>>(), "Tree<Cell>[]");
    assert_eq!(
        ts_name::<Option<Tree<Option<Tree<i64>>>>>(),
        "Tree<Tree<i64> | null> | null"
    );
    assert_eq!(<Box<Node> as Value>::wit(), Node::wit());
    let Wit::Tree(t) = Section::wit() else {
        panic!("a section holds blocks that hold sections")
    };
    assert_eq!(t.defs().len(), 2);
    let Wit::Tree(u) = Block::wit() else {
        panic!("a block holds sections that hold blocks")
    };
    assert!(t.same_table(&u));
}

#[test]
fn the_deepest_value_fits_a_small_thread() {
    let deepest = || {
        for e in Engine::ALL {
            let mut p = program(*e);
            let node = (1..MAX_DEEP).fold(leaf("end"), |n, _| Node {
                kids: vec![n],
                ..leaf("in")
            });
            let echo = "export function same(n: Node): Node { return n; }";
            let w = host(*e).world().expect("world");
            let out = tsw::compile_for(echo, &w).expect("compile");
            let mut q = host(*e)
                .instantiate(&out, St::default())
                .expect("instantiate");
            let got = q.call::<_, Node>("same", (node.clone(),)).expect("typed");
            assert_eq!(got, node, "{e:?}");
            let s = i64::from(MAX_DEEP) - 1;
            let val = p
                .call::<Vec<Val>, Option<Val>>("deep", vec![Val::S64(s)])
                .expect("read")
                .expect("a value");
            let sum = p.call::<Vec<Val>, Option<Val>>("add", vec![val]);
            assert_eq!(sum.expect("written"), Some(Val::S64(s + 1)), "{e:?}");
        }
    };
    let small = std::thread::Builder::new().stack_size(1 << 20);
    let done = small.spawn(deepest).expect("a thread").join();
    assert!(done.is_ok(), "the values cross");
}
