use tsw::{SITE_GLOBAL, TrapKind, Wit, World};
use wasmparser::{Parser, Payload, TypeRef, ValType};

const SRC: &str = "declare function echoF(v: f32): f32;
declare function echoU(n: u32): u32;
declare function echoI(n: i32): i32;
declare function topU(): u32;
declare function minusOne(): i32;
declare function mix(a: string, v: f32, n: i64, k: u32): f64;

export function f(x: f64): f64 {
  return echoF(x);
}

export function u(n: i64): i64 {
  return echoU(n);
}

export function i(n: i64): i64 {
  return echoI(n);
}

export function top(): i64 {
  return topU() + minusOne();
}

export function m(x: f64, k: i64): f64 {
  return mix(\"ab\", x, 7, k);
}
";

const U_LINE: u32 = 13;
const I_LINE: u32 = 17;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Arg {
    F(f64),
    I(i64),
}

#[derive(Debug, PartialEq)]
enum Got {
    F(f64),
    I(i64),
    Trap(TrapKind, u32),
}

fn wasm() -> Vec<u8> {
    tsw::compile(SRC)
        .unwrap_or_else(|e| panic!("compile: {e}"))
        .wasm
}

fn trapped(wasm: &[u8], site: i32) -> Got {
    let s = tsw::trap_site(wasm, site as u32).expect("a known site");
    Got::Trap(s.kind, s.line as u32)
}

fn on_wasmtime(wasm: &[u8], name: &str, args: &[Arg]) -> Got {
    use wasmtime::{Engine, Linker, Module, Store, Val};
    let engine = Engine::default();
    let module = Module::new(&engine, wasm).expect("valid module");
    let mut store = Store::new(&engine, ());
    let mut l = Linker::new(&engine);
    l.func_wrap("host", "echoF", |v: f32| v).expect("echoF");
    l.func_wrap("host", "echoU", |n: i32| n).expect("echoU");
    l.func_wrap("host", "echoI", |n: i32| n).expect("echoI");
    l.func_wrap("host", "topU", || -1i32).expect("topU");
    l.func_wrap("host", "minusOne", || -1i32).expect("minusOne");
    l.func_wrap(
        "host",
        "mix",
        |_p: i32, len: i32, v: f32, n: i64, k: i32| {
            f64::from(len) + f64::from(v) + n as f64 + f64::from(k as u32)
        },
    )
    .expect("mix");
    let inst = l.instantiate(&mut store, &module).expect("instantiates");
    let f = inst.get_func(&mut store, name).expect("export");
    let vals: Vec<Val> = args
        .iter()
        .map(|a| match a {
            Arg::F(x) => Val::F64(x.to_bits()),
            Arg::I(n) => Val::I64(*n),
        })
        .collect();
    let mut out = [Val::I32(0)];
    match f.call(&mut store, &vals, &mut out) {
        Ok(()) => match out[0] {
            Val::F64(b) => Got::F(f64::from_bits(b)),
            Val::I64(n) => Got::I(n),
            ref v => panic!("unexpected result {v:?}"),
        },
        Err(_) => {
            let site = inst
                .get_global(&mut store, SITE_GLOBAL)
                .expect("site global")
                .get(&mut store)
                .i32()
                .expect("i32");
            trapped(wasm, site)
        }
    }
}

fn on_wasmi(wasm: &[u8], name: &str, args: &[Arg]) -> Got {
    use wasmi::{Engine, Linker, Module, Store, Val};
    let engine = Engine::default();
    let module = Module::new(&engine, wasm).expect("valid module");
    let mut store = Store::new(&engine, ());
    let mut l = Linker::<()>::new(&engine);
    l.func_wrap("host", "echoF", |v: f32| v).expect("echoF");
    l.func_wrap("host", "echoU", |n: i32| n).expect("echoU");
    l.func_wrap("host", "echoI", |n: i32| n).expect("echoI");
    l.func_wrap("host", "topU", || -1i32).expect("topU");
    l.func_wrap("host", "minusOne", || -1i32).expect("minusOne");
    l.func_wrap(
        "host",
        "mix",
        |_p: i32, len: i32, v: f32, n: i64, k: i32| {
            f64::from(len) + f64::from(v) + n as f64 + f64::from(k as u32)
        },
    )
    .expect("mix");
    let inst = l
        .instantiate_and_start(&mut store, &module)
        .expect("instantiates");
    let f = inst.get_func(&store, name).expect("export");
    let vals: Vec<Val> = args
        .iter()
        .map(|a| match a {
            Arg::F(x) => Val::F64((*x).into()),
            Arg::I(n) => Val::I64(*n),
        })
        .collect();
    let mut out = [Val::I32(0)];
    match f.call(&mut store, &vals, &mut out) {
        Ok(()) => match &out[0] {
            Val::F64(x) => Got::F(f64::from(*x)),
            Val::I64(n) => Got::I(*n),
            v => panic!("unexpected result {v:?}"),
        },
        Err(_) => {
            let site = inst
                .get_global(&store, SITE_GLOBAL)
                .expect("site global")
                .get(&store)
                .i32()
                .expect("i32");
            trapped(wasm, site)
        }
    }
}

fn both(name: &str, args: &[Arg]) -> Got {
    let w = wasm();
    let a = on_wasmtime(&w, name, args);
    let b = on_wasmi(&w, name, args);
    if let (Got::F(x), Got::F(y)) = (&a, &b)
        && x.is_nan()
        && y.is_nan()
    {
        return a;
    }
    assert_eq!(a, b, "{name}({args:?}): wasmtime and wasmi differ");
    a
}

#[test]
fn f32_rounds_to_nearest_both_ways() {
    assert_eq!(both("f", &[Arg::F(0.1)]), Got::F(f64::from(0.1f32)));
    assert_eq!(both("f", &[Arg::F(1.5)]), Got::F(1.5));
    assert_eq!(both("f", &[Arg::F(1e40)]), Got::F(f64::INFINITY));
    assert_eq!(both("f", &[Arg::F(-1e40)]), Got::F(f64::NEG_INFINITY));
    match both("f", &[Arg::F(f64::NAN)]) {
        Got::F(x) => assert!(x.is_nan()),
        g => panic!("NaN gave {g:?}"),
    }
}

#[test]
fn u32_takes_its_range_and_stops_outside_it() {
    assert_eq!(both("u", &[Arg::I(0)]), Got::I(0));
    assert_eq!(
        both("u", &[Arg::I(i64::from(u32::MAX))]),
        Got::I(i64::from(u32::MAX))
    );
    let past = Got::Trap(TrapKind::Narrow, U_LINE);
    assert_eq!(both("u", &[Arg::I(i64::from(u32::MAX) + 1)]), past);
    assert_eq!(both("u", &[Arg::I(-1)]), past);
    assert_eq!(both("u", &[Arg::I(i64::MIN)]), past);
}

#[test]
fn i32_takes_its_range_and_stops_outside_it() {
    for n in [0, -1, i64::from(i32::MIN), i64::from(i32::MAX)] {
        assert_eq!(both("i", &[Arg::I(n)]), Got::I(n));
    }
    let past = Got::Trap(TrapKind::Narrow, I_LINE);
    assert_eq!(both("i", &[Arg::I(i64::from(i32::MAX) + 1)]), past);
    assert_eq!(both("i", &[Arg::I(i64::from(i32::MIN) - 1)]), past);
    assert_eq!(both("i", &[Arg::I(i64::MAX)]), past);
}

#[test]
fn results_widen_by_their_sign() {
    assert_eq!(both("top", &[]), Got::I(i64::from(u32::MAX) - 1));
}

#[test]
fn narrow_and_wide_values_mix_in_one_call() {
    assert_eq!(
        both("m", &[Arg::F(0.5), Arg::I(10)]),
        Got::F(2.0 + 0.5 + 7.0 + 10.0)
    );
}

fn import_types(wasm: &[u8]) -> Vec<(String, Vec<ValType>, Vec<ValType>)> {
    let mut types = vec![];
    let mut out = vec![];
    for p in Parser::new(0).parse_all(wasm) {
        match p.expect("parses") {
            Payload::TypeSection(r) => {
                for t in r.into_iter_err_on_gc_types() {
                    let t = t.expect("func type");
                    types.push((t.params().to_vec(), t.results().to_vec()));
                }
            }
            Payload::ImportSection(r) => {
                for i in r.into_imports() {
                    let i = i.expect("import");
                    if let TypeRef::Func(k) = i.ty {
                        let (p, r) = types[k as usize].clone();
                        out.push((i.name.to_owned(), p, r));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn imports_take_the_narrow_wasm_types() {
    let w = wasm();
    let ts = import_types(&w);
    let of = |n: &str| ts.iter().find(|t| t.0 == n).cloned().expect("import");
    assert_eq!(
        of("echoF"),
        ("echoF".into(), vec![ValType::F32], vec![ValType::F32])
    );
    assert_eq!(
        of("echoU"),
        ("echoU".into(), vec![ValType::I32], vec![ValType::I32])
    );
    assert_eq!(
        of("mix"),
        (
            "mix".into(),
            vec![
                ValType::I32,
                ValType::I32,
                ValType::F32,
                ValType::I64,
                ValType::I32
            ],
            vec![ValType::F64]
        )
    );
}

#[test]
fn the_interface_names_the_wit_types() {
    let out = tsw::compile(SRC).expect("compiles");
    let mix = out.interface.import("mix").expect("mix");
    assert_eq!(mix.params, [Wit::String, Wit::F32, Wit::S64, Wit::U32]);
    assert_eq!(mix.result, Some(Wit::F64));
    let i = out.interface.import("echoI").expect("echoI");
    assert_eq!(i.params, [Wit::S32]);
    assert_eq!(i.result, Some(Wit::S32));
}

const ASYNC_SRC: &str = "declare class Node {
  setOpacity(v: f32): void;
  width(): f32;
}
declare function node(k: u32): Node;
declare function loadAlpha(k: u32): Promise<f32>;

export async function fade(k: i64): Promise<f64> {
  const n = node(k);
  const a = await loadAlpha(k);
  n.setOpacity(a / 2);
  const w = n.width();
  drop(n);
  return w;
}
";

#[test]
fn methods_and_async_results_narrow_too() {
    let out = tsw::compile(ASYNC_SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    wasmparser::validate(&out.wasm).expect("validates");
    let ts = import_types(&out.wasm);
    let of = |n: &str| ts.iter().find(|t| t.0 == n).cloned().expect(n);
    assert_eq!(of("loadAlpha").1, [ValType::I32]);
    assert_eq!(of("[result]loadAlpha").2, [ValType::F32]);
    assert_eq!(
        of("[method]Node.setOpacity").1,
        [ValType::I32, ValType::F32]
    );
    assert_eq!(of("[method]Node.width").2, [ValType::F32]);
    let w = World::parse(
        "world app {
  resource Node { setOpacity: func(v: f32); width: func() -> f32; }
  import node: func(k: u32) -> Node;
  import loadAlpha: async func(k: u32) -> f32;
  export fade: async func(k: s64) -> f64;
}",
    )
    .expect("parses");
    let body = &ASYNC_SRC[ASYNC_SRC.find("export ").expect("an export")..];
    tsw::compile_for(body, &w).expect("fits the world");
    assert_eq!(
        w.declarations(),
        "declare class Node {\n  setOpacity(v: f32): void;\n  width(): f32;\n}\ndeclare function node(k: u32): Node;\ndeclare function loadAlpha(k: u32): Promise<f32>;\nexport declare function fade(a: i64): Promise<f64>;\n"
    );
}

#[test]
fn a_world_that_wants_f64_rejects_f32() {
    let w = World::parse("world app { import echoF: func(v: f64) -> f64; }").expect("parses");
    let src = "declare function echoF(v: f32): f32;\n\nexport function f(x: f64): f64 {\n  return echoF(x);\n}\n";
    assert!(tsw::compile_for(src, &w).is_err());
}

#[test]
fn narrow_types_stay_at_the_host() {
    for src in [
        "export function f(x: f32): f64 {\n  return x;\n}\n",
        "type P = { x: f32 };\ndeclare function p(): P;\n\nexport function f(): f64 {\n  return p().x;\n}\n",
        "export function f(): i64 {\n  const n: u32 = 1;\n  return n;\n}\n",
        "declare function each(f: (v: f32) => void): void;\n\nexport function f(): void {\n  each((v) => {});\n}\n",
    ] {
        match tsw::compile(src) {
            Ok(_) => panic!("compiled:\n{src}"),
            Err(e) => assert_eq!(e.rule, Some("narrow-at-host"), "{src}: {e}"),
        }
    }
}
