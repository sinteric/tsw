use std::time::Instant;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/errors.ts");
const CALLS: i64 = 1_000_000;
const RUNS: usize = 11;
const VARIANTS: [(&str, &str); 8] = [
    ("plain", "a call that cannot throw"),
    ("mayThrow", "a call that may throw"),
    ("mayBeNull", "a call that may give null"),
    ("tried", "try around a call, no throw"),
    ("finished", "try ... finally, no throw"),
    ("thrown", "a throw caught each time"),
    ("treePlain", "recursion, cannot throw"),
    ("treeMayThrow", "recursion, may throw"),
];

fn fastest(xs: Vec<f64>) -> f64 {
    xs.into_iter().fold(f64::INFINITY, f64::min)
}

macro_rules! engine {
    ($name:ident, $e:ident, $instantiate:ident) => {
        mod $name {
            use std::time::Instant;

            use $e::{Engine, Linker, Module, Store, TypedFunc};

            pub(crate) fn run(wasm: &[u8], export: &str, n: i64, k: i64, runs: usize) -> (f64, i64) {
                let engine = Engine::default();
                let module = Module::new(&engine, wasm).unwrap();
                let l = Linker::<()>::new(&engine);
                let mut store = Store::new(&engine, ());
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

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let wasm = tsw::compile(&src).unwrap().wasm;
    let t = Instant::now();
    println!("== {CALLS} calls (recursion: 21,891), ms, fastest of {RUNS}");
    println!("{:<32}{:>10}{:>10}", "", "wasmi", "wasmtime");
    for (export, label) in VARIANTS {
        let (a, ra) = interp::run(&wasm, export, CALLS, 0, RUNS);
        let (b, rb) = jit::run(&wasm, export, CALLS, 0, RUNS);
        assert_eq!(ra, rb, "{export}: the engines agree");
        println!("{label:<32}{a:>10.2}{b:>10.2}");
    }
    eprintln!("took {:.1}s", t.elapsed().as_secs_f64());
}
