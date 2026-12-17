use std::time::Instant;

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

macro_rules! engine {
    ($name:ident, $crate_:ident, $instantiate:ident) => {
        mod $name {
            use $crate_::{Engine, Linker, Module, Store, TypedFunc};

            pub(crate) struct Sorter {
                store: Store<()>,
                reset: TypedFunc<(), ()>,
                fns: [TypedFunc<i64, i64>; 3],
            }

            impl Sorter {
                pub(crate) fn new(wasm: &[u8]) -> Self {
                    let engine = Engine::default();
                    let module = Module::new(&engine, wasm).unwrap();
                    let mut store = Store::new(&engine, ());
                    let inst = Linker::new(&engine)
                        .$instantiate(&mut store, &module)
                        .unwrap();
                    let reset = inst.get_typed_func(&mut store, "__reset").unwrap();
                    let fns = ["unsorted", "builtin", "byHand"]
                        .map(|name| inst.get_typed_func(&mut store, name).unwrap());
                    Sorter { store, reset, fns }
                }

                pub(crate) fn times(&mut self, n: i64) -> [(f64, i64); 3] {
                    let Sorter { store, reset, fns } = self;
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
    let opts = tsw::Options {
        call_stack: std::env::var_os("TSW_CALL_STACK").is_some(),
        ..Default::default()
    };
    let wasm = tsw::compile_with(&src, &opts).unwrap().wasm;
    let mut interp = interp::Sorter::new(&wasm);
    let mut jit = jit::Sorter::new(&wasm);
    println!("== sorting {SAMPLE}: rows sorted by hours, ms, median of {RUNS} runs");
    println!(
        "{:<10}{:>24}{:>24}{:>16}",
        "", "wasmi", "wasmtime", "native Rust"
    );
    println!(
        "{:<10}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>16}",
        "rows", "make", "sort", "by hand", "make", "sort", "by hand", "sort_by_key"
    );
    for n in [1_000, 10_000, 100_000] {
        let (native, rn) = time(&mut || {
            let mut ts = rows(n);
            ts.sort_by_key(|t| t.hours);
            digest(&ts)
        });
        let (native_base, _) = time(&mut || digest(&rows(n)));
        let mut cells = vec![];
        for [(base, _), (b, rb), (h, rh)] in [interp.times(n), jit.times(n)] {
            assert_eq!((rb, rh), (rn, rn), "results differ from native at n = {n}");
            cells.extend([base, b - base, h - base]);
        }
        let cells: String = cells.iter().map(|c| format!("{c:>8.2}")).collect();
        println!("{n:<10}{cells}{:>16.2}", native - native_base);
    }
}
