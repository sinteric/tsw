use std::time::Instant;

use wasmtime::{Caller, Engine, Instance, Linker, Module, Store, TypedFunc};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/todos.ts");

type Round = (f64, f64, usize);

#[derive(Default)]
struct Host {
    builder: Option<i32>,
    clicks: Vec<i32>,
    painted: i64,
}

fn linker(engine: &Engine) -> Linker<Host> {
    let mut l = Linker::new(engine);
    l.func_wrap(
        "host",
        "rows",
        |mut c: Caller<'_, Host>, _n: i64, h: i32| {
            c.data_mut().builder = Some(h);
        },
    )
    .unwrap();
    l.func_wrap(
        "host",
        "onClick",
        |mut c: Caller<'_, Host>, _row: i64, h: i32| {
            c.data_mut().clicks.push(h);
        },
    )
    .unwrap();
    l.func_wrap(
        "host",
        "paintRow",
        |mut c: Caller<'_, Host>, id: i64, _p: i32, _len: i32, done: i32| -> i64 {
            c.data_mut().painted += 1;
            id + i64::from(done)
        },
    )
    .unwrap();
    l.func_wrap("host", "__keep", |_c: Caller<'_, Host>, _h: i32| {})
        .unwrap();
    l
}

struct App {
    store: Store<Host>,
    inst: Instance,
    reset: TypedFunc<(), ()>,
    list: TypedFunc<i64, i64>,
    build: TypedFunc<(i32, i32, i64), i64>,
    click: TypedFunc<(i32, i32), i64>,
}

impl App {
    fn new(engine: &Engine, m: &Module, l: &Linker<Host>) -> App {
        let mut store = Store::new(engine, Host::default());
        let inst = l.instantiate(&mut store, m).unwrap();
        let reset = inst.get_typed_func(&mut store, "__reset").unwrap();
        let list = inst.get_typed_func(&mut store, "list").unwrap();
        let build = inst.get_typed_func(&mut store, "[fn]rows.build").unwrap();
        let click = inst.get_typed_func(&mut store, "[fn]onClick.f").unwrap();
        App {
            store,
            inst,
            reset,
            list,
            build,
            click,
        }
    }

    fn global(&mut self, n: &str) -> i32 {
        self.inst
            .get_global(&mut self.store, n)
            .unwrap()
            .get(&mut self.store)
            .i32()
            .unwrap()
    }

    fn i32_fn(&mut self, n: &str, a: i32) -> i32 {
        self.inst
            .get_typed_func::<i32, i32>(&mut self.store, n)
            .unwrap()
            .call(&mut self.store, a)
            .unwrap()
    }
}

trait Kept {
    fn keep(&mut self, a: &mut App);
    fn fns(&mut self, a: &mut App) -> i32;
    fn bytes(&self) -> usize;
}

#[derive(Default)]
struct Packed {
    blob: Vec<u8>,
    off: i32,
}

impl Kept for Packed {
    fn keep(&mut self, a: &mut App) {
        let fns = a.global("__fns");
        self.off = a.i32_fn("__pack", fns);
        let lo = a.global("__live_lo") as usize;
        let hi = a.global("__live_hi") as usize;
        let m = a.inst.get_memory(&mut a.store, "memory").unwrap();
        self.blob = m.data(&a.store)[lo..hi].to_vec();
    }

    fn fns(&mut self, a: &mut App) -> i32 {
        let len = self.blob.len() as i32;
        let base = a.i32_fn("__blob", len) as usize;
        let m = a.inst.get_memory(&mut a.store, "memory").unwrap();
        m.data_mut(&mut a.store)[base..base + self.blob.len()].copy_from_slice(&self.blob);
        a.inst
            .get_typed_func::<(i32, i32), i32>(&mut a.store, "__unpack")
            .unwrap()
            .call(&mut a.store, (len, self.off))
            .unwrap()
    }

    fn bytes(&self) -> usize {
        self.blob.len()
    }
}

#[derive(Default)]
struct Held {
    fns: i32,
    bytes: usize,
}

impl Kept for Held {
    fn keep(&mut self, a: &mut App) {
        let before = a.global("__heap_base");
        let fns = a.global("__fns");
        self.fns = a.i32_fn("__hold", fns);
        self.bytes = (a.global("__heap_base") - before) as usize;
    }

    fn fns(&mut self, _a: &mut App) -> i32 {
        self.fns
    }

    fn bytes(&self) -> usize {
        self.bytes
    }
}

fn round<K: Kept + Default>(
    engine: &Engine,
    m: &Module,
    l: &Linker<Host>,
    n: i64,
) -> (f64, f64, usize) {
    let mut a = App::new(engine, m, l);
    a.reset.call(&mut a.store, ()).unwrap();
    assert_eq!(a.list.call(&mut a.store, n).unwrap(), n, "list returns n");
    let mut k = K::default();
    k.keep(&mut a);
    let b = a.store.data().builder.unwrap();
    let t = Instant::now();
    let mut sum = 0;
    for i in 0..n {
        a.reset.call(&mut a.store, ()).unwrap();
        let fns = k.fns(&mut a);
        sum += a.build.call(&mut a.store, (fns, b, i)).unwrap();
    }
    let widen = t.elapsed().as_secs_f64() * 1e3;
    let want: i64 = (0..n).map(|i| i + i64::from(i % 3 == 0)).sum();
    assert_eq!(sum, want, "rows painted as native");
    let h = a.store.data().clicks[(n / 2) as usize];
    let t = Instant::now();
    let reps = 200;
    for _ in 0..reps {
        a.reset.call(&mut a.store, ()).unwrap();
        let fns = k.fns(&mut a);
        assert_eq!(
            a.click.call(&mut a.store, (fns, h)).unwrap(),
            n / 2 * 2,
            "click result"
        );
    }
    let click = t.elapsed().as_secs_f64() * 1e6 / f64::from(reps);
    (widen, click, k.bytes())
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let opts = tsw::Options {
        call_stack: std::env::var_os("TSW_CALL_STACK").is_some(),
        ..Default::default()
    };
    let wasm = tsw::compile_with(&src, &opts).unwrap().wasm;
    let engine = Engine::default();
    let l = linker(&engine);
    let m = Module::new(&engine, &wasm).unwrap();
    let held = m.exports().any(|e| e.name() == "__hold");
    println!("rows   way      widen ms   one click us   kept bytes");
    for n in [1000, 3000] {
        let mut runs: Vec<(&str, Vec<Round>)> = vec![("packed", vec![])];
        if held {
            runs.push(("held", vec![]));
        }
        for _ in 0..5 {
            for (name, v) in &mut runs {
                v.push(if *name == "packed" {
                    round::<Packed>(&engine, &m, &l, n)
                } else {
                    round::<Held>(&engine, &m, &l, n)
                });
            }
        }
        for (name, v) in runs {
            let w = median(v.iter().map(|x| x.0).collect());
            let c = median(v.iter().map(|x| x.1).collect());
            println!("{n:<6} {name:<8} {w:>9.2} {c:>14.2} {:>12}", v[0].2);
        }
    }
}
