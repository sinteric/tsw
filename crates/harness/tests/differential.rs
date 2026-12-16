use std::path::Path;

use harness::Checker;

fn sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = Vec::new();
    for dir in ["samples", "tests/corpus"] {
        let mut paths: Vec<_> = std::fs::read_dir(root.join(dir))
            .expect("corpus directory exists")
            .map(|e| e.expect("readable entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "ts"))
            .collect();
        paths.sort();
        for p in paths {
            let src = std::fs::read_to_string(&p).expect("readable source");
            out.push((
                p.strip_prefix(&root).unwrap_or(&p).display().to_string(),
                src,
            ));
        }
    }
    out
}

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
