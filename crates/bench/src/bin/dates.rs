use std::time::Instant;

use jiff::civil::{Date, date};
use jiff::{ToSpan, Unit};
use tsw_host::{Cx, Engine, Host, Program};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/dates.ts");
const CALLS: i64 = 100_000;
const RUNS: usize = 5;
const SEOUL: i64 = 32_400;

type Native = fn(i64) -> i64;

const VARIANTS: [(&str, Native); 6] = [
    ("addDays", add_days),
    ("addMonths", add_months),
    ("readText", read_text),
    ("writeText", write_text),
    ("monthsApart", months_apart),
    ("zonedDays", zoned_days),
];

fn start() -> Date {
    date(2026, 1, 31)
}

fn add_days(n: i64) -> i64 {
    let mut day = start();
    (0..n)
        .map(|_| {
            day += 1.day();
            i64::from(day.day())
        })
        .sum()
}

fn add_months(n: i64) -> i64 {
    let first = start();
    (0..n)
        .map(|i| i64::from((first + (i % 1000).months()).day()))
        .sum()
}

fn read_text(n: i64) -> i64 {
    let texts = ["2026-03-01", "2024-02-29"];
    (0..n)
        .map(|i| {
            let day: Date = texts[(i % 2) as usize].parse().unwrap();
            i64::from(day.day())
        })
        .sum()
}

fn write_text(n: i64) -> i64 {
    let first = start();
    (0..n).map(|_| first.to_string().len() as i64).sum()
}

fn months_apart(n: i64) -> i64 {
    let first = start();
    (0..n)
        .map(|i| {
            let other = date(2000 + (i % 50) as i16, 3, 15);
            i64::from(first.until((Unit::Month, other)).unwrap().get_months())
        })
        .sum()
}

fn zoned_days(n: i64) -> i64 {
    let mut at = start().in_tz("Asia/Seoul").unwrap();
    (0..n)
        .map(|_| {
            at = &at + 1.day();
            i64::from(at.hour()) + i64::from(at.day())
        })
        .sum()
}

fn program(e: Engine, out: &tsw::Output) -> Program<()> {
    let mut h: Host<()> = Host::new(e);
    h.namespace("Temporal")
        .func("zone_name", |_: &mut Cx<'_, ()>, zone: String| {
            Ok(Some(zone))
        })
        .func("offset", |_: &mut Cx<'_, ()>, _: String, _: i64| Ok(SEOUL));
    h.instantiate(out, ()).unwrap()
}

fn fastest(mut run: impl FnMut() -> i64) -> (f64, i64) {
    let mut best = f64::INFINITY;
    let mut out = 0;
    for _ in 0..RUNS {
        let t = Instant::now();
        out = run();
        best = best.min(t.elapsed().as_secs_f64() * 1e9 / CALLS as f64);
    }
    (best, out)
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let out = tsw::compile(&src).unwrap();
    let t = Instant::now();
    println!("== ns each, {CALLS} times, fastest of {RUNS}");
    println!(
        "{:<16}{:>10}{:>10}{:>10}",
        "", "wasmi", "wasmtime", "native"
    );
    let mut interp = program(Engine::Wasmi, &out);
    let mut jit = program(Engine::Wasmtime, &out);
    for (name, native) in VARIANTS {
        let (a, ra) = fastest(|| interp.call(name, (CALLS,)).unwrap());
        let (b, rb) = fastest(|| jit.call(name, (CALLS,)).unwrap());
        let (c, rc) = fastest(|| native(CALLS));
        assert_eq!((ra, rb), (rc, rc), "{name}: all three agree");
        println!("{name:<16}{a:>10.0}{b:>10.0}{c:>10.0}");
    }
    eprintln!("took {:.1}s", t.elapsed().as_secs_f64());
}
