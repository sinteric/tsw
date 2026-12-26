use regex::{Captures, Regex};
use std::sync::LazyLock;
use std::time::Instant;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/regex.ts");
const RUNS: usize = 9;
const COUNT: usize = 10;
const EXPORTS: [&str; COUNT] = [
    "check",
    "absent",
    "dates",
    "swap",
    "parts",
    "nested",
    "checkText",
    "swapText",
    "absentText",
    "readText",
];
const ADDRESSES: [&str; 6] = [
    "ann@example.com",
    "bob.lee+news@mail.example.org",
    "not an address",
    "a@b",
    "@example.com",
    "carol@site.io",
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

static MAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_.+-]+@[a-zA-Z0-9_-]+(\.[a-zA-Z0-9_-]+)+$").unwrap());
static DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([0-9]{4})-([0-9]{2})-([0-9]{2})").unwrap());
static FAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new("fail(ed|ure)").unwrap());
static BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[,;]\s*").unwrap());
static NESTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(a+)+$").unwrap());

fn log(n: i64) -> String {
    "2026-12-26 10:00 task done, 21 rows; ".repeat(n as usize)
}

fn check(n: i64) -> i64 {
    (0..n)
        .filter(|i| MAIL.is_match(ADDRESSES[*i as usize % 6]))
        .count() as i64
}

fn absent(n: i64) -> i64 {
    FAIL.find(&log(n)).map_or(-1, |m| m.start() as i64)
}

fn dates(n: i64) -> i64 {
    DATE.captures_iter(&log(n))
        .map(|m| (m[1].len() + m[3].len()) as i64)
        .sum()
}

fn swap(n: i64) -> i64 {
    let text = log(n);
    let out = DATE.replace_all(&text, |m: &Captures<'_>| {
        format!("{}.{}.{}!", &m[3], &m[2], &m[1])
    });
    out.len() as i64
}

fn parts(n: i64) -> i64 {
    BREAK
        .split(&log(n))
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .len() as i64
}

fn nested(n: i64) -> i64 {
    i64::from(NESTED.is_match(&format!("{}!", "a".repeat(n as usize))))
}

fn read(n: i64) -> i64 {
    let one = |_| Regex::new("^([0-9]{4})-([0-9]{2})|word|[a-z]+$").map_or(0, |_| 29);
    (0..n).map(one).sum()
}

macro_rules! engine {
    ($name:ident, $crate_:ident, $instantiate:ident) => {
        mod $name {
            use $crate_::{Engine, Linker, Module, Store, TypedFunc};

            pub(crate) struct Patterns {
                store: Store<()>,
                reset: TypedFunc<(), ()>,
                fns: [TypedFunc<i64, i64>; super::COUNT],
            }

            impl Patterns {
                pub(crate) fn new(wasm: &[u8]) -> Self {
                    let engine = Engine::default();
                    let module = Module::new(&engine, wasm).unwrap();
                    let mut store = Store::new(&engine, ());
                    let inst = Linker::new(&engine)
                        .$instantiate(&mut store, &module)
                        .unwrap();
                    let reset = inst.get_typed_func(&mut store, "__reset").unwrap();
                    let fns = super::EXPORTS.map(|x| inst.get_typed_func(&mut store, x).unwrap());
                    Patterns { store, reset, fns }
                }

                pub(crate) fn times(&mut self, n: i64) -> [(f64, i64); super::COUNT] {
                    let Patterns { store, reset, fns } = self;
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
    let mut interp = interp::Patterns::new(&wasm);
    let mut jit = jit::Patterns::new(&wasm);
    println!("== regex {SAMPLE}: ns for each of n rounds, median of {RUNS} runs");
    println!(
        "{:<12}{:<10}{:>10}{:>10}{:>12}",
        "", "n", "wasmi", "wasmtime", "native Rust"
    );
    let native: [fn(i64) -> i64; COUNT] = [
        check, absent, dates, swap, parts, nested, check, swap, absent, read,
    ];
    for n in [100, 10_000] {
        let runs = [interp.times(n), jit.times(n)];
        for (i, f) in native.iter().enumerate() {
            let (rust, want) = time(&mut || f(n));
            let [a, b] = runs.map(|r| r[i]);
            let name = EXPORTS[i];
            assert_eq!((a.1, b.1), (want, want), "{name} differs from native");
            let [a, b, rust] = [a.0, b.0, rust].map(|ms| ms * 1e6 / n as f64);
            println!("{name:<12}{n:<10}{a:>10.1}{b:>10.1}{rust:>12.1}");
        }
    }
}
