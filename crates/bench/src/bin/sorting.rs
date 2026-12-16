use std::time::Instant;

use wasmtime::{Engine, Linker, Module, Store, TypedFunc};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/sorting.ts");
const RUNS: usize = 9;

struct Todo {
    id: i64,
    hours: i64,
}

fn rows(n: i64) -> Vec<Todo> {
    let mut s: i64 = 12345;
    (0..n)
        .map(|i| {
            s = (s * 1103515245 + 12345) % 2147483648;
            Todo {
                id: i,
                hours: s % 100,
            }
        })
        .collect()
}

fn digest(ts: &[Todo]) -> i64 {
    ts.iter()
        .enumerate()
        .fold(17, |h, (i, t)| (h * 31 + t.id + i as i64) % 1000000007)
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(f64::total_cmp);
    xs[xs.len() / 2]
}

fn time(f: &mut impl FnMut() -> i64) -> (f64, i64) {
    let mut out = 0;
    let ms = median(
        (0..RUNS)
            .map(|_| {
                let t = Instant::now();
                out = f();
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect(),
    );
    (ms, out)
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let wasm = tsw::compile(&src).unwrap().wasm;
    let engine = Engine::default();
    let module = Module::new(&engine, &wasm).unwrap();
    let mut store = Store::new(&engine, ());
    let inst = Linker::new(&engine)
        .instantiate(&mut store, &module)
        .unwrap();
    let reset: TypedFunc<(), ()> = inst.get_typed_func(&mut store, "__reset").unwrap();
    let mut export =
        |name: &str| -> TypedFunc<i64, i64> { inst.get_typed_func(&mut store, name).unwrap() };
    let (unsorted, builtin, by_hand) = (export("unsorted"), export("builtin"), export("byHand"));
    println!("== sorting {SAMPLE}: rows sorted by hours, median of {RUNS} runs");
    for n in [1_000, 10_000, 100_000] {
        let mut run = |f: &TypedFunc<i64, i64>| {
            time(&mut || {
                let r = f.call(&mut store, n).unwrap();
                reset.call(&mut store, ()).unwrap();
                r
            })
        };
        let (base, _) = run(&unsorted);
        let (b, rb) = run(&builtin);
        let (h, rh) = run(&by_hand);
        let (native, rn) = time(&mut || {
            let mut ts = rows(n);
            ts.sort_by_key(|t| t.hours);
            digest(&ts)
        });
        let (native_base, _) = time(&mut || digest(&rows(n)));
        assert_eq!((rb, rh), (rn, rn), "results differ from native at n = {n}");
        println!(
            "n = {n}: making the rows {base:.2} ms; sort {:.2} ms, hand-written merge sort {:.2} ms, native Rust sort_by_key {:.2} ms",
            b - base,
            h - base,
            native - native_base
        );
    }
}
