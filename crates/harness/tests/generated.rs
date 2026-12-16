use harness::{Checker, generate, split};

fn bytes(seed: u64, n: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x.to_le_bytes()[3]
        })
        .collect()
}

#[test]
fn generated_programs_match_node() {
    let cases: u64 = std::env::var("TSW_GEN_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let mut c = Checker::new().expect("node and wasmtime start");
    let mut calls = 0;
    let mut traps = 0;
    for seed in 0..cases {
        let src = generate(&bytes(seed, 4096));
        let got = if seed % 3 == 0 {
            let files = split(&src, 1 + (seed as usize / 3) % 3);
            let refs: Vec<(&str, &str)> = files
                .iter()
                .map(|(p, s)| (p.as_str(), s.as_str()))
                .collect();
            c.check_files(&refs)
        } else {
            c.check(&src)
        };
        match got {
            Ok(r) => {
                calls += r.calls;
                traps += r.traps;
            }
            Err(m) => panic!("seed {seed}: {m}"),
        }
    }
    eprintln!("{cases} programs, {calls} calls, {traps} traps");
    assert!(
        calls > traps * 2,
        "most calls trap, so the generator tests little"
    );
}
