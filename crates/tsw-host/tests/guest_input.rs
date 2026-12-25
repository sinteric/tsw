use tsw_host::abi::{Reader, Writer};
use tsw_host::{Cx, Engine, Enum, Error, Field, GuestFn, Host, Kept, Record, Resource, Value, Wit};

fn named(ws: Vec<Wit>) -> Vec<Field> {
    let name = |(i, w)| Field::new(tsw::param_name(i), w);
    ws.into_iter().enumerate().map(name).collect()
}

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

fn import_mut<'a>(iface: &'a mut tsw::Interface, name: &str) -> &'a mut tsw::Item {
    iface
        .imports
        .iter_mut()
        .find(|i| i.name == name)
        .unwrap_or_else(|| panic!("no import {name}"))
}

fn export_mut<'a>(iface: &'a mut tsw::Interface, name: &str) -> &'a mut tsw::Item {
    iface
        .exports
        .iter_mut()
        .find(|i| i.name == name)
        .unwrap_or_else(|| panic!("no export {name}"))
}

#[derive(Enum, Debug, PartialEq, Clone, Copy)]
enum Color {
    Red,
    Green,
    Blue,
}

#[derive(Record, Debug, PartialEq, Clone)]
struct P {
    s: String,
    n: i64,
}

#[derive(Record, Debug, PartialEq, Clone, Copy)]
struct Q {
    a: i64,
    b: i64,
    c: i64,
}

const NULLS: &str = r#"
type Color = "red" | "green" | "blue";
type P = { s: string; n: i64 };
type Q = { a: i64; b: i64; c: i64 };
declare function plant(q: Q): i64;
declare function takeS(x: string | null): i64;
declare function takeL(x: i64[] | null): i64;
declare function takeE(x: Color | null): i64;
declare function takeR(x: P | null): i64;
export function dirty(a: i64, b: i64, c: i64): i64 { const q: Q = { a: a, b: b, c: c }; return plant(q); }
export function nS(): i64 { const q: Q = { a: 0, b: 0, c: 0 }; const v: string | null = null; return takeS(v) + q.a; }
export function nL(): i64 { const q: Q = { a: 0, b: 0, c: 0 }; const v: i64[] | null = null; return takeL(v) + q.a; }
export function nE(): i64 { const q: Q = { a: 0, b: 0, c: 0 }; const v: Color | null = null; return takeE(v) + q.a; }
export function nR(): i64 { const q: Q = { a: 0, b: 0, c: 0 }; const v: P | null = null; return takeR(v) + q.a; }
"#;

fn hi_lo(hi: u32, lo: u32) -> i64 {
    ((u64::from(hi) << 32) | u64::from(lo)).cast_signed()
}

fn nulls_host(e: Engine) -> Host<()> {
    let mut h = Host::<()>::new(e);
    h.func("plant", |_: &mut Cx<'_, ()>, _q: Q| -> Result<i64, Error> {
        Ok(0)
    });
    h.func(
        "takeS",
        |_: &mut Cx<'_, ()>, x: Option<String>| -> Result<i64, Error> {
            Ok(i64::from(x.is_some()))
        },
    );
    h.func(
        "takeL",
        |_: &mut Cx<'_, ()>, x: Option<Vec<i64>>| -> Result<i64, Error> {
            Ok(i64::from(x.is_some()))
        },
    );
    h.func(
        "takeE",
        |_: &mut Cx<'_, ()>, x: Option<Color>| -> Result<i64, Error> { Ok(i64::from(x.is_some())) },
    );
    h.func(
        "takeR",
        |_: &mut Cx<'_, ()>, x: Option<P>| -> Result<i64, Error> { Ok(i64::from(x.is_some())) },
    );
    h
}

#[test]
fn a_null_ignores_stale_payload() {
    let out = build(NULLS);
    let end = 0x7fff_fff0u32;
    let dirt: [(&str, (i64, i64, i64)); 5] = [
        ("nS", (hi_lo(0, 0), hi_lo(0, end), 0)),
        ("nL", (hi_lo(0, 0), hi_lo(0, end), 0)),
        ("nL", (hi_lo(0, 0), hi_lo(0, 4000), 0)),
        ("nE", (0xff00, 0, 0)),
        ("nR", (0, hi_lo(end, 0), 0)),
    ];
    for e in Engine::ALL {
        let mut p = nulls_host(*e).instantiate(&out, ()).expect("instantiate");
        for (f, args) in dirt {
            let d: i64 = p.call("dirty", args).expect("dirty");
            assert_eq!(d, 0, "{e:?}");
            let r: i64 = p.call(f, ()).unwrap_or_else(|x| panic!("{e:?} {f}: {x}"));
            assert_eq!(r, 0, "{e:?} {f}");
        }
    }
}

const RAW_OPT: &str = r#"
declare function opt(d: u32, x: i64): i64;
export function go(d: i64, x: i64): i64 { return opt(toU32(d), x); }
"#;

#[test]
fn an_option_discriminant_past_one_is_an_error() {
    let out = build(RAW_OPT);
    let mut iface = out.interface.clone();
    import_mut(&mut iface, "opt").func.params = named(vec![Wit::Option(Box::new(Wit::S64))]);
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func(
            "opt",
            |_: &mut Cx<'_, ()>, x: Option<i64>| -> Result<i64, Error> { Ok(x.unwrap_or(-1)) },
        );
        let mut p = h
            .instantiate_wasm(&tsw::write_interface(&out.wasm, &iface), ())
            .expect("instantiate");
        assert_eq!(p.call::<(i64, i64), i64>("go", (0, 7)).expect("none"), -1);
        assert_eq!(p.call::<(i64, i64), i64>("go", (1, 7)).expect("some"), 7);
        for d in [2i64, 255, 0xffff_ffff] {
            let r: Result<i64, Error> = p.call("go", (d, 7));
            assert!(matches!(r, Err(Error::Type(_))), "{e:?} {d:#x}: {r:?}");
        }
    }
}

struct Empty;

impl Value for Empty {
    fn wit() -> Wit {
        Wit::Record(vec![])
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        r.record(w, |_, _, _| Ok(()))?;
        Ok(Empty)
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.record(w, |_, _, _| Ok(()))
    }
}

const RAW_PN: &str = r#"
declare function take(p: u32, n: u32): i64;
declare function sink(p: u32): void;
export function go(p: i64, n: i64): i64 { return take(toU32(p), toU32(n)); }
export function put(p: i64): i64 { sink(toU32(p)); return 0; }
"#;

#[test]
fn a_list_of_empty_records_stays_inside_memory() {
    let out = build(RAW_PN);
    let mut iface = out.interface.clone();
    import_mut(&mut iface, "take").func.params =
        named(vec![Wit::List(Box::new(Wit::Record(vec![])))]);
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func(
            "take",
            |_: &mut Cx<'_, ()>, xs: Vec<Empty>| -> Result<i64, Error> {
                Ok(i64::try_from(xs.len()).unwrap_or(-1))
            },
        );
        h.func("sink", |_: &mut Cx<'_, ()>, _p: u32| -> Result<(), Error> {
            Ok(())
        });
        let mut p = h
            .instantiate_wasm(&tsw::write_interface(&out.wasm, &iface), ())
            .expect("instantiate");
        assert_eq!(p.call::<(i64, i64), i64>("go", (0, 10)).expect("small"), 10);
        let r: Result<i64, Error> = p.call("go", (0xdead_beef_i64, 5_000_000_i64));
        assert!(matches!(r, Err(Error::Type(_))), "{e:?}: {r:?}");
    }
}

fn leb(mut v: u64, out: &mut Vec<u8>) {
    loop {
        let b = u8::try_from(v & 0x7f).unwrap_or(0);
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn read_leb(b: &[u8], at: &mut usize) -> usize {
    let (mut v, mut s) = (0usize, 0);
    loop {
        let x = b[*at];
        *at += 1;
        v |= usize::from(x & 0x7f) << s;
        s += 7;
        if x & 0x80 == 0 {
            return v;
        }
    }
}

fn with_full_memory(wasm: &[u8]) -> Vec<u8> {
    let mut out = wasm[..8].to_vec();
    let mut at = 8;
    while at < wasm.len() {
        let id = wasm[at];
        at += 1;
        let size = read_leb(wasm, &mut at);
        let body = &wasm[at..at + size];
        at += size;
        out.push(id);
        if id == 5 {
            let mut m = vec![1, 1];
            leb(65536, &mut m);
            leb(65536, &mut m);
            leb(m.len() as u64, &mut out);
            out.extend(m);
        } else {
            leb(size as u64, &mut out);
            out.extend_from_slice(body);
        }
    }
    out
}

#[test]
fn addresses_near_4_gib_do_not_wrap() {
    let out = build(RAW_PN);
    let wasm = with_full_memory(&out.wasm);
    let mut iface = out.interface;
    import_mut(&mut iface, "take").func.params = named(vec![Wit::List(Box::new(Wit::String))]);
    let sink = import_mut(&mut iface, "sink");
    sink.func.params = vec![];
    sink.func.result = Some(Wit::String);
    iface.imports.retain(|i| i.name != "sink");
    iface.imports.push(tsw::Item {
        name: "sink".to_owned(),
        func: tsw::FuncType::new(vec![], Some(Wit::String), false),
        hosts: vec![],
    });
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func(
            "take",
            |_: &mut Cx<'_, ()>, xs: Vec<String>| -> Result<i64, Error> {
                Ok(i64::try_from(xs.len()).unwrap_or(-1))
            },
        );
        h.func("sink", |_: &mut Cx<'_, ()>| -> Result<String, Error> {
            Ok("hi".to_owned())
        });
        let mut p = h
            .instantiate_wasm(&tsw::write_interface(&wasm, &iface), ())
            .expect("instantiate");
        let r: Result<i64, Error> = p.call("go", (0xffff_fff8_i64, 2_i64));
        assert!(matches!(r, Err(Error::Type(_))), "{e:?} load: {r:?}");
        let r: Result<i64, Error> = p.call("put", (0xffff_fffc_i64,));
        assert!(matches!(r, Err(Error::Type(_))), "{e:?} store: {r:?}");
    }
}

const PANIC: &str = r#"
declare function g(x: i64): i64;
export function f(x: i64): i64 { return g(x) + 1; }
"#;

#[test]
fn a_panicking_host_function_is_an_error() {
    let out = build(PANIC);
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func("g", |_: &mut Cx<'_, ()>, x: i64| -> Result<i64, Error> {
            assert!(x == 0, "the host function fails on {x}");
            Ok(x)
        });
        let mut p = h.instantiate(&out, ()).expect("instantiate");
        let r: Result<i64, Error> = p.call("f", (1_i64,));
        assert!(
            matches!(&r, Err(Error::Host(m)) if m.error.to_string().contains("fails on 1")),
            "{e:?}: {r:?}"
        );
        assert_eq!(p.call::<(i64,), i64>("f", (0,)).expect("after"), 1, "{e:?}");
    }
}

const TRAPS: &str = r#"
function h(n: i64): i64 { return n * 9223372036854775807; }
function g(n: i64): i64 { return h(n) + 1; }
export function f(n: i64): i64 { return g(n) + 1; }
"#;

#[test]
fn a_trap_carries_the_call_stack() {
    let kept = tsw::compile_with(
        TRAPS,
        &tsw::Options {
            call_stack: true,
            ..tsw::Options::default()
        },
    )
    .unwrap_or_else(|e| panic!("compile: {e:?}"));
    let plain = build(TRAPS);
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e).instantiate(&kept, ()).expect("kept");
        for _ in 0..3 {
            let r: Result<i64, Error> = p.call("f", (2_i64,));
            let Err(Error::Trap(t)) = r else {
                panic!("{e:?}: want a trap, got {r:?}");
            };
            assert!(t.site.is_some(), "{e:?}");
            let lines: Vec<usize> = t.stack.iter().map(|s| s.line).collect();
            assert_eq!(lines, [3, 4], "{e:?}: {:?}", t.stack);
        }
        assert_eq!(p.call::<(i64,), i64>("f", (0,)).expect("f(0)"), 2, "{e:?}");
        let mut p = Host::<()>::new(*e).instantiate(&plain, ()).expect("plain");
        let r: Result<i64, Error> = p.call("f", (2_i64,));
        let Err(Error::Trap(t)) = r else {
            panic!("{e:?}: want a trap, got {r:?}");
        };
        assert!(t.stack.is_empty(), "{e:?}");
    }
}

struct Counter(i64);

impl Resource for Counter {
    fn name() -> String {
        "counter".to_owned()
    }
}

#[derive(Default)]
struct Keeper {
    kept: Option<Kept<(), i64>>,
}

const KEEP: &str = r#"
declare function later(f: () => i64): void;
export function setup(k: i64): i64 { later(() => k * 10); return 0; }
export function inc(x: i64): i64 { return x + 1; }
"#;

const OTHER: &str = r#"
declare function later(f: () => i64): void;
export function setup(k: i64): i64 { later(() => k * 100 + 3); return 0; }
export function dbl(x: i64): i64 { return x * 2; }
"#;

#[test]
fn handles_stay_with_their_program() {
    let a_out = build(KEEP);
    let b_out = build(OTHER);
    for e in Engine::ALL {
        let mut h = Host::<Keeper>::new(*e);
        h.func(
            "later",
            |cx: &mut Cx<'_, Keeper>, f: GuestFn<(), i64>| -> Result<(), Error> {
                let k = cx.keep(&f)?;
                cx.data_mut().kept = Some(k);
                Ok(())
            },
        );
        let mut a = h.instantiate(&a_out, Keeper::default()).expect("a");
        let mut b = h.instantiate(&b_out, Keeper::default()).expect("b");
        let inc = a.func::<(i64,), i64>("inc").expect("inc");
        assert_eq!(a.invoke(&inc, (5,)).expect("a.inc"), 6, "{e:?}");
        let r = b.invoke(&inc, (5,));
        assert!(matches!(r, Err(Error::Type(_))), "{e:?}: {r:?}");

        let _: i64 = a.call("setup", (1i64,)).expect("a.setup");
        let _: i64 = b.call("setup", (2i64,)).expect("b.setup");
        let ka = a.data_mut().kept.clone().expect("kept a");
        let kb = b.data_mut().kept.clone().expect("kept b");
        assert_eq!(a.run(&ka, ()).expect("a runs its own"), 10, "{e:?}");
        assert_eq!(b.run(&kb, ()).expect("b runs its own"), 203, "{e:?}");
        assert!(matches!(a.run(&kb, ()), Err(Error::Type(_))), "{e:?}");
        assert!(matches!(b.run(&ka, ()), Err(Error::Type(_))), "{e:?}");

        let ra = a.new_res(Counter(1)).expect("res a");
        let rb = b.new_res(Counter(2)).expect("res b");
        assert_eq!(b.res(rb).expect("b.res(rb)").0, 2, "{e:?}");
        assert!(matches!(b.res(ra), Err(Error::Type(_))), "{e:?}");
    }
}

const MISMATCH: &str = r#"
declare function g(x: i64): i64;
export function f(x: i64): i64 { return g(x) + 1; }
"#;

#[test]
fn an_interface_that_does_not_fit_the_wasm_fails_to_link() {
    let out = build(MISMATCH);
    let mut wrong_export = out.interface.clone();
    export_mut(&mut wrong_export, "f").func.params = named(vec![Wit::F64]);
    let mut wrong_import = out.interface.clone();
    import_mut(&mut wrong_import, "g").func.params = named(vec![Wit::String]);
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func("g", |_: &mut Cx<'_, ()>, s: String| -> Result<i64, Error> {
            Ok(i64::try_from(s.len()).unwrap_or(-1))
        });
        for iface in [&wrong_export, &wrong_import] {
            let r = h.instantiate_wasm(&tsw::write_interface(&out.wasm, iface), ());
            assert!(matches!(r, Err(Error::Link(_))), "{e:?}");
        }
    }
}

struct Dup;

impl Value for Dup {
    fn wit() -> Wit {
        Wit::Record(vec![Field::new("a", Wit::S64), Field::new("a", Wit::S64)])
    }

    fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
        r.record(w, |_, _, _| Ok(()))?;
        Ok(Dup)
    }

    fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
        wr.record(w, |_, _, _| Ok(()))
    }
}

const DUP: &str = r#"
type P2 = { a: i64; b: f64 };
declare function takeP(p: P2): i64;
export function go(): i64 { return takeP({ a: 4, b: 0.5 }); }
"#;

#[test]
fn a_record_with_repeated_fields_does_not_link() {
    let out = build(DUP);
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func(
            "takeP",
            |_: &mut Cx<'_, ()>, _d: Dup| -> Result<i64, Error> { Ok(9) },
        );
        let r = h.instantiate(&out, ());
        assert!(matches!(r, Err(Error::Link(_))), "{e:?}");
    }
}
