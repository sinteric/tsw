use tsw_host::abi::{Params, ParamsOut};
use tsw_host::{Args, Cx, Engine, Error, Field, Host, Record, Value, Wit};

fn named(ws: Vec<Wit>) -> Vec<Field> {
    let name = |(i, w)| Field::new(tsw::param_name(i), w);
    ws.into_iter().enumerate().map(name).collect()
}

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

fn params(n: usize, ty: &str) -> String {
    (1..=n)
        .map(|i| format!("a{i}: {ty}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn args(n: usize) -> String {
    (1..=n)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Record, Debug, PartialEq, Clone, Copy)]
struct W17 {
    a1: i64,
    a2: i64,
    a3: i64,
    a4: i64,
    a5: i64,
    a6: i64,
    a7: i64,
    a8: i64,
    a9: i64,
    a10: i64,
    a11: i64,
    a12: i64,
    a13: i64,
    a14: i64,
    a15: i64,
    a16: i64,
    a17: i64,
}

impl W17 {
    fn sum(&self) -> i64 {
        [
            self.a1, self.a2, self.a3, self.a4, self.a5, self.a6, self.a7, self.a8, self.a9,
            self.a10, self.a11, self.a12, self.a13, self.a14, self.a15, self.a16, self.a17,
        ]
        .iter()
        .enumerate()
        .map(|(i, x)| x * (i64::try_from(i).unwrap_or(0) + 1))
        .sum()
    }
}

fn weighted() -> i64 {
    (1..=17).map(|i| i * i).sum()
}

struct A17([i64; 17]);

impl Args for A17 {
    fn wits() -> Vec<Wit> {
        vec![Wit::S64; 17]
    }

    fn lift(_: &mut Params<'_, '_>) -> Result<Self, Error> {
        Err(Error::host("not used"))
    }

    fn lower(&self, p: &mut ParamsOut<'_>) -> Result<(), Error> {
        for &x in &self.0 {
            p.put(|w, wr| wr.s64(w, x))?;
        }
        Ok(())
    }
}

struct B17(u32);

impl Args for B17 {
    fn wits() -> Vec<Wit> {
        let mut w = vec![Wit::S64; 16];
        w.push(Wit::U32);
        w
    }

    fn lift(_: &mut Params<'_, '_>) -> Result<Self, Error> {
        Err(Error::host("not used"))
    }

    fn lower(&self, p: &mut ParamsOut<'_>) -> Result<(), Error> {
        for _ in 0..16 {
            p.put(|w, wr| wr.s64(w, 0))?;
        }
        p.put(|w, wr| wr.u32(w, self.0))
    }
}

fn spilled_import(name: &str, ret: &str) -> (tsw::Output, tsw::Interface) {
    let src = format!(
        "declare function {name}({}): {ret};\nexport function f(): i64 {{ return toI64({name}({})); }}",
        params(17, "i64"),
        args(17)
    );
    let out = build(&src);
    let mut iface = out.interface.clone();
    let item = iface
        .imports
        .iter_mut()
        .find(|i| i.name == name)
        .unwrap_or_else(|| panic!("no import {name}"));
    item.func.params = named(vec![W17::wit()]);
    (out, iface)
}

#[test]
fn an_import_with_17_numbers_passes_them_through_memory() {
    let (out, iface) = spilled_import("h17", "i64");
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func("h17", |_: &mut Cx<'_, ()>, w: W17| -> Result<i64, Error> {
            Ok(w.sum())
        });
        let mut p = h
            .instantiate_wasm(&tsw::write_interface(&out.wasm, &iface), ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let r: i64 = p.call("f", ()).unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(r, weighted(), "{e:?}");
    }
}

#[test]
fn a_small_int_import_with_17_numbers_passes_them_through_memory() {
    let (out, iface) = spilled_import("n17", "i32");
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func("n17", |_: &mut Cx<'_, ()>, w: W17| -> Result<i32, Error> {
            i32::try_from(w.sum()).map_err(|_| Error::host("too big"))
        });
        let mut p = h
            .instantiate_wasm(&tsw::write_interface(&out.wasm, &iface), ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let r: i64 = p.call("f", ()).unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(r, weighted(), "{e:?}");
    }
}

#[test]
fn an_export_with_17_numbers_reads_them_from_memory() {
    let out = build(&format!(
        "export function e17({}): i64 {{ return a1 + a2 * 2 + a17 * 100; }}",
        params(17, "i64")
    ));
    let mut a = [0i64; 17];
    for (x, v) in a.iter_mut().zip(1..) {
        *x = v;
    }
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let r: i64 = p
            .call("e17", A17(a))
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(r, 1 + 4 + 1700, "{e:?}");
    }
}

#[derive(Record, Debug, PartialEq, Clone, Copy)]
struct Quad {
    a: i64,
    b: i64,
    c: f64,
    d: f64,
}

#[test]
fn a_function_goes_with_parameters_in_memory() {
    let src = r#"
type Quad = { a: i64; b: i64; c: f64; d: f64 };
declare function wide(f: (v: i64) => i64, p: Quad, q: Quad, r: Quad, s: Quad): i64;
export function go(k: i64): i64 {
  const p: Quad = { a: 1, b: 2, c: 0.5, d: 0.25 };
  const q: Quad = { a: 10, b: 20, c: 0.5, d: 0.25 };
  return wide((v) => v * k, p, q, p, q);
}
"#;
    let out = build(src);
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func(
            "wide",
            |cx: &mut Cx<'_, ()>,
             f: tsw_host::GuestFn<(i64,), i64>,
             p: Quad,
             q: Quad,
             r: Quad,
             s: Quad|
             -> Result<i64, Error> {
                let v = cx.call(&f, (p.a + q.b + r.b + s.a,))?;
                Ok(v)
            },
        );
        let mut p = h
            .instantiate(&out, ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        let r: i64 = p
            .call("go", (3_i64,))
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(r, (1 + 20 + 2 + 10) * 3, "{e:?}");
    }
}

#[derive(Record, Debug, PartialEq, Clone, Copy)]
struct Bn {
    b: u32,
    n: i64,
}

const BOOLS: &str = r#"
type Bn = { b: boolean; n: i64 };
declare function getB(): boolean;
declare function getBn(): Bn;
export function t(b: boolean): i64 {
  if (b === true) { return 1; }
  if (b) { return 2; }
  return 0;
}
export function s(BOOL_PARAMS, b: boolean): i64 {
  if (b === true) { return 1; }
  if (b) { return 2; }
  return 0;
}
export function v(): i64 {
  const r = getBn();
  if (r.b === true) { return 1; }
  if (r.b) { return 2; }
  return 0;
}
export function u(): i64 {
  const b = getB();
  if (b === true) { return 1; }
  if (b) { return 2; }
  return 0;
}
"#;

#[test]
fn a_boolean_from_the_host_is_true_or_false() {
    let out = build(&BOOLS.replace("BOOL_PARAMS", &params(16, "i64")));
    let mut iface = out.interface.clone();
    for item in &mut iface.exports {
        if item.name == "t" {
            item.func.params = named(vec![Wit::U32]);
        }
        if item.name == "s" {
            item.func.params = named(B17::wits());
        }
    }
    for item in &mut iface.imports {
        if item.name == "getB" {
            item.func.result = Some(Wit::U32);
        }
        if item.name == "getBn" {
            item.func.result = Some(Bn::wit());
        }
    }
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func("getB", |_: &mut Cx<'_, ()>| -> Result<u32, Error> { Ok(2) });
        h.func("getBn", |_: &mut Cx<'_, ()>| -> Result<Bn, Error> {
            Ok(Bn { b: 2, n: 5 })
        });
        let mut p = h
            .instantiate_wasm(&tsw::write_interface(&out.wasm, &iface), ())
            .unwrap_or_else(|err| panic!("{e:?}: {err}"));
        for (arg, want) in [(0u32, 0i64), (1, 1), (2, 1)] {
            let r: i64 = p
                .call("t", (arg,))
                .unwrap_or_else(|err| panic!("{e:?}: {err}"));
            assert_eq!(r, want, "{e:?}: t({arg})");
        }
        for (arg, want) in [(0u32, 0i64), (1, 1), (2, 1)] {
            let r: i64 = p
                .call("s", B17(arg))
                .unwrap_or_else(|err| panic!("{e:?}: {err}"));
            assert_eq!(r, want, "{e:?}: s(.., {arg})");
        }
        let r: i64 = p.call("u", ()).unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(r, 1, "{e:?}: u()");
        let r: i64 = p.call("v", ()).unwrap_or_else(|err| panic!("{e:?}: {err}"));
        assert_eq!(r, 1, "{e:?}: v()");
    }
}
