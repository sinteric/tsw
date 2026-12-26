use std::time::Instant;

use tsw_host::indexmap::{IndexMap, IndexSet};
use tsw_host::jiff::ToSpan;
use tsw_host::jiff::civil::{Date, date};
use tsw_host::{Cx, Engine, Error, Host, Program, Record};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/crossing.ts");
const COUNT: i64 = 10_000;
const RUNS: usize = 41;

#[derive(Record, Clone)]
struct Count {
    name: String,
    count: i64,
}

#[derive(Record, Clone)]
struct Line {
    id: i64,
    day: Date,
}

#[derive(Record, Clone)]
struct Plain {
    id: i64,
    day: String,
}

#[derive(Clone)]
struct Data {
    counts: IndexMap<String, i64>,
    rows: Vec<Count>,
    ids: IndexSet<i64>,
    lines: Vec<Line>,
    plain: Vec<Plain>,
}

fn data() -> Data {
    let rows: Vec<Count> = (0..COUNT)
        .map(|i| Count {
            name: format!("Task {i}"),
            count: i,
        })
        .collect();
    let lines: Vec<Line> = (0..COUNT)
        .map(|id| Line {
            id,
            day: date(2026, 1, 1).saturating_add(id.days()),
        })
        .collect();
    Data {
        counts: rows.iter().map(|r| (r.name.clone(), r.count)).collect(),
        plain: lines
            .iter()
            .map(|l| Plain {
                id: l.id,
                day: l.day.to_string(),
            })
            .collect(),
        ids: (0..COUNT).collect(),
        rows,
        lines,
    }
}

fn program(out: &tsw::Output, e: Engine) -> Program<Data> {
    let mut h = Host::<Data>::new(e);
    h.func("counts", |c: &mut Cx<'_, Data>, _: i64| {
        Ok::<_, Error>(c.data().counts.clone())
    });
    h.func("countRows", |c: &mut Cx<'_, Data>, _: i64| {
        Ok::<_, Error>(c.data().rows.clone())
    });
    h.func(
        "takeCounts",
        |_: &mut Cx<'_, Data>, m: IndexMap<String, i64>| Ok::<_, Error>(m.len() as i64),
    );
    h.func("takeRows", |_: &mut Cx<'_, Data>, r: Vec<Count>| {
        Ok::<_, Error>(r.len() as i64)
    });
    h.func("ids", |c: &mut Cx<'_, Data>, _: i64| {
        Ok::<_, Error>(c.data().ids.clone())
    });
    h.func("idList", |c: &mut Cx<'_, Data>, _: i64| {
        Ok::<_, Error>(c.data().ids.iter().copied().collect::<Vec<i64>>())
    });
    h.func("lines", |c: &mut Cx<'_, Data>, _: i64| {
        Ok::<_, Error>(c.data().lines.clone())
    });
    h.func("plainLines", |c: &mut Cx<'_, Data>, _: i64| {
        Ok::<_, Error>(c.data().plain.clone())
    });
    h.instantiate(out, data()).unwrap()
}

const VARIANTS: [(&str, &str); 9] = [
    ("mapIn", "a Map comes in"),
    ("rowsIn", "the same as a list of rows"),
    ("rowsToMap", "that list, made a Map in wasm"),
    ("mapBoth", "a Map comes in and goes out"),
    ("rowsBoth", "a list of rows comes in and goes out"),
    ("setIn", "a Set comes in"),
    ("listToSet", "a list, made a Set in wasm"),
    ("datesIn", "rows with a date come in"),
    ("datesFromText", "with its text, read in wasm"),
];

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let out = tsw::compile(&src).unwrap();
    println!("== {COUNT} entries, ms per call, fastest of {RUNS}, runs interleaved");
    println!("{:<40}{:>10}{:>10}", "", "wasmi", "wasmtime");
    let mut runs = [Engine::Wasmi, Engine::Wasmtime].map(|e| program(&out, e));
    for (export, label) in VARIANTS {
        let mut best = [f64::INFINITY; 2];
        for _ in 0..RUNS {
            for (b, p) in best.iter_mut().zip(&mut runs) {
                let t = Instant::now();
                let got: i64 = p.call(export, (COUNT,)).unwrap();
                *b = b.min(t.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(got, COUNT, "{export}");
            }
        }
        println!("{label:<40}{:>10.3}{:>10.3}", best[0], best[1]);
    }
}
