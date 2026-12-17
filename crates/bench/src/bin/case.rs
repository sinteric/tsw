use std::time::Instant;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/case.ts");
const ROWS: i64 = 10_000;
const RUNS: usize = 41;
const VARIANTS: [(&str, &str); 3] = [
    ("plain", "includes only, no case change"),
    ("hostLower", "host lower() per row"),
    ("ownLower", "toLowerCase() in wasm"),
];

fn fastest(xs: Vec<f64>) -> f64 {
    xs.into_iter().fold(f64::INFINITY, f64::min)
}

fn title(i: i64, k: i64) -> String {
    if k > 0 && i % k == 0 {
        format!("우유 사기 {i} MILK")
    } else {
        format!("Task {i}: Buy Milk and Bread")
    }
}

fn native(k: i64, f: impl Fn(&str) -> bool) -> (f64, i64) {
    let mut out = 0;
    let ms = fastest(
        (0..RUNS)
            .map(|_| {
                let t = Instant::now();
                out = (0..ROWS).filter(|i| f(&title(*i, k))).count() as i64;
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect(),
    );
    (ms, out)
}

macro_rules! engine {
    ($name:ident, $e:ident, $instantiate:ident) => {
        mod $name {
            use std::time::Instant;

            use $e::{Caller, Engine, Extern, Linker, Module, Store, TypedFunc};

            type Realloc = TypedFunc<(i32, i32, i32, i32), i32>;

            #[derive(Default)]
            pub(crate) struct Host {
                realloc: Option<Realloc>,
            }

            fn lower(mut c: Caller<'_, Host>, p: i32, len: i32, area: i32) {
                let m = c.get_export("memory").and_then(Extern::into_memory).unwrap();
                let at = p as usize;
                let low = std::str::from_utf8(&m.data(&c)[at..at + len as usize])
                    .unwrap()
                    .to_lowercase();
                let f = match c.data().realloc.clone() {
                    Some(f) => f,
                    None => {
                        let f = c
                            .get_export("cabi_realloc")
                            .and_then(Extern::into_func)
                            .unwrap()
                            .typed(&c)
                            .unwrap();
                        c.data_mut().realloc = Some(f.clone());
                        f
                    }
                };
                let q = f.call(&mut c, (0, 0, 1, low.len() as i32)).unwrap();
                let at = q as usize;
                let d = m.data_mut(&mut c);
                d[at..at + low.len()].copy_from_slice(low.as_bytes());
                let a = area as usize;
                d[a..a + 4].copy_from_slice(&q.to_le_bytes());
                d[a + 4..a + 8].copy_from_slice(&(low.len() as u32).to_le_bytes());
            }

            pub(crate) fn run(wasm: &[u8], export: &str, n: i64, k: i64, runs: usize) -> (f64, i64) {
                let engine = Engine::default();
                let module = Module::new(&engine, wasm).unwrap();
                let mut l = Linker::<Host>::new(&engine);
                l.func_wrap("host", "lower", lower).unwrap();
                let mut store = Store::new(&engine, Host::default());
                let inst = l.$instantiate(&mut store, &module).unwrap();
                let reset: TypedFunc<(), ()> = inst.get_typed_func(&mut store, "__reset").unwrap();
                let f: TypedFunc<(i64, i64), i64> = inst.get_typed_func(&mut store, export).unwrap();
                let mut out = 0;
                let ms = super::fastest(
                    (0..runs)
                        .map(|_| {
                            reset.call(&mut store, ()).unwrap();
                            let t = Instant::now();
                            out = f.call(&mut store, (n, k)).unwrap();
                            t.elapsed().as_secs_f64() * 1000.0
                        })
                        .collect(),
                );
                (ms, out)
            }
        }
    };
}

engine!(jit, wasmtime, instantiate);
engine!(interp, wasmi, instantiate_and_start);

const SETS: [(i64, &str); 3] = [(0, "ASCII only"), (10, "1 in 10 Korean"), (1, "all Korean")];

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let opts = tsw::Options {
        call_stack: std::env::var_os("TSW_CALL_STACK").is_some(),
        ..Default::default()
    };
    let wasm = tsw::compile_with(&src, &opts).unwrap().wasm;
    println!("== filter \"mil\" over {ROWS} titles made in wasm, ms per call, fastest of {RUNS}");
    for (k, set) in SETS {
        println!("-- {set}");
        println!("{:<32}{:>10}{:>10}{:>8}", "", "wasmi", "wasmtime", "rows");
        for (export, label) in VARIANTS {
            let (a, ra) = interp::run(&wasm, export, ROWS, k, RUNS);
            let (b, rb) = jit::run(&wasm, export, ROWS, k, RUNS);
            assert_eq!(ra, rb, "{export}: the engines agree");
            println!("{label:<32}{a:>10.2}{b:>10.2}{ra:>8}");
        }
        let (p, rp) = native(k, |t| t.contains("mil"));
        let (l, rl) = native(k, |t| t.to_lowercase().contains("mil"));
        println!("native Rust, includes only      {p:>20.2}{rp:>8}");
        println!("native Rust, to_lowercase       {l:>20.2}{rl:>8}");
    }
}
