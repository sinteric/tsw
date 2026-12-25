use tsw::{SITE_GLOBAL, TrapKind, Wit, World};
use wasmparser::{Parser, Payload, TypeRef, ValType};

const SRC: &str = "declare function echoF(v: f32): f32;
declare function echoU(n: u32): u32;
declare function echoI(n: i32): i32;
declare function low8(): u8;
declare function low16(): i16;
declare function wide(n: u64): u64;
declare function mix(a: string, v: f32, n: i64, k: u32, b: i8): f64;

export function f(x: f64): f64 {
  return toF64(echoF(toF32(x)));
}

export function u(n: i64): i64 {
  return toI64(echoU(toU32(n)));
}

export function i(n: i64): i64 {
  return toI64(echoI(toI32(n)));
}

export function low(): i64 {
  return toI64(low8()) * 100000 + toI64(low16());
}

export function w(n: i64): i64 {
  return toI64(wide(toU64(n)) >> 1);
}

export function m(x: f64, k: i64): f64 {
  return mix(\"ab\", toF32(x), 7, toU32(k), -3);
}
";

const U_LINE: u32 = 14;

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

fn mix(len: i32, v: f32, n: i64, k: i32, b: i32) -> f64 {
    f64::from(len) + f64::from(v) + n as f64 + f64::from(k as u32) + f64::from(b)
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
    l.func_wrap("host", "low8", || 0x7a_01ffi32).expect("low8");
    l.func_wrap("host", "low16", || 0x0003_8000i32)
        .expect("low16");
    l.func_wrap("host", "wide", |n: i64| n).expect("wide");
    l.func_wrap(
        "host",
        "mix",
        |_p: i32, len: i32, v: f32, n: i64, k: i32, b: i32| mix(len, v, n, k, b),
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
    l.func_wrap("host", "low8", || 0x7a_01ffi32).expect("low8");
    l.func_wrap("host", "low16", || 0x0003_8000i32)
        .expect("low16");
    l.func_wrap("host", "wide", |n: i64| n).expect("wide");
    l.func_wrap(
        "host",
        "mix",
        |_p: i32, len: i32, v: f32, n: i64, k: i32, b: i32| mix(len, v, n, k, b),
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
fn f32_rounds_to_nearest_when_converted() {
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
fn a_conversion_stops_outside_the_type() {
    assert_eq!(both("u", &[Arg::I(0)]), Got::I(0));
    assert_eq!(
        both("u", &[Arg::I(i64::from(u32::MAX))]),
        Got::I(i64::from(u32::MAX))
    );
    let past = Got::Trap(TrapKind::Convert, U_LINE);
    assert_eq!(both("u", &[Arg::I(i64::from(u32::MAX) + 1)]), past);
    assert_eq!(both("u", &[Arg::I(-1)]), past);
    assert_eq!(both("u", &[Arg::I(i64::MIN)]), past);
    for n in [0, -1, i64::from(i32::MIN), i64::from(i32::MAX)] {
        assert_eq!(both("i", &[Arg::I(n)]), Got::I(n));
    }
    assert!(matches!(
        both("i", &[Arg::I(i64::from(i32::MAX) + 1)]),
        Got::Trap(TrapKind::Convert, _)
    ));
}

#[test]
fn small_integers_from_the_host_are_cut_to_their_type() {
    assert_eq!(both("low", &[]), Got::I(255 * 100_000 - 32768));
}

#[test]
fn u64_crosses_whole() {
    assert_eq!(both("w", &[Arg::I(i64::MAX)]), Got::I(i64::MAX / 2));
    assert!(matches!(
        both("w", &[Arg::I(-1)]),
        Got::Trap(TrapKind::Convert, _)
    ));
}

#[test]
fn every_type_mixes_in_one_call() {
    assert_eq!(
        both("m", &[Arg::F(0.5), Arg::I(10)]),
        Got::F(2.0 + 0.5 + 7.0 + 10.0 - 3.0)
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
fn imports_take_the_wasm_types_of_their_wit_types() {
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
    assert_eq!(of("low8"), ("low8".into(), vec![], vec![ValType::I32]));
    assert_eq!(
        of("wide"),
        ("wide".into(), vec![ValType::I64], vec![ValType::I64])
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
                ValType::I32,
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
    assert_eq!(
        mix.func.param_types(),
        [Wit::String, Wit::F32, Wit::S64, Wit::U32, Wit::S8]
    );
    assert_eq!(mix.func.result, Some(Wit::F64));
    let i = out.interface.import("echoI").expect("echoI");
    assert_eq!(i.func.param_types(), [Wit::S32]);
    assert_eq!(i.func.result, Some(Wit::S32));
    assert_eq!(
        out.interface.import("low16").expect("low16").func.result,
        Some(Wit::S16)
    );
    assert_eq!(
        out.interface
            .import("wide")
            .expect("wide")
            .func
            .param_types(),
        [Wit::U64]
    );
}

const ASYNC_SRC: &str = "declare class Node {
  setOpacity(v: f32): void;
  width(): f32;
}
declare function node(k: u32): Node;
declare function loadAlpha(k: u32): Promise<f32>;

export async function fade(k: u32): Promise<f32> {
  const n = node(k);
  const a = await loadAlpha(k);
  n.setOpacity(a / 2);
  const w = n.width();
  drop(n);
  return w;
}
";

#[test]
fn methods_async_results_and_exports_take_them_too() {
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
  export fade: async func(k: u32) -> f32;
}",
    )
    .expect("parses");
    let body = &ASYNC_SRC[ASYNC_SRC.find("export ").expect("an export")..];
    tsw::compile_for(body, &w).expect("fits the world");
    assert_eq!(
        w.declarations(),
        "declare class Node {\n  setOpacity(v: f32): void;\n  width(): f32;\n}\ndeclare function node(k: u32): Node;\ndeclare function loadAlpha(k: u32): Promise<f32>;\nexport declare function fade(a: u32): Promise<f32>;\n"
    );
}

#[test]
fn a_world_reads_every_number_type() {
    let w = World::parse(
        "world app {
  record pixel { r: u8, g: u8, b: u8, a: u8 }
  import tone: func(a: s8, b: s16, c: s32, d: s64, e: u16, f: u64) -> f32;
  export fill: func(p: pixel, n: u32) -> list<u8>;
}",
    )
    .expect("parses");
    let d = w.declarations();
    assert!(
        d.contains("type pixel = { r: u8; g: u8; b: u8; a: u8 };"),
        "{d}"
    );
    assert!(
        d.contains("declare function tone(a: i8, b: i16, c: i32, d: i64, e: u16, f: u64): f32;"),
        "{d}"
    );
    assert_eq!(
        World::from_declarations(&d)
            .expect("reads back")
            .declarations(),
        d
    );
    let src = "export function fill(p: pixel, n: u32): u8[] {
  const out: u8[] = [];
  for (let i: u32 = 0; i < n; i++) {
    out.push(p.r);
    out.push(toU8(tone(-1, 2, 3, 4, 5, 6)));
  }
  return out;
}
";
    tsw::compile_for(src, &w).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_world_that_wants_f64_rejects_f32() {
    let w = World::parse("world app { import echoF: func(v: f64) -> f64; }").expect("parses");
    let src = "declare function echoF(v: f32): f32;\n\nexport function f(x: f32): f32 {\n  return echoF(x);\n}\n";
    assert!(tsw::compile_for(src, &w).is_err());
}

#[test]
fn every_type_lives_in_the_program() {
    for src in [
        "export function f(x: f32): f32 {\n  return x * 2;\n}\n",
        "type P = { x: f32; n: u8 | null };\ndeclare function p(): P;\n\nexport function f(): f32 {\n  return p().x;\n}\n",
        "export function f(): u32 {\n  const n: u32 = 1;\n  return n + 4294967294;\n}\n",
        "declare function each(f: (v: f32) => void): void;\n\nexport function f(): void {\n  each((v) => {});\n}\n",
        "export function f(xs: i16[]): i16[] {\n  return xs.toSorted((a, b) => a - b);\n}\n",
    ] {
        tsw::compile(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    }
}
