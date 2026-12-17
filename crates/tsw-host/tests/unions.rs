use tsw_host::{Cx, Engine, Error, Host, Record, Res, Resource, Variant};

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

fn compile_err(src: &str) -> String {
    match tsw::compile(src) {
        Ok(_) => panic!("compiled: {src}"),
        Err(e) => format!("{e:?}"),
    }
}

struct Signal {
    v: String,
}

impl Resource for Signal {
    fn name() -> String {
        "Signal<string>".to_owned()
    }
}

#[derive(Variant, Debug)]
enum Text {
    Value(String),
    Signal(Res<Signal>),
}

#[derive(Record, Debug, PartialEq, Clone)]
struct Point {
    x: i64,
    y: i64,
}

#[derive(Variant, Debug, PartialEq)]
enum Shown {
    Int(i64),
    Float(f64),
    Str(String),
    Flag(bool),
    At(Point),
}

#[derive(Record, Debug, PartialEq, Clone, Copy)]
struct Quad {
    a: i64,
    b: i64,
    c: i64,
    d: i64,
}

const SRC: &str = r#"
declare class Signal<T> { get(): T; }
declare function signal(v: string): Signal<string>;
declare function label(v: string | Signal<string>): string;
type Point = { x: i64; y: i64 };
declare function show(v: i64 | f64 | string | boolean | Point): string;
type Quad = { a: i64; b: i64; c: i64; d: i64 };
declare function wide(p: Quad, q: Quad, r: Quad, s: Quad, v: string | i64): i64;
export function labels(name: string): string {
  const s = signal(name + "!");
  const out = label(name) + "," + label(s) + "," + label("lit");
  drop(s);
  return out;
}
export function shows(): string {
  const n: i64 = -5;
  return show(n) + "," + show(2.5) + "," + show("s") + "," + show(true) + "," + show({ x: 3, y: 4 });
}
export function wides(n: i64): i64 {
  const q: Quad = { a: 1, b: 2, c: 3, d: 4 };
  return wide(q, q, q, q, "abc") * 1000 + wide(q, q, q, q, n);
}
"#;

fn host(e: Engine) -> Host<()> {
    let mut h = Host::<()>::new(e);
    h.func(
        "signal",
        |cx: &mut Cx<'_, ()>, v: String| -> Result<Res<Signal>, Error> { cx.new_res(Signal { v }) },
    );
    h.func(
        "[method]Signal<string>.get",
        |cx: &mut Cx<'_, ()>, s: Res<Signal>| -> Result<String, Error> { Ok(cx.res(s)?.v.clone()) },
    );
    h.func(
        "label",
        |cx: &mut Cx<'_, ()>, t: Text| -> Result<String, Error> {
            Ok(match t {
                Text::Value(s) => format!("value:{s}"),
                Text::Signal(r) => format!("signal:{}", cx.res(r)?.v),
            })
        },
    );
    h.func(
        "show",
        |_: &mut Cx<'_, ()>, v: Shown| -> Result<String, Error> { Ok(format!("{v:?}")) },
    );
    h.func(
        "wide",
        |_: &mut Cx<'_, ()>, p: Quad, q: Quad, r: Quad, s: Quad, v: Shown2| -> Result<i64, Error> {
            let base = p.a + q.b + r.c + s.d;
            Ok(match v {
                Shown2::Str(t) => base + i64::try_from(t.len()).unwrap_or(0),
                Shown2::Int(n) => base * n,
            })
        },
    );
    h
}

#[derive(Variant, Debug)]
enum Shown2 {
    Str(String),
    Int(i64),
}

#[test]
fn a_value_or_a_resource_crosses_with_its_tag() {
    let out = build(SRC);
    let label = out.interface.import("label").expect("label");
    assert_eq!(
        label.params,
        vec![tsw::Wit::Variant(vec![
            tsw::Wit::String,
            tsw::Wit::Handle("Signal<string>".to_owned())
        ])]
    );
    for e in Engine::ALL {
        let mut p = host(*e).instantiate(&out, ()).expect("instantiate");
        assert_eq!(
            p.call::<(String,), String>("labels", ("n".to_owned(),))
                .expect("labels"),
            "value:n,signal:n!,value:lit",
            "{e:?}"
        );
        assert_eq!(p.resources(), 0, "{e:?}");
    }
}

#[test]
fn numbers_records_and_flags_share_the_joined_slots() {
    let out = build(SRC);
    for e in Engine::ALL {
        let mut p = host(*e).instantiate(&out, ()).expect("instantiate");
        assert_eq!(
            p.call::<(), String>("shows", ()).expect("shows"),
            "Int(-5),Float(2.5),Str(\"s\"),Flag(true),At(Point { x: 3, y: 4 })",
            "{e:?}"
        );
    }
}

#[test]
fn a_union_among_many_parameters_goes_through_memory() {
    let out = build(SRC);
    for e in Engine::ALL {
        let mut p = host(*e).instantiate(&out, ()).expect("instantiate");
        assert_eq!(
            p.call::<(i64,), i64>("wides", (3,)).expect("wides"),
            13_030,
            "{e:?}"
        );
    }
}

#[test]
fn a_union_goes_only_into_a_host_parameter() {
    let decl = "declare class Signal<T> { get(): T; }\n";
    let e = compile_err(&format!(
        "{decl}declare function f(): string | Signal<string>;\nexport function g(): i64 {{ return 0; }}"
    ));
    assert!(e.contains("other unions are only `T | null`"), "{e}");
    let e = compile_err(&format!(
        "{decl}declare function f(v: (string | Signal<string>)[]): i64;\nexport function g(): i64 {{ return 0; }}"
    ));
    assert!(e.contains("only as a whole parameter"), "{e}");
    let e = compile_err("export function g(v: string | i64): i64 { return 0; }");
    assert!(e.contains("other unions are only `T | null`"), "{e}");
}

#[test]
fn the_argument_picks_one_arm() {
    let e = compile_err(
        "declare function f(v: string | i64): i64;\nexport function g(): i64 { return f(true); }",
    );
    assert!(e.contains("expected string | i64, got boolean"), "{e}");
    let e = compile_err(
        "declare function f(v: string | i64): i64;\nexport function g(s: string | null): i64 { return f(s); }",
    );
    assert!(
        e.contains("expected string | i64, got string | null"),
        "{e}"
    );
    let e = compile_err(
        "declare function f(v: string | string): i64;\nexport function g(): i64 { return 0; }",
    );
    assert!(e.contains("is in this union twice"), "{e}");
}

struct Button {
    label: String,
}

impl Resource for Button {
    fn name() -> String {
        "Button".to_owned()
    }
}

#[test]
fn methods_and_async_functions_take_unions_too() {
    let out = build(
        r#"
declare class Signal<T> { get(): T; }
declare function signal(v: string): Signal<string>;
declare class Button { label(v: string | Signal<string>): Button; text(): string; }
declare function button(): Button;
declare function load(v: string | i64): Promise<string>;
export function f(): string {
  const s = signal("live");
  const b = button().label("plain");
  const first = b.text();
  b.label(s);
  return first + "/" + b.text();
}
export async function g(n: i64): Promise<string> {
  const a = await load(n);
  const b = await load("k");
  return a + b;
}
"#,
    );
    for e in Engine::ALL {
        let mut h = Host::<Vec<tsw_host::Ticket>>::new(*e);
        h.func(
            "signal",
            |cx: &mut Cx<'_, Vec<tsw_host::Ticket>>, v: String| -> Result<Res<Signal>, Error> {
                cx.new_res(Signal { v })
            },
        )
        .func(
            "[method]Signal<string>.get",
            |cx: &mut Cx<'_, Vec<tsw_host::Ticket>>, s: Res<Signal>| -> Result<String, Error> {
                Ok(cx.res(s)?.v.clone())
            },
        )
        .func(
            "button",
            |cx: &mut Cx<'_, Vec<tsw_host::Ticket>>| -> Result<Res<Button>, Error> {
                cx.new_res(Button {
                    label: String::new(),
                })
            },
        )
        .func(
            "[method]Button.label",
            |cx: &mut Cx<'_, Vec<tsw_host::Ticket>>,
             b: Res<Button>,
             t: Text|
             -> Result<Res<Button>, Error> {
                let label = match t {
                    Text::Value(s) => s,
                    Text::Signal(r) => format!("<{}>", cx.res(r)?.v),
                };
                cx.res(b)?.label = label;
                Ok(b)
            },
        )
        .func(
            "[method]Button.text",
            |cx: &mut Cx<'_, Vec<tsw_host::Ticket>>, b: Res<Button>| -> Result<String, Error> {
                Ok(cx.res(b)?.label.clone())
            },
        )
        .func_async(
            "load",
            |_: &mut Cx<'_, Vec<tsw_host::Ticket>>,
             v: Shown2|
             -> Result<tsw_host::Answer<String>, Error> {
                Ok(tsw_host::Answer::Now(match v {
                    Shown2::Str(s) => format!("s{s}"),
                    Shown2::Int(n) => format!("i{n}"),
                }))
            },
        );
        let mut p = h.instantiate(&out, Vec::new()).expect("instantiate");
        assert_eq!(
            p.call::<(), String>("f", ()).expect("f"),
            "plain/<live>",
            "{e:?}"
        );
        let r = p.call_async::<(i64,), String>("g", (7,)).expect("g").done();
        assert_eq!(r.as_deref(), Some("i7sk"), "{e:?}");
    }
}
