use std::collections::{HashMap, HashSet};
use std::time::Instant;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/maps.ts");
const RUNS: usize = 9;
const EXPORTS: [&str; 7] = [
    "numbers", "words", "record", "members", "constant", "union", "keys",
];
const COLORS: [&str; 10] = [
    "red", "orange", "yellow", "green", "blue", "indigo", "violet", "black", "white", "gray",
];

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

fn numbers(n: i64) -> i64 {
    let mut m = HashMap::<i64, usize>::new();
    let mut held: Vec<(i64, i64)> = vec![];
    let mut s: i64 = 12345;
    for _ in 0..n {
        s = (s * 1103515245 + 12345) % 2147483648;
        let at = *m.entry(s % n).or_insert_with_key(|k| {
            held.push((*k, 0));
            held.len() - 1
        });
        held[at].1 += 1;
    }
    held.iter()
        .fold(17, |h, (k, v)| (h * 31 + k * v) % 1000000007)
}

fn words(n: i64) -> i64 {
    let mut m = HashMap::<String, usize>::new();
    let mut held: Vec<(i64, i64)> = vec![];
    for i in 0..n {
        let at = *m
            .entry(format!("task {}", i % 1000))
            .or_insert_with_key(|k| {
                held.push((k.len() as i64, 0));
                held.len() - 1
            });
        held[at].1 += i;
    }
    held.iter()
        .fold(17, |h, (k, v)| (h * 31 + k * v) % 1000000007)
}

fn members(n: i64) -> i64 {
    let mut s: HashSet<i64> = (0..n).map(|i| i * 7).collect();
    let found = (0..n).filter(|i| s.contains(i)).count() as i64;
    for i in (0..n).step_by(2) {
        s.remove(&(i * 7));
    }
    found * 1000 + s.len() as i64
}

fn constant(n: i64) -> i64 {
    let m: HashMap<&str, i64> = COLORS.into_iter().zip(1..).collect();
    let names: Vec<&str> = COLORS.into_iter().chain(["pink", "teal"]).collect();
    (0..n)
        .map(|i| m.get(names[i as usize % 12]).copied().unwrap_or(0))
        .sum()
}

fn union(n: i64) -> i64 {
    let hours = [72, 24, 8, 1];
    let mut spent = [0_i64; 4];
    for i in 0..n {
        let level = std::hint::black_box(i as usize % 4);
        spent[level] += hours[level];
    }
    spent.iter().fold(0, |a, b| a * 3 + b)
}

fn keys(n: i64) -> i64 {
    (0..n)
        .map(|i| format!("task {}", i % 1000).len() as i64)
        .sum()
}

macro_rules! engine {
    ($name:ident, $crate_:ident, $instantiate:ident) => {
        mod $name {
            use $crate_::{Engine, Linker, Module, Store, TypedFunc};

            pub(crate) struct Maps {
                store: Store<()>,
                reset: TypedFunc<(), ()>,
                fns: [TypedFunc<i64, i64>; 7],
            }

            impl Maps {
                pub(crate) fn new(wasm: &[u8]) -> Self {
                    let engine = Engine::default();
                    let module = Module::new(&engine, wasm).unwrap();
                    let mut store = Store::new(&engine, ());
                    let inst = Linker::new(&engine)
                        .$instantiate(&mut store, &module)
                        .unwrap();
                    let reset = inst.get_typed_func(&mut store, "__reset").unwrap();
                    let fns = super::EXPORTS.map(|x| inst.get_typed_func(&mut store, x).unwrap());
                    Maps { store, reset, fns }
                }

                pub(crate) fn times(&mut self, n: i64) -> [(f64, i64); 7] {
                    let Maps { store, reset, fns } = self;
                    fns.clone().map(|f| {
                        super::time(&mut || {
                            let r = f.call(&mut *store, n).unwrap();
                            reset.call(&mut *store, ()).unwrap();
                            r
                        })
                    })
                }
            }
        }
    };
}

engine!(jit, wasmtime, instantiate);
engine!(interp, wasmi, instantiate_and_start);

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let wasm = tsw::compile(&src).unwrap().wasm;
    let mut interp = interp::Maps::new(&wasm);
    let mut jit = jit::Maps::new(&wasm);
    println!("== maps {SAMPLE}: ns for each of n rounds, median of {RUNS} runs");
    println!(
        "{:<10}{:<10}{:>10}{:>10}{:>12}",
        "", "n", "wasmi", "wasmtime", "native Rust"
    );
    let native: [fn(i64) -> i64; 7] = [numbers, words, words, members, constant, union, keys];
    for n in [100, 10_000, 1_000_000] {
        let runs = [interp.times(n), jit.times(n)];
        for (i, f) in native.iter().enumerate() {
            let (rust, want) = time(&mut || f(n));
            let [a, b] = runs.map(|r| r[i]);
            let name = EXPORTS[i];
            assert_eq!((a.1, b.1), (want, want), "{name} differs from native");
            let [a, b, rust] = [a.0, b.0, rust].map(|ms| ms * 1e6 / n as f64);
            println!("{name:<10}{n:<10}{a:>10.1}{b:>10.1}{rust:>12.1}");
        }
    }
}
