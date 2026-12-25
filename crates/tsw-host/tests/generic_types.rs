use tsw::{World, WorldParam};
use tsw_host::{Cx, Engine, Error, Host, Record, Tagged, Val, Value, Wit};

#[derive(Record, Debug, Clone, PartialEq)]
struct Sides<T: Value> {
    top: T,
    end: T,
    bottom: T,
    start: T,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Framed<T: Value> {
    outer: Sides<T>,
    label: String,
}

#[derive(Tagged, Debug, Clone, PartialEq)]
enum Length {
    Auto,
    Points { value: f64 },
}

#[derive(Tagged, Debug, Clone, PartialEq)]
enum Maybe<T: Value> {
    None,
    Some { value: T },
}

fn host(e: Engine) -> Host<()> {
    let mut h = Host::<()>::new(e);
    h.func(
        "padding",
        |_: &mut Cx<'_, ()>, s: Sides<f64>| -> Result<f64, Error> {
            Ok(s.top + s.end * 10.0 + s.bottom * 100.0 + s.start * 1000.0)
        },
    )
    .func(
        "inset",
        |_: &mut Cx<'_, ()>, s: Sides<Length>| -> Result<i64, Error> {
            Ok([s.top, s.end, s.bottom, s.start]
                .iter()
                .map(|l| match l {
                    Length::Auto => 1,
                    Length::Points { value } => *value as i64,
                })
                .sum())
        },
    )
    .func(
        "around",
        |_: &mut Cx<'_, ()>, n: i64| -> Result<Framed<i64>, Error> {
            Ok(Framed {
                outer: Sides {
                    top: n,
                    end: n + 1,
                    bottom: n + 2,
                    start: n + 3,
                },
                label: format!("f{n}"),
            })
        },
    )
    .func(
        "pick",
        |_: &mut Cx<'_, ()>, m: Maybe<i64>| -> Result<i64, Error> {
            Ok(match m {
                Maybe::None => -1,
                Maybe::Some { value } => value,
            })
        },
    )
    .func(
        "named",
        |_: &mut Cx<'_, ()>, n: i64| -> Result<Maybe<String>, Error> {
            Ok(if n > 0 {
                Maybe::Some {
                    value: format!("n{n}"),
                }
            } else {
                Maybe::None
            })
        },
    )
    .export::<(i64,), f64>("run")
    .export::<(i64,), String>("show");
    h
}

const DECLS: &str = "type Sides<T> = { top: T; end: T; bottom: T; start: T };
type Framed<T> = { outer: Sides<T>; label: string };
type Length = { kind: \"auto\" } | { kind: \"points\"; value: f64 };
type Maybe<T> = { kind: \"none\" } | { kind: \"some\"; value: T };
declare function around(a: i64): Framed<i64>;
declare function inset(a: Sides<Length>): i64;
declare function named(a: i64): Maybe<string>;
declare function padding(a: Sides<f64>): f64;
declare function pick(a: Maybe<i64>): i64;
export declare function run(a: i64): f64;
export declare function show(a: i64): string;
";

const APP: &str = r#"
export function run(n: i64): f64 {
  const p = padding({ top: 1.0, end: 2.0, bottom: 3.0, start: 4.0 });
  const auto: Length = { kind: "auto" };
  const two: Length = { kind: "points", value: 2.0 };
  const i = inset({ top: auto, end: two, bottom: two, start: auto });
  const f = around(n);
  const s: Sides<i64> = f.outer;
  const m: Maybe<i64> = n > 1 ? { kind: "some", value: n * 3 } : { kind: "none" };
  return p + toF64(i * 10000 + s.start * 100 + pick(m));
}
export function show(n: i64): string {
  const m = named(n);
  switch (m.kind) {
    case "some":
      return `${m.value}|${around(n).label}`;
    case "none":
      return `none|${around(n).label}`;
  }
}
"#;

fn world() -> World {
    host(Engine::Wasmi).world().expect("world")
}

#[test]
fn a_generic_type_is_declared_once_and_used_with_its_arguments() {
    let d = world().declarations();
    assert_eq!(d, DECLS);
    let again = World::from_declarations(&d).expect("reads back");
    assert_eq!(again.types, world().types);
    assert_eq!(again.declarations(), d);
}

#[test]
fn a_script_compiled_against_generic_types_runs() {
    let out = tsw::compile_for(APP, &world()).unwrap_or_else(|e| panic!("{e:?}"));
    for e in Engine::ALL {
        let mut p = host(*e).instantiate(&out, ()).expect("instantiates");
        for n in [0_i64, 1, 2, 5] {
            let m = if n > 1 { n * 3 } else { -1 };
            let want = 4321.0 + (6 * 10000 + (n + 3) * 100 + m) as f64;
            assert_eq!(
                p.call::<(i64,), f64>("run", (n,)).expect("run"),
                want,
                "{e:?} n={n}"
            );
            let shown = p.call::<(i64,), String>("show", (n,)).expect("show");
            let head = if n > 0 {
                format!("n{n}")
            } else {
                "none".to_owned()
            };
            assert_eq!(shown, format!("{head}|f{n}"), "{e:?} n={n}");
        }
    }
}

#[test]
fn the_wit_of_an_instance_fills_in_its_arguments() {
    assert_eq!(
        <Maybe<i64> as Value>::wit(),
        Wit::Tagged(
            "Maybe<i64>".into(),
            tsw::Tag::default(),
            vec![
                ("none".into(), vec![]),
                ("some".into(), vec![("value".into(), Wit::S64)]),
            ]
        )
    );
    assert_eq!(tsw_host::ts_name::<Sides<Length>>(), "Sides<Length>");
    assert_eq!(
        tsw_host::ts_name::<Maybe<Sides<f64>>>(),
        "Maybe<Sides<f64>>"
    );
    let t = world().named_type("Sides").cloned().expect("Sides");
    assert_eq!(t.type_params, ["T"]);
    assert_eq!(
        t.instance(&[Wit::F64], &[]).expect("instance"),
        <Sides<f64> as Value>::wit()
    );
}

fn refused(h: &Host<()>) -> String {
    match h.world() {
        Err(Error::World(m)) => m,
        other => panic!("not refused: {other:?}"),
    }
}

fn param(name: &str, ty: Wit) -> WorldParam {
    WorldParam {
        name: name.into(),
        ty,
    }
}

#[test]
fn an_instance_with_no_generic_type_is_refused() {
    let mut h = Host::<()>::new(Engine::Wasmi);
    let boxed = Wit::Tagged(
        "Box<i64>".into(),
        tsw::Tag::default(),
        vec![("full".into(), vec![])],
    );
    h.func_dyn("open", vec![param("b", boxed)], None, |_, _| Ok(None));
    let m = refused(&h);
    assert!(
        m.contains("`Box<i64>`") && m.contains("no `Box` with type parameters"),
        "{m}"
    );
}

#[test]
fn an_instance_with_the_wrong_count_of_arguments_is_refused() {
    let mut h = host(Engine::Wasmi);
    let two = Wit::Tagged(
        "Maybe<i64, f64>".into(),
        tsw::Tag::default(),
        vec![
            ("none".into(), vec![]),
            ("some".into(), vec![("value".into(), Wit::S64)]),
        ],
    );
    h.func_dyn("odd", vec![param("m", two)], None, |_, _: Vec<Val>| {
        Ok(None)
    });
    let m = refused(&h);
    assert!(m.contains("`Maybe` takes 1 type arguments"), "{m}");
}

#[test]
fn a_generic_type_that_skips_a_parameter_is_refused() {
    let mut h = Host::<()>::new(Engine::Wasmi);
    h.name_type(
        "Pair",
        Wit::Record(vec![("a".into(), Wit::Handle("U".into()))]),
    );
    let m = refused(&h);
    assert!(
        m.contains("`Pair` does not use its type parameter `T`"),
        "{m}"
    );
}

#[test]
fn declarations_with_generic_types_that_do_not_fit_are_refused() {
    for (text, want) in [
        (
            "type Box<T, U> = { v: T };",
            "line 1: `Box` does not use its type parameter `U`",
        ),
        (
            "type Box<T> = { v: T };\ndeclare function f(b: Box): void;",
            "line 2: `Box` takes 1 type arguments: write `Box<...>`",
        ),
        (
            "type Box<T> = { v: T };\ndeclare function f(b: Box<i64, f64>): void;",
            "line 2: `Box` takes 1 type arguments, and 2 are given",
        ),
        (
            "type Pt = { x: i64 };\ndeclare function f(p: Pt<i64>): void;",
            "line 2: `Pt` takes no type arguments",
        ),
        (
            "type Mode<T> = \"a\" | \"b\";",
            "line 1: `Mode` is a set of names and takes no type parameters",
        ),
    ] {
        assert_eq!(
            World::from_declarations(text),
            Err(want.to_owned()),
            "{text}"
        );
    }
}

#[test]
fn a_generic_host_function_takes_a_generic_type() {
    let flip = |e: Engine| {
        let mut h = Host::<()>::new(e);
        h.func(
            "flip",
            |_: &mut Cx<'_, ()>,
             s: Sides<tsw_host::Generic<0>>|
             -> Result<Sides<tsw_host::Generic<0>>, Error> {
                Ok(Sides {
                    top: s.bottom,
                    end: s.start,
                    bottom: s.top,
                    start: s.end,
                })
            },
        )
        .export::<(), i64>("run");
        h
    };
    let w = flip(Engine::Wasmi).world().expect("world");
    let d = w.declarations();
    assert!(
        d.contains("declare function flip<T>(a: Sides<T>): Sides<T>;"),
        "{d}"
    );
    let app = r#"
export function run(): i64 {
  const s = flip<i64>({ top: 1, end: 2, bottom: 3, start: 4 });
  const t = flip<string>({ top: "a", end: "b", bottom: "c", start: "d" });
  return s.top * 1000 + s.end * 100 + s.bottom * 10 + s.start + t.top.length * 10000;
}
"#;
    let out = tsw::compile_for(app, &w).unwrap_or_else(|e| panic!("{e:?}"));
    for e in Engine::ALL {
        let mut p = flip(*e).instantiate(&out, ()).expect("instantiates");
        assert_eq!(p.call::<(), i64>("run", ()).expect("run"), 13412, "{e:?}");
    }
}
