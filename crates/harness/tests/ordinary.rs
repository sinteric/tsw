use std::collections::{BTreeMap, BTreeSet};

use harness::{Checker, Source, root, tsc};

const COMPILE: &[&str] = &[
    "budget-alert",
    "csv-import",
    "mail-filter",
    "meeting-slots",
    "percent-done",
    "permission-check",
    "poll",
    "queue-retry",
    "save-draft",
    "task-board",
    "undo-stack",
    "word-stats",
];

fn programs() -> BTreeMap<String, String> {
    std::fs::read_dir(root().join("tests/ordinary"))
        .expect("tests/ordinary exists")
        .map(|e| e.expect("readable entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "ts"))
        .map(|p| {
            let name = p.file_stem().expect("a file name").to_string_lossy();
            let text = std::fs::read_to_string(&p).expect("readable source");
            (name.into_owned(), text)
        })
        .collect()
}

#[test]
fn every_request_has_a_program() {
    let doc = std::fs::read_to_string(root().join("tests/ordinary/requests.md"))
        .expect("the requests are readable");
    let asked: BTreeSet<&str> = doc.lines().filter_map(|l| l.strip_prefix("## ")).collect();
    let programs = programs();
    let written: BTreeSet<&str> = programs.keys().map(String::as_str).collect();
    assert_eq!(asked, written);
}

#[test]
fn ordinary_programs_that_compile() {
    let programs = programs();
    let mut passed = vec![];
    for (name, src) in &programs {
        match tsw::compile(src) {
            Ok(_) => passed.push(name.as_str()),
            Err(e) => eprintln!("{name}: {e}"),
        }
    }
    eprintln!("{} of {} compile", passed.len(), programs.len());
    assert_eq!(
        passed, COMPILE,
        "the ordinary programs that compile changed: update COMPILE when more do"
    );
    let sources: Vec<Source> = passed
        .iter()
        .map(|n| Source::single(*n, programs[*n].as_str()))
        .collect();
    assert_eq!(tsc(&sources).expect("tsc runs"), []);
}

fn with_hosts_of(program: &str, run: &str) -> String {
    let given = |line: &str| {
        let host = line.strip_prefix("declare function ");
        let name = host.and_then(|l| l.split_once('('));
        name.is_some_and(|(name, _)| run.contains(&format!("function {name}(")))
    };
    let own = program.lines().filter(|l| !given(l));
    own.flat_map(|l| [l, "\n"]).collect()
}

#[test]
fn ordinary_programs_match_node() {
    let programs = programs();
    let mut c = Checker::new().expect("Node runs");
    for name in COMPILE {
        let run = root().join(format!("tests/ordinary/runs/{name}.ts"));
        let run = std::fs::read_to_string(run).expect("a program that compiles has a run");
        let src = format!("{}{run}", with_hosts_of(&programs[*name], &run));
        let got = c.check(&src).unwrap_or_else(|m| panic!("{name}: {m}"));
        assert!(got.calls > 0, "{name} runs");
    }
}
