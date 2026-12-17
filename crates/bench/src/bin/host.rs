use std::hint::black_box;
use std::time::Instant;

use tsw_host::{Cx, Engine, Error, Host};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/host.ts");
const CALLS: u32 = 20_000;
const PINGS: i64 = 20_000;
const ROUNDS: usize = 9;

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(f64::total_cmp);
    xs[xs.len() / 2]
}

fn per_call(n: u32, mut f: impl FnMut()) -> f64 {
    median(
        (0..ROUNDS)
            .map(|_| {
                let t = Instant::now();
                for _ in 0..n {
                    f();
                }
                t.elapsed().as_secs_f64() * 1e9 / f64::from(n)
            })
            .collect(),
    )
}

struct Row {
    engine: &'static str,
    direct: f64,
    direct_reset: f64,
    invoke: f64,
    call: f64,
    budget: f64,
    str_direct: f64,
    str_crate: f64,
    import_direct: f64,
    import_crate: f64,
}

macro_rules! direct {
    ($name:ident, $e:ident) => {
        mod $name {
            use $e::{Caller, Engine, Extern, Func, Instance, Module, Store, TypedFunc};

            use super::{CALLS, PINGS, black_box, per_call};

            pub(crate) struct Direct {
                pub(crate) plain: f64,
                pub(crate) reset: f64,
                pub(crate) string: f64,
                pub(crate) import: f64,
            }

            pub(crate) fn run(wasm: &[u8]) -> Direct {
                let engine = Engine::default();
                let module = Module::new(&engine, wasm).unwrap();
                let mut store = Store::new(&engine, ());
                let inc = Func::wrap(&mut store, |_: Caller<'_, ()>, x: i64| x + 1);
                let inst = Instance::new(&mut store, &module, &[Extern::Func(inc)]).unwrap();
                let add: TypedFunc<(i64, i64), i64> =
                    inst.get_typed_func(&mut store, "add").unwrap();
                let reset: TypedFunc<(), ()> = inst.get_typed_func(&mut store, "__reset").unwrap();
                let greet: TypedFunc<(i32, i32), i32> =
                    inst.get_typed_func(&mut store, "greet").unwrap();
                let realloc: TypedFunc<(i32, i32, i32, i32), i32> =
                    inst.get_typed_func(&mut store, "cabi_realloc").unwrap();
                let ping: TypedFunc<i64, i64> = inst.get_typed_func(&mut store, "ping").unwrap();
                let memory = inst.get_memory(&mut store, "memory").unwrap();
                let plain = per_call(CALLS, || {
                    black_box(add.call(&mut store, (black_box(2), 3)).unwrap());
                });
                let reset_t = per_call(CALLS, || {
                    reset.call(&mut store, ()).unwrap();
                    black_box(add.call(&mut store, (black_box(2), 3)).unwrap());
                });
                let string = per_call(CALLS, || {
                    reset.call(&mut store, ()).unwrap();
                    let s = b"world";
                    let p = realloc.call(&mut store, (0, 0, 1, 5)).unwrap();
                    let at = usize::try_from(p).unwrap();
                    memory.data_mut(&mut store)[at..at + s.len()].copy_from_slice(s);
                    let r = greet.call(&mut store, (p, 5)).unwrap();
                    let r = usize::try_from(r).unwrap();
                    let d = memory.data(&store);
                    let q = usize::try_from(u32::from_le_bytes(d[r..r + 4].try_into().unwrap()))
                        .unwrap();
                    let n = usize::try_from(u32::from_le_bytes(
                        d[r + 4..r + 8].try_into().unwrap(),
                    ))
                    .unwrap();
                    black_box(String::from_utf8(d[q..q + n].to_vec()).unwrap());
                });
                let import = per_call(1, || {
                    reset.call(&mut store, ()).unwrap();
                    assert_eq!(ping.call(&mut store, PINGS).unwrap(), PINGS, "ping");
                }) / f64::from(u32::try_from(PINGS).unwrap());
                Direct {
                    plain,
                    reset: reset_t,
                    string,
                    import,
                }
            }
        }
    };
}

direct!(wasmi_direct, wasmi);
direct!(wasmtime_direct, wasmtime);

fn through_crate(e: Engine, out: &tsw::Output) -> (f64, f64, f64, f64, f64) {
    let mut h = Host::<()>::new(e);
    h.func("inc", |_: &mut Cx<'_, ()>, x: i64| -> Result<i64, Error> {
        Ok(x + 1)
    });
    let mut p = h.instantiate(out, ()).unwrap();
    let add = p.func::<(i64, i64), i64>("add").unwrap();
    let invoke = per_call(CALLS, || {
        black_box(p.invoke(&add, (black_box(2), 3)).unwrap());
    });
    let call = per_call(CALLS, || {
        black_box(p.call::<(i64, i64), i64>("add", (black_box(2), 3)).unwrap());
    });
    p.set_budget(Some(1_000_000));
    let budget = per_call(CALLS, || {
        black_box(p.invoke(&add, (black_box(2), 3)).unwrap());
    });
    p.set_budget(None);
    let greet = p.func::<(String,), String>("greet").unwrap();
    let string = per_call(CALLS, || {
        black_box(p.invoke(&greet, ("world".to_owned(),)).unwrap());
    });
    let ping = p.func::<(i64,), i64>("ping").unwrap();
    let import = per_call(1, || {
        assert_eq!(p.invoke(&ping, (PINGS,)).unwrap(), PINGS, "ping");
    }) / f64::from(u32::try_from(PINGS).unwrap());
    (invoke, call, budget, string, import)
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let out = tsw::compile(&src).unwrap();
    let mut rows = Vec::new();
    for e in Engine::ALL {
        let (name, d) = match e {
            Engine::Wasmi => {
                let d = wasmi_direct::run(&out.wasm);
                ("wasmi", (d.plain, d.reset, d.string, d.import))
            }
            Engine::Wasmtime => {
                let d = wasmtime_direct::run(&out.wasm);
                ("wasmtime", (d.plain, d.reset, d.string, d.import))
            }
        };
        let (invoke, call, budget, string, import) = through_crate(*e, &out);
        rows.push(Row {
            engine: name,
            direct: d.0,
            direct_reset: d.1,
            invoke,
            call,
            budget,
            str_direct: d.2,
            str_crate: string,
            import_direct: d.3,
            import_crate: import,
        });
    }
    println!("ns per call, median of {ROUNDS} rounds");
    println!(
        "{:<9} {:>10} {:>13} {:>13} {:>13} {:>13} {:>11} {:>10} {:>12} {:>11}",
        "engine",
        "add direct",
        "add +__reset",
        "add invoke",
        "add call",
        "add budget",
        "str direct",
        "str crate",
        "host direct",
        "host crate"
    );
    for r in rows {
        println!(
            "{:<9} {:>10.0} {:>13.0} {:>13.0} {:>13.0} {:>13.0} {:>11.0} {:>10.0} {:>12.1} {:>11.1}",
            r.engine,
            r.direct,
            r.direct_reset,
            r.invoke,
            r.call,
            r.budget,
            r.str_direct,
            r.str_crate,
            r.import_direct,
            r.import_crate
        );
    }
}
