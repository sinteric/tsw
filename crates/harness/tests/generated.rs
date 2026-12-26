use harness::{Checker, generated};

#[test]
fn generated_programs_match_node() {
    let cases: u64 = std::env::var("TSW_GEN_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let mut c = Checker::new()
        .expect("node and wasmtime start")
        .skipping_slow();
    let mut calls = 0;
    let mut traps = 0;
    let mut thrown = 0;
    let mut slow = 0;
    for seed in 0..cases {
        let files = generated(seed);
        let got = match files.as_slice() {
            [(_, src)] => c.check(src),
            _ => {
                let refs: Vec<(&str, &str)> = files
                    .iter()
                    .map(|(p, s)| (p.as_str(), s.as_str()))
                    .collect();
                c.check_files(&refs)
            }
        };
        match got {
            Ok(r) => {
                calls += r.calls;
                traps += r.traps;
                thrown += r.thrown;
                slow += r.slow;
            }
            Err(m) => panic!("seed {seed}: {m}"),
        }
    }
    eprintln!("{cases} programs, {calls} calls, {traps} traps, {thrown} thrown");
    assert!(slow * 100 <= calls, "Node gave no answer to {slow} calls");
    assert!(
        calls > traps * 2,
        "most calls trap, so the generator tests little"
    );
}
