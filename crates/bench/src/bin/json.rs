use serde::{Deserialize, Serialize};
use std::time::Instant;
use tsw_host::{Engine, Host, Program};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/json.ts");
const RUNS: usize = 9;

#[derive(Serialize, Deserialize)]
struct Row {
    id: i64,
    name: String,
    price: f64,
    done: bool,
    tags: Vec<String>,
}

fn rows(n: i64) -> Vec<Row> {
    (0..n)
        .map(|i| Row {
            id: i,
            name: format!("Order {i} 주문"),
            price: i as f64 + 0.25,
            done: i % 2 == 0,
            tags: vec!["new".to_owned(), "paid".to_owned()],
        })
        .collect()
}

fn time(mut f: impl FnMut() -> i64) -> (f64, i64) {
    let mut out = 0;
    let mut all: Vec<f64> = (0..RUNS)
        .map(|_| {
            let t = Instant::now();
            out = f();
            t.elapsed().as_secs_f64() * 1e9
        })
        .collect();
    all.sort_by(f64::total_cmp);
    (all[RUNS / 2], out)
}

fn native(name: &str, n: i64, text: &str) -> i64 {
    let units = |t: String| t.encode_utf16().count() as i64;
    match name {
        "write" => units(serde_json::to_string(&rows(n)).unwrap()),
        "writeNumbers" => {
            let xs: Vec<f64> = (0..n).map(|i| (i as f64 + 0.5) / 7.0).collect();
            units(serde_json::to_string(&xs).unwrap())
        }
        "read" => serde_json::from_str::<Vec<Row>>(text).unwrap().len() as i64,
        _ => serde_json::from_str::<Vec<f64>>(text).unwrap().len() as i64,
    }
}

fn wasm(p: &mut Program<()>, name: &str, n: i64, text: &str) -> i64 {
    if name.starts_with("write") {
        p.call(name, (n,)).unwrap()
    } else {
        p.call(name, (text.to_owned(),)).unwrap()
    }
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let out = tsw::compile(&src).unwrap();
    let mut programs = [Engine::Wasmi, Engine::Wasmtime]
        .map(|e| Host::<()>::new(e).instantiate(&out, ()).unwrap());
    println!("== json {SAMPLE}: ns for each of n values, median of {RUNS} runs");
    println!(
        "{:<14}{:<8}{:>10}{:>10}{:>12}",
        "", "n", "wasmi", "wasmtime", "serde_json"
    );
    for n in [100, 10_000] {
        for name in ["write", "read", "writeNumbers", "readNumbers"] {
            let source = if name.ends_with("Numbers") {
                "numbers"
            } else {
                "text"
            };
            let text: String = programs[1].call(source, (n,)).unwrap();
            let (rust, want) = time(|| native(name, n, &text));
            let runs = programs
                .each_mut()
                .map(|p| time(|| wasm(p, name, n, &text)));
            let [a, b] = runs.map(|(ns, got)| {
                assert_eq!(got, want, "{name} differs from native");
                ns / n as f64
            });
            println!(
                "{name:<14}{n:<8}{a:>10.1}{b:>10.1}{:>12.1}",
                rust / n as f64
            );
        }
    }
}
