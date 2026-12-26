use std::time::Instant;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/math.ts");
const CALLS: i64 = 10_000;
const RUNS: usize = 21;

fn fastest(xs: impl Iterator<Item = f64>) -> f64 {
    xs.fold(f64::INFINITY, f64::min) * 1e9 / CALLS as f64
}

macro_rules! engine {
    ($name:ident, $e:ident, $instantiate:ident) => {
        mod $name {
            use std::time::Instant;

            use $e::{Engine, Linker, Module, Store, TypedFunc};

            use super::{CALLS, RUNS, fastest};

            pub(crate) fn run(wasm: &[u8], export: &str) -> (f64, f64) {
                let engine = Engine::default();
                let module = Module::new(&engine, wasm).unwrap();
                let mut store = Store::new(&engine, ());
                let linker = Linker::<()>::new(&engine);
                let inst = linker.$instantiate(&mut store, &module).unwrap();
                let reset: TypedFunc<(), ()> = inst.get_typed_func(&mut store, "__reset").unwrap();
                let f: TypedFunc<i64, f64> = inst.get_typed_func(&mut store, export).unwrap();
                let mut out = 0.0;
                let ns = fastest((0..RUNS).map(|_| {
                    reset.call(&mut store, ()).unwrap();
                    let t = Instant::now();
                    out = f.call(&mut store, CALLS).unwrap();
                    t.elapsed().as_secs_f64()
                }));
                (ns, out)
            }
        }
    };
}

engine!(jit, wasmtime, instantiate);
engine!(interp, wasmi, instantiate_and_start);

fn over(step: impl Fn(f64, f64) -> f64) -> f64 {
    let mut out = 0.0;
    fastest((0..RUNS).map(|_| {
        let t = Instant::now();
        out = (0..CALLS).fold(std::hint::black_box(0.5), |sum, i| step(sum, i as f64));
        std::hint::black_box(out);
        t.elapsed().as_secs_f64()
    }))
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let wasm = tsw::compile(&src).unwrap().wasm;
    let native = [
        ("sin", over(|sum, i| sum + (sum + i).sin())),
        ("tan", over(|sum, i| (sum + i).tan())),
        ("atan2", over(|sum, i| sum.atan2(i - 50.0))),
        ("log", over(|sum, i| (sum * sum + i + 1.0).ln())),
        ("exp", over(|sum, _| (-sum).exp())),
        (
            "power",
            over(|sum, _| {
                let next = (sum + 1.0).powf(1.7);
                if next > 100.0 { 0.5 } else { next }
            }),
        ),
        ("square", over(|sum, _| (sum - 1.5).powi(2) / 3.0)),
        ("sides", over(|sum, _| sum.hypot(3.0) / 2.0)),
        (
            "hex",
            over(|sum, i| sum + format!("{:x}", i as i64 * 7919).len() as f64),
        ),
        (
            "binary",
            over(|sum, i| sum + format!("{:b}", i as i64).len() as f64),
        ),
        (
            "precision",
            over(|sum, i| sum + format!("{:.4e}", i / 7.0).len() as f64),
        ),
        (
            "exponential",
            over(|sum, i| sum + format!("{:.5e}", i / 7.0).len() as f64),
        ),
    ];
    println!("== ns a call, fastest of {RUNS} runs of {CALLS} calls");
    println!("{:<14}{:>10}{:>10}{:>10}", "", "wasmi", "wasmtime", "Rust");
    for (export, rust) in native {
        let (slow, a) = interp::run(&wasm, export);
        let (fast, b) = jit::run(&wasm, export);
        assert_eq!(a.to_bits(), b.to_bits(), "{export}: the engines agree");
        println!("{export:<14}{slow:>10.1}{fast:>10.1}{rust:>10.1}");
    }
}
