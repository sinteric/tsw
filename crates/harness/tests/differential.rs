use harness::{Checker, sources};

#[test]
fn corpus_matches_node() {
    let mut c = Checker::new().expect("node and wasmtime start");
    let mut failures = Vec::new();
    let mut calls = 0;
    for (name, src) in sources() {
        match c.check(&src) {
            Ok(r) => {
                assert_eq!(r.out_of_fuel, 0, "{name} ran out of fuel");
                calls += r.calls;
                eprintln!("{name}: {} calls", r.calls);
            }
            Err(m) => failures.push(format!("== {name}\n{}", m.what)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(calls > 0);
}
