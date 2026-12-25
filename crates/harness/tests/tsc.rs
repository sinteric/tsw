use std::collections::BTreeSet;

use harness::{
    BlockKind, Source, TscError, block_files, generated, root, rule_blocks, rules_doc, sources,
    tsc, with_world,
};

const REFUSED: &[(&str, &str)] = &[
    ("rules.md fix checked-per-use", "TS2365"),
    ("rules.md fix no-type-constraints", "TS2339"),
    ("tests/corpus/consts.ts", "TS2339"),
    ("tests/corpus/units.ts", "TS2367"),
];

const REFUSED_GENERATED: &[&str] = &["TS2367"];

fn written() -> Vec<Source> {
    let mut out: Vec<Source> = sources()
        .into_iter()
        .map(|(name, text)| Source::single(name, text))
        .collect();
    for e in std::fs::read_dir(root().join("crates/bench/apps")).expect("the bench apps exist") {
        let p = e.expect("readable entry").path();
        let text = std::fs::read_to_string(&p).expect("readable source");
        out.push(Source::single(p.display().to_string(), text));
    }
    for b in rule_blocks(&rules_doc()) {
        let name = match b.kind {
            BlockKind::Reject => continue,
            BlockKind::Fix => format!("rules.md fix {}", b.id),
            BlockKind::Example => format!("rules.md:{} example", b.line),
        };
        out.push(match block_files(&b.src) {
            Some(files) => Source { name, files },
            None => Source::single(name, with_world(&b.src)),
        });
    }
    out
}

fn show(programs: &[Source], errors: &[&TscError]) -> String {
    errors
        .iter()
        .map(|e| format!("{}: {e}", programs[e.program].name))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn written_programs_pass_tsc() {
    let programs = written();
    let errors = tsc(&programs).expect("tsc runs");
    let known =
        |e: &TscError| REFUSED.contains(&(programs[e.program].name.as_str(), e.code.as_str()));
    let new: Vec<&TscError> = errors.iter().filter(|e| !known(e)).collect();
    assert!(
        new.is_empty(),
        "tsw accepts programs that tsc refuses:\n{}",
        show(&programs, &new)
    );
    let found: BTreeSet<(&str, &str)> = errors
        .iter()
        .map(|e| (programs[e.program].name.as_str(), e.code.as_str()))
        .collect();
    let gone: Vec<_> = REFUSED.iter().filter(|r| !found.contains(r)).collect();
    assert!(
        gone.is_empty(),
        "tsc accepts these now, drop them: {gone:?}"
    );
}

#[test]
fn generated_programs_pass_tsc() {
    let programs: Vec<Source> = (0..300)
        .map(|seed| Source {
            name: format!("seed {seed}"),
            files: generated(seed),
        })
        .collect();
    let errors = tsc(&programs).expect("tsc runs");
    let new: Vec<&TscError> = errors
        .iter()
        .filter(|e| !REFUSED_GENERATED.contains(&e.code.as_str()))
        .collect();
    assert!(
        new.is_empty(),
        "tsw accepts programs that tsc refuses:\n{}",
        show(&programs, &new)
    );
}

#[test]
fn tsc_refuses_a_wrong_program() {
    let programs = [Source::single(
        "wrong",
        "export function f(s: string): i64 {\n  return s;\n}\n",
    )];
    let errors = tsc(&programs).expect("tsc runs");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, "TS2322");
}
