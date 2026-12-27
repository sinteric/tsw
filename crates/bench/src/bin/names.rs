use std::cmp::Ordering;
use std::time::Instant;

use icu_collator::Collator;
use icu_collator::options::CollatorOptions;
use tsw_host::{Engine, Host, Program};

type By<'a> = Option<&'a dyn Fn(&str, &str) -> Ordering>;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/names.ts");
const RUNS: usize = 21;
const SETS: [(&str, [&str; 3]); 2] = [
    ("person 123 45", ["made", "byNumber", "byOrder"]),
    (
        "Émile García 45, 김 민준 46",
        ["madeWorld", "byNumberWorld", "byOrderWorld"],
    ),
];
const FIRST: [&str; 12] = [
    "Anna", "Émile", "Zoë", "Łukasz", "anna", "Björn", "Chloé", "김", "이", "박", "Åsa", "Renée",
];
const LAST: [&str; 8] = [
    "Smith",
    "Müller",
    "García",
    "민준",
    "서연",
    "Nowak",
    "O'Neil",
    "de la Cruz",
];

fn names(n: i64, plain: bool) -> Vec<String> {
    let mut seed = 7_i64;
    let one = |i: i64| {
        seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
        let row = seed / 65_536;
        if plain {
            format!("person {} {i}", row % 9973)
        } else {
            let (first, last) = (row % 12, row / 12 % 8);
            format!("{} {} {i}", FIRST[first as usize], LAST[last as usize])
        }
    };
    (0..n).map(one).collect()
}

fn sum(xs: &[String]) -> i64 {
    let units = |x: &String| x.encode_utf16().count();
    xs.iter()
        .enumerate()
        .map(|(i, x)| (i % 7 * units(x)) as i64)
        .sum()
}

fn fastest(mut f: impl FnMut() -> i64) -> (f64, i64) {
    let mut out = 0;
    let runs = (0..RUNS).map(|_| {
        let t = Instant::now();
        out = f();
        t.elapsed().as_secs_f64() * 1e9
    });
    let ns = runs.fold(f64::INFINITY, f64::min);
    (ns, out)
}

fn native(n: i64, plain: bool, by: By<'_>) -> (f64, i64) {
    fastest(|| {
        let mut all = names(n, plain);
        if let Some(by) = by {
            all.sort_by(|a, b| by(a, b));
        }
        sum(&all)
    })
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).expect("the sample is there");
    let out = tsw::compile(&src).expect("the sample compiles");
    let started = |e: Engine| -> Program<()> {
        Host::new(e)
            .instantiate(&out, ())
            .expect("the sample starts")
    };
    let mut programs = [started(Engine::Wasmi), started(Engine::Wasmtime)];
    let collator = Collator::try_new(Default::default(), CollatorOptions::default());
    let collator = collator.expect("the default order is there");
    let in_order = |a: &str, b: &str| collator.compare(a, b);
    let by_number = |a: &str, b: &str| a.cmp(b);
    let ways: [By<'_>; 3] = [None, Some(&by_number), Some(&in_order)];
    println!("== sort n names: ns for each name, fastest of {RUNS} runs");
    println!(
        "{:<16}{:<8}{:>10}{:>10}{:>10}",
        "", "n", "wasmi", "wasmtime", "Rust"
    );
    for (set, (like, exports)) in SETS.iter().enumerate() {
        println!("-- {like}");
        for n in [100_i64, 10_000] {
            for (name, by) in exports.iter().zip(ways) {
                let (rust, want) = native(n, set == 0, by);
                let runs = programs.each_mut().map(|p| {
                    let run = || p.call::<_, i64>(name, (n,)).expect("it runs");
                    let (ns, got) = fastest(run);
                    assert_eq!(got, want, "{name} differs from native");
                    ns / n as f64
                });
                let rust = rust / n as f64;
                println!(
                    "{name:<16}{n:<8}{:>10.0}{:>10.0}{rust:>10.0}",
                    runs[0], runs[1]
                );
            }
        }
    }
}
