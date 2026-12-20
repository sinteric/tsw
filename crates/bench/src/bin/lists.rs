use std::time::Instant;

use wasmtime::{Caller, Engine, Instance, Linker, Module, Store, TypedFunc};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/todos.ts");

type Round = (f64, f64, usize);

#[derive(Default)]
struct Host {
    builder: Option<i32>,
    events: Vec<i32>,
    applied: i64,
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
        "onEvent",
        |mut c: Caller<'_, Host>, _row: i64, h: i32| {
            c.data_mut().events.push(h);
        },
    )
    .unwrap();
    l.func_wrap(
        "host",
        "applyRow",
        |mut c: Caller<'_, Host>, id: i64, _p: i32, _len: i32, done: i32| -> i64 {
            c.data_mut().applied += 1;
            id + i64::from(done)
        },
    )
    .unwrap();
    l.func_wrap("host", "__keep", |_c: Caller<'_, Host>, _h: i32| {})
        .unwrap();
    l
}

fn link_unknown(l: &mut Linker<Host>, m: &Module) {
    l.define_unknown_imports_as_traps(m).unwrap();
}

struct App {
    store: Store<Host>,
    inst: Instance,
    reset: TypedFunc<(), ()>,
    list: TypedFunc<i64, i64>,
    build: TypedFunc<(i32, i64), i64>,
    event: TypedFunc<i32, i64>,
}

fn call_name(params: Vec<tsw::Wit>) -> String {
    tsw::call_export_name(&tsw::FuncType::new(params, Some(tsw::Wit::S64), false))
}

impl App {
    fn new(engine: &Engine, m: &Module, l: &Linker<Host>) -> App {
        let mut store = Store::new(engine, Host::default());
        let inst = l.instantiate(&mut store, m).unwrap();
        let reset = inst.get_typed_func(&mut store, "__reset").unwrap();
        let list = inst.get_typed_func(&mut store, "list").unwrap();
        let build = inst
            .get_typed_func(&mut store, &call_name(vec![tsw::Wit::S64]))
            .unwrap();
        let event = inst.get_typed_func(&mut store, &call_name(vec![])).unwrap();
        App {
            store,
            inst,
            reset,
            list,
            build,
            event,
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

    fn memory(&mut self) -> wasmtime::Memory {
        self.inst.get_memory(&mut self.store, "memory").unwrap()
    }
}

trait Kept {
    fn keep(&mut self, a: &mut App, fns: &[i32]);
    fn get(&mut self, a: &mut App, i: usize) -> i32;
    fn bytes(&self) -> usize;
}

#[derive(Default)]
struct Packed {
    blobs: Vec<(Vec<u8>, i32)>,
}

impl Kept for Packed {
    fn keep(&mut self, a: &mut App, fns: &[i32]) {
        for f in fns {
            let off = a.i32_fn("__pack", *f);
            let lo = a.global("__live_lo") as usize;
            let hi = a.global("__live_hi") as usize;
            let m = a.memory();
            self.blobs.push((m.data(&a.store)[lo..hi].to_vec(), off));
        }
    }

    fn get(&mut self, a: &mut App, i: usize) -> i32 {
        let (blob, off) = &self.blobs[i];
        let len = blob.len() as i32;
        let base = a.i32_fn("__blob", len) as usize;
        let m = a.memory();
        m.data_mut(&mut a.store)[base..base + blob.len()].copy_from_slice(blob);
        a.inst
            .get_typed_func::<(i32, i32), i32>(&mut a.store, "__unpack")
            .unwrap()
            .call(&mut a.store, (len, *off))
            .unwrap()
    }

    fn bytes(&self) -> usize {
        self.blobs.iter().map(|(b, _)| b.len()).sum()
    }
}

#[derive(Default)]
struct Held {
    fns: Vec<i32>,
    bytes: usize,
}

impl Kept for Held {
    fn keep(&mut self, a: &mut App, fns: &[i32]) {
        let before = a.global("__heap_base");
        let n = fns.len() as i32;
        let p = a
            .inst
            .get_typed_func::<(i32, i32, i32, i32), i32>(&mut a.store, "cabi_realloc")
            .unwrap()
            .call(&mut a.store, (0, 0, 4, n * 4))
            .unwrap() as usize;
        let bytes: Vec<u8> = fns.iter().flat_map(|f| f.to_le_bytes()).collect();
        let m = a.memory();
        m.data_mut(&mut a.store)[p..p + bytes.len()].copy_from_slice(&bytes);
        let at = a
            .inst
            .get_typed_func::<(i32, i32), i32>(&mut a.store, "__hold")
            .unwrap()
            .call(&mut a.store, (p as i32, n))
            .unwrap() as usize;
        let d = m.data(&a.store);
        self.fns = d[at..at + bytes.len()]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| i32::from_le_bytes(*w))
            .collect();
        self.bytes = (a.global("__heap_base") - before) as usize;
    }

    fn get(&mut self, _a: &mut App, i: usize) -> i32 {
        self.fns[i]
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
    let mut fns = vec![a.store.data().builder.unwrap()];
    fns.extend(a.store.data().events.iter().copied());
    let mut k = K::default();
    k.keep(&mut a, &fns);
    let t = Instant::now();
    let mut sum = 0;
    for i in 0..n {
        a.reset.call(&mut a.store, ()).unwrap();
        let b = k.get(&mut a, 0);
        sum += a.build.call(&mut a.store, (b, i)).unwrap();
    }
    let widen = t.elapsed().as_secs_f64() * 1e3;
    let want: i64 = (0..n).map(|i| i + i64::from(i % 3 == 0)).sum();
    assert_eq!(sum, want, "rows applied as native");
    let at = 1 + (n / 2) as usize;
    let t = Instant::now();
    let reps = 200;
    for _ in 0..reps {
        a.reset.call(&mut a.store, ()).unwrap();
        let h = k.get(&mut a, at);
        assert_eq!(
            a.event.call(&mut a.store, h).unwrap(),
            n / 2 * 2,
            "event result"
        );
    }
    let event = t.elapsed().as_secs_f64() * 1e6 / f64::from(reps);
    (widen, event, k.bytes())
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
    let mut l = linker(&engine);
    let m = Module::new(&engine, &wasm).unwrap();
    link_unknown(&mut l, &m);
    let held = m.exports().any(|e| e.name() == "__hold");
    println!("rows   way      widen ms   one event us   kept bytes");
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
