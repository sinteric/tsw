use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use std::fmt::Debug;
use std::time::Instant;
use tsw_host::{Args, Engine, Host, Program, Ret};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/apps/bytes.ts");
const RUNS: usize = 9;

fn time<R>(mut f: impl FnMut() -> R) -> (f64, R) {
    let mut out = f();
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

fn row<A: Args + Clone, R: Ret + PartialEq + Debug>(
    programs: &mut [Program<()>; 2],
    name: &str,
    size: usize,
    given: &A,
    native: impl Fn(A) -> R,
) {
    let (rust, want) = time(|| native(given.clone()));
    let runs = programs.each_mut().map(|p| {
        let (ns, got) = time(|| p.call::<A, R>(name, given.clone()).unwrap());
        assert!(got == want, "{name} differs from native");
        ns / size as f64
    });
    println!(
        "{name:<10}{size:<10}{:>10.2}{:>10.2}{:>10.2}",
        runs[0],
        runs[1],
        rust / size as f64
    );
}

fn main() {
    let src = std::fs::read_to_string(SAMPLE).unwrap();
    let out = tsw::compile(&src).unwrap();
    let mut programs = [Engine::Wasmi, Engine::Wasmtime]
        .map(|e| Host::<()>::new(e).instantiate(&out, ()).unwrap());
    println!("== bytes {SAMPLE}: ns for each byte, median of {RUNS} runs");
    println!(
        "{:<10}{:<10}{:>10}{:>10}{:>10}",
        "", "bytes", "wasmi", "wasmtime", "rust"
    );
    for size in [100, 1_000_000] {
        let file: Vec<u8> = (0..size)
            .map(|i: u32| i.wrapping_mul(2_654_435_761).to_be_bytes()[0])
            .collect();
        let text: String = "Order 주문 é "
            .chars()
            .cycle()
            .take(size as usize)
            .collect();
        let bytes = text.clone().into_bytes();
        let all = &mut programs;
        row(all, "encode", file.len(), &(file.clone(),), |(b,)| {
            STANDARD.encode(b)
        });
        row(
            all,
            "decode",
            file.len(),
            &(STANDARD.encode(&file),),
            |(t,)| STANDARD.decode(t).unwrap(),
        );
        row(all, "read", bytes.len(), &(bytes.clone(),), |(b,)| {
            String::from_utf8(b).unwrap()
        });
        row(all, "write", bytes.len(), &(text,), |(t,)| t.into_bytes());
        row(all, "pass", file.len(), &(file,), |(b,)| b);
    }
}
