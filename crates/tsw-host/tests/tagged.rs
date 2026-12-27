use tsw_host::{
    Answer, Cx, Engine, Enum, Error, Field, Host, Program, Record, Run, Tagged, Ticket, Val, Value,
};

#[derive(Tagged, Debug, Clone, PartialEq)]
enum Length {
    Auto,
    Points { value: f64 },
    Share { value: f64 },
}

#[derive(Enum, Debug, Clone, Copy, PartialEq)]
enum Edge {
    Top,
    Bottom,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Tagged, Debug, Clone, PartialEq)]
enum Anchor {
    Edge { edge: Edge },
    At { at: Point, gap_px: i64 },
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Pane {
    size: Length,
    name: String,
}

#[derive(Default)]
struct St {
    tickets: Vec<Ticket>,
}

fn total(ls: &[Length]) -> f64 {
    ls.iter()
        .map(|l| match l {
            Length::Auto => 0.0,
            Length::Points { value } | Length::Share { value } => *value,
        })
        .sum()
}

fn flip(a: Anchor) -> Anchor {
    match a {
        Anchor::Edge { edge: Edge::Top } => Anchor::At {
            at: Point { x: 1.5, y: 2.5 },
            gap_px: 7,
        },
        Anchor::Edge { edge: Edge::Bottom } => Anchor::Edge { edge: Edge::Top },
        Anchor::At { gap_px, .. } if gap_px > 0 => Anchor::Edge { edge: Edge::Bottom },
        Anchor::At { at, gap_px } => Anchor::At {
            at: Point { x: at.y, y: at.x },
            gap_px: gap_px - 1,
        },
    }
}

fn host(e: Engine) -> Host<St> {
    let mut h = Host::<St>::new(e);
    h.func(
        "sizes",
        |_: &mut Cx<'_, St>, ls: Vec<Length>| -> Result<f64, Error> { Ok(total(&ls)) },
    )
    .params(&["ls"]);
    h.func(
        "split",
        |_: &mut Cx<'_, St>, n: i64| -> Result<Vec<Length>, Error> {
            Ok(vec![
                Length::Auto,
                Length::Points {
                    value: 2.0 * n as f64,
                },
                Length::Share { value: 0.5 },
            ])
        },
    )
    .params(&["n"]);
    h.func(
        "flip",
        |_: &mut Cx<'_, St>, a: Anchor| -> Result<Anchor, Error> { Ok(flip(a)) },
    )
    .params(&["a"]);
    h.func(
        "orAuto",
        |_: &mut Cx<'_, St>, l: Option<Length>| -> Result<Option<Length>, Error> {
            Ok(match l {
                None => Some(Length::Auto),
                Some(Length::Auto) => None,
                Some(l) => Some(l),
            })
        },
    )
    .params(&["l"]);
    h.func(
        "widen",
        |_: &mut Cx<'_, St>, p: Pane| -> Result<Pane, Error> {
            Ok(Pane {
                size: match p.size {
                    Length::Points { value } => Length::Share {
                        value: value / 100.0,
                    },
                    l => l,
                },
                name: format!("{}!", p.name),
            })
        },
    )
    .params(&["p"]);
    h.func_async(
        "load",
        |cx: &mut Cx<'_, St>, now: bool| -> Result<Answer<Length>, Error> {
            if now {
                return Ok(Answer::Now(Length::Points { value: 3.0 }));
            }
            let t = cx.defer();
            cx.data_mut().tickets.push(t);
            Ok(Answer::Later(t))
        },
    )
    .params(&["now"]);
    h.export::<(Length,), Length>("grow")
        .export::<(Vec<Length>,), f64>("count")
        .export::<(i64,), f64>("run")
        .export_async::<(bool,), f64>("fetch");
    h
}

const DECLS: &str = "type Edge = \"top\" | \"bottom\";
type Point = { x: f64; y: f64 };
type Anchor = { kind: \"edge\"; edge: Edge } | { kind: \"at\"; at: Point; gapPx: i64 };
type Length = { kind: \"auto\" } | { kind: \"points\"; value: f64 } | { kind: \"share\"; value: f64 };
type Pane = { size: Length; name: string };
declare function flip(a: Readonly<Anchor>): Anchor;
declare function load(now: boolean): Promise<Length>;
declare function orAuto(l: Readonly<Length> | null): Length | null;
declare function sizes(ls: readonly Readonly<Length>[]): f64;
declare function split(n: i64): Length[];
declare function widen(p: Readonly<Pane>): Pane;
export declare function grow(a: Length): Readonly<Length>;
export declare function count(a: Length[]): f64;
export declare function run(a: i64): f64;
export declare function fetch(a: boolean): Promise<f64>;
";

const APP: &str = r#"
function value(l: Length): f64 {
  switch (l.kind) {
    case "auto":
      return 0.0;
    case "points":
      return l.value;
    case "share":
      return l.value * 100.0;
  }
}

function gap(a: Anchor): i64 {
  if (a.kind === "edge") {
    return a.edge === "top" ? -1 : -2;
  }
  return a.gapPx;
}

export function grow(l: Length): Length {
  if (l.kind === "points") {
    return { kind: "share", value: l.value };
  }
  if (l.kind === "share") {
    return { kind: "auto" };
  }
  return { kind: "points", value: 1.0 };
}

export function count(ls: Length[]): f64 {
  let out = 0.0;
  for (const l of ls) {
    out = out + value(l);
  }
  return out;
}

export function run(n: i64): f64 {
  const ls: Length[] = [{ kind: "auto" }, { kind: "points", value: 4.0 }, { kind: "share", value: 0.25 }];
  let out = sizes(ls);
  out = out + count(split(n));
  const a = flip({ kind: "edge", edge: "top" });
  const b = flip(a);
  const c = flip({ kind: "at", at: { x: 3.0, y: 4.0 }, gapPx: 0 });
  out = out + toF64(gap(a) * 1000 + gap(b) * 100 + gap(c) * 10);
  if (c.kind === "at") {
    out = out + c.at.x * 10000.0;
  }
  const none = orAuto(null);
  const back = orAuto({ kind: "auto" });
  if (none !== null && none.kind === "auto" && back === null) {
    out = out + 100000.0;
  }
  const p = widen({ size: { kind: "points", value: 50.0 }, name: "left" });
  if (p.name === "left!") {
    out = out + value(p.size) * 1000000.0;
  }
  return out;
}

export async function fetch(now: boolean): Promise<f64> {
  const l = await load(now);
  return value(l);
}
"#;

fn program(e: Engine) -> Program<St> {
    let h = host(e);
    let w = h.world().unwrap_or_else(|err| panic!("{e:?}: {err}"));
    let out = tsw::compile_for(APP, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
    h.instantiate(&out, St::default())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn the_world_declares_tagged_unions_and_reads_them_back() {
    let w = host(Engine::Wasmi).world().expect("world");
    assert_eq!(w.declarations(), DECLS);
    let again = tsw::World::from_declarations(DECLS).expect("reads back");
    assert_eq!(again.declarations(), DECLS);
    assert_eq!(again.types, w.types);
}

#[test]
fn tagged_unions_cross_to_the_host_and_back() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), f64>("run", (3,)).expect("run");
        let want = 4.25
            + (0.0 + 6.0 + 50.0)
            + f64::from(7 * 1000 - 200 - 10)
            + 40000.0
            + 100_000.0
            + 50.0 * 1_000_000.0;
        assert_eq!(got, want, "{e:?}");
    }
}

#[test]
fn exports_take_and_give_tagged_unions() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (l, want) in [
            (Length::Points { value: 2.0 }, Length::Share { value: 2.0 }),
            (Length::Share { value: 2.0 }, Length::Auto),
            (Length::Auto, Length::Points { value: 1.0 }),
        ] {
            assert_eq!(
                p.call::<(Length,), Length>("grow", (l,)).expect("grow"),
                want,
                "{e:?}"
            );
        }
        let ls = vec![
            Length::Share { value: 0.5 },
            Length::Auto,
            Length::Points { value: 7.0 },
        ];
        assert_eq!(
            p.call::<(Vec<Length>,), f64>("count", (ls,))
                .expect("count"),
            57.0,
            "{e:?}"
        );
        assert_eq!(
            p.call::<Vec<Val>, Option<Val>>(
                "grow",
                vec![Val::Tagged(
                    "points".into(),
                    vec![("value".into(), Val::F64(9.0))]
                )]
            )
            .expect("grow with values"),
            Some(Val::Tagged(
                "share".into(),
                vec![("value".into(), Val::F64(9.0))]
            )),
            "{e:?}"
        );
        let bad = p.call::<Vec<Val>, Option<Val>>("grow", vec![Val::Tagged("wide".into(), vec![])]);
        assert!(matches!(bad, Err(Error::Type(_))), "{e:?}: {bad:?}");
        let bad = p.call::<Vec<Val>, Option<Val>>(
            "grow",
            vec![Val::Tagged(
                "auto".into(),
                vec![("value".into(), Val::F64(1.0))],
            )],
        );
        assert!(matches!(bad, Err(Error::Type(_))), "{e:?}: {bad:?}");
    }
}

#[test]
fn an_async_answer_is_a_tagged_union() {
    for e in Engine::ALL {
        let mut p = program(*e);
        match p
            .call_async::<(bool,), f64>("fetch", (true,))
            .expect("fetch")
        {
            Run::Done(v) => assert_eq!(v, 3.0, "{e:?}"),
            _ => panic!("{e:?}: fetch waited"),
        }
        let Run::Waiting(task) = p
            .call_async::<(bool,), f64>("fetch", (false,))
            .expect("fetch")
        else {
            panic!("{e:?}: fetch did not wait");
        };
        match p
            .complete(task.waits()[0].ticket(), task, Length::Share { value: 0.5 })
            .expect("complete")
        {
            Run::Done(v) => assert_eq!(v, 50.0, "{e:?}"),
            _ => panic!("{e:?}: fetch did not finish"),
        }
    }
}

#[test]
fn a_host_union_must_match_the_script_by_kind() {
    #[derive(Tagged, Debug)]
    #[tsw(name = "Length")]
    enum Other {
        Auto,
        Points { value: f64 },
        Wide { value: f64 },
    }
    for e in Engine::ALL {
        let mut h = Host::<St>::new(*e);
        h.func(
            "sizes",
            |_: &mut Cx<'_, St>, _: Vec<Other>| -> Result<f64, Error> { Ok(0.0) },
        );
        let src = "type Length = { kind: \"auto\" } | { kind: \"points\"; value: f64 } | { kind: \"share\"; value: f64 };\ndeclare function sizes(ls: Length[]): f64;\nexport function run(): f64 { return sizes([{ kind: \"auto\" }]); }\n";
        let out = tsw::compile(src).expect("compile");
        match h.instantiate(&out, St::default()) {
            Err(Error::Link(m)) => assert!(m.contains("sizes"), "{e:?}: {m}"),
            Err(err) => panic!("{e:?}: {err}"),
            Ok(_) => panic!("{e:?}: linked"),
        }
    }
    assert_eq!(
        <Length as Value>::wit(),
        tsw::Wit::Tagged(
            Some("Length".into()),
            tsw::Tag::default(),
            vec![
                ("auto".into(), vec![]),
                ("points".into(), vec![Field::new("value", tsw::Wit::F64)]),
                ("share".into(), vec![Field::new("value", tsw::Wit::F64)]),
            ]
        )
    );
}

#[test]
fn a_union_that_holds_itself_does_not_cross() {
    let src = "type Tree = { kind: \"leaf\" } | { kind: \"node\"; kids: Tree[] };\ndeclare function count(t: Tree): i64;\nexport function run(): i64 { return count({ kind: \"leaf\" }); }\n";
    match tsw::compile(src) {
        Err(e) => assert_eq!(e.rule, Some("no-trees-across"), "{e:?}"),
        Ok(_) => panic!("a tree crossed"),
    }
}

#[test]
fn tagged_unions_past_sixteen_flat_values_go_through_memory() {
    fn gap(a: &Anchor) -> i64 {
        match a {
            Anchor::Edge { .. } => 1,
            Anchor::At { gap_px, .. } => *gap_px,
        }
    }
    for e in Engine::ALL {
        let mut h = Host::<St>::new(*e);
        h.func(
            "gaps",
            |_: &mut Cx<'_, St>,
             a: Anchor,
             b: Anchor,
             c: Anchor,
             d: Anchor,
             f: Anchor|
             -> Result<i64, Error> { Ok([a, b, c, d, f].iter().map(gap).sum()) },
        )
        .params(&["a", "b", "c", "d", "f"]);
        h.export::<(Anchor, Anchor, Anchor, Anchor, Anchor), i64>("pass");
        let w = h.world().expect("world");
        let src = "export function pass(a: Anchor, b: Anchor, c: Anchor, d: Anchor, f: Anchor): i64 {\n  return gaps(a, b, c, d, f) * 10 + gaps(f, d, c, b, { kind: \"edge\", edge: \"top\" });\n}\n";
        let out = tsw::compile_for(src, &w).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
        let mut p = h.instantiate(&out, St::default()).expect("instantiate");
        let at = |g| Anchor::At {
            at: Point { x: 0.0, y: 0.0 },
            gap_px: g,
        };
        let got = p
            .call::<(Anchor, Anchor, Anchor, Anchor, Anchor), i64>(
                "pass",
                (
                    at(2),
                    Anchor::Edge { edge: Edge::Bottom },
                    at(30),
                    at(400),
                    at(5000),
                ),
            )
            .expect("pass");
        assert_eq!(got, 54_330 + 5432, "{e:?}");
    }
}
