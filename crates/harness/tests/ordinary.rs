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
    "tag-cloud",
    "task-board",
    "undo-stack",
    "word-stats",
];

const COMPILE_ONCE_FIXED: &[&str] = &[
    "approval-flow",
    "cart",
    "contact-merge",
    "event-emitter",
    "form-check",
    "inbox-screen",
    "markdown-lite",
    "price-table",
    "ranking",
    "rate-limit",
    "route-match",
    "stock-count",
    "survey-stats",
    "text-diff",
    "tree-view",
];

const MOST_FIXES: usize = 50;

fn fixed(src: &str) -> Result<String, String> {
    let mut text = src.to_owned();
    for _ in 0..MOST_FIXES {
        let Err(e) = tsw::compile(&text) else {
            return Ok(text);
        };
        let fix = e.all().find_map(|e| e.fix.as_ref());
        let fix = fix.ok_or_else(|| e.to_string())?;
        text = fix.apply(&text).expect("a fix fits its text");
    }
    Err(format!("more than {MOST_FIXES} fixes"))
}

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
    let (mut passed, mut repaired) = (vec![], vec![]);
    let mut sources = vec![];
    for (name, src) in &programs {
        let text = match fixed(src) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("{name}: {e}");
                continue;
            }
        };
        let to = if text == *src {
            &mut passed
        } else {
            &mut repaired
        };
        to.push(name.as_str());
        sources.push(Source::single(name.as_str(), text));
    }
    let (now, more) = (passed.len(), repaired.len());
    eprintln!(
        "{now} of {} compile, {more} more once fixed",
        programs.len()
    );
    assert_eq!(
        (&passed[..], &repaired[..]),
        (COMPILE, COMPILE_ONCE_FIXED),
        "the ordinary programs that compile changed: update the lists when more do"
    );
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
    for name in COMPILE.iter().chain(COMPILE_ONCE_FIXED) {
        let run = root().join(format!("tests/ordinary/runs/{name}.ts"));
        let run = std::fs::read_to_string(run).expect("a program that compiles has a run");
        let program = fixed(&programs[*name]).unwrap_or_else(|m| panic!("{name}: {m}"));
        let src = format!("{}{run}", with_hosts_of(&program, &run));
        let got = c.check(&src).unwrap_or_else(|m| panic!("{name}: {m}"));
        assert!(got.calls > 0, "{name} runs");
    }
}
