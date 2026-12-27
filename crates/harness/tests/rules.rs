use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use harness::{
    BlockKind, Checker, block_files, block_world, root, rule_blocks, rules_doc, with_world,
};

fn refs(files: &[(String, String)]) -> Vec<(&str, &str)> {
    files
        .iter()
        .map(|(n, s)| (n.as_str(), s.as_str()))
        .collect()
}

fn compile(src: &str) -> Result<tsw::Output, tsw::CompileError> {
    let w = block_world(src);
    match (block_files(src), &w) {
        (None, None) => tsw::compile(src),
        (None, Some(w)) => tsw::compile_for(src, w),
        (Some(fs), w) => {
            let read = |p: &str| fs.iter().find(|(n, _)| n == p).map(|(_, s)| s.clone());
            match w {
                None => tsw::compile_files(&fs[0].0, &read),
                Some(w) => tsw::compile_files_for(&fs[0].0, &read, w),
            }
        }
    }
}

fn check(checker: &mut Checker, src: &str) -> Result<(), String> {
    let got = match block_files(src) {
        None => checker.check(&with_world(src)),
        Some(fs) => checker.check_files(&refs(&fs)),
    };
    got.map(|_| ()).map_err(|m| m.what)
}

fn apply(src: &str, file: Option<&str>, f: &tsw::Fix) -> (String, String) {
    match (block_files(src), file) {
        (Some(mut fs), Some(name)) => {
            let mut before = String::new();
            for (n, s) in &mut fs {
                if n == name {
                    s[f.start..f.end].clone_into(&mut before);
                    *s = f.apply(s).expect("the fix applies");
                }
            }
            let joined = fs
                .iter()
                .map(|(n, s)| format!("// file: {n}\n{s}"))
                .collect::<String>();
            (joined, before)
        }
        _ => (
            f.apply(src).expect("the fix applies"),
            src[f.start..f.end].to_owned(),
        ),
    }
}

#[test]
fn rules_doc_examples() {
    let bless = std::env::var_os("TSW_BLESS").is_some();
    let goldens = root().join("tests/rules");
    let mut checker = Checker::new().expect("node and wasmtime start");
    let mut failures = Vec::new();
    let mut rejects = BTreeSet::new();
    let mut fixes = BTreeSet::new();
    for b in rule_blocks(&rules_doc()) {
        let at = format!("rules.md:{} ({:?} {})", b.line, b.kind, b.id);
        match b.kind {
            BlockKind::Reject => {
                assert!(
                    rejects.insert(b.id.clone()),
                    "{at}: a second reject block for this id"
                );
                let got = match compile(&b.src) {
                    Ok(_) => {
                        failures.push(format!("{at}: compiled, but the rule says it is rejected"));
                        continue;
                    }
                    Err(e) if e.rule != Some(b.code.as_str()) => {
                        failures.push(format!(
                            "{at}: the error names rule {:?}, not {}",
                            e.rule, b.code
                        ));
                        continue;
                    }
                    Err(e) => match &e.fix {
                        None => format!("{e}\n"),
                        Some(f) => {
                            let (fixed, before) = apply(&b.src, e.file.as_deref(), f);
                            if let Err(m) = check(&mut checker, &fixed) {
                                failures.push(format!("{at}: the fix does not work: {m}"));
                            }
                            format!(
                                "{e}\nfix {}:{}: `{}` -> `{}`\n",
                                f.line, f.col, before, f.text
                            )
                        }
                    },
                };
                let path = goldens.join(format!("{}.txt", b.id));
                if bless {
                    std::fs::write(&path, &got).expect("golden is writable");
                    continue;
                }
                match std::fs::read_to_string(&path) {
                    Ok(want) if want == got => {}
                    Ok(want) => failures.push(format!(
                        "{at}: message changed\n  want: {want}  got:  {got}"
                    )),
                    Err(_) => failures.push(format!(
                        "{at}: no golden; run with TSW_BLESS=1 to write it\n  got:  {got}"
                    )),
                }
            }
            BlockKind::Fix | BlockKind::Example => {
                if let BlockKind::Fix = b.kind {
                    fixes.insert(b.id.clone());
                }
                if block_world(&b.src).is_some()
                    && let Err(e) = compile(&b.src)
                {
                    failures.push(format!("{at}: does not fit its world: {e}"));
                }
                if let Err(m) = check(&mut checker, &b.src) {
                    failures.push(format!("{at}: {m}"));
                }
            }
        }
    }
    for id in rejects.difference(&fixes) {
        failures.push(format!("rule {id} has no fix block"));
    }
    for e in std::fs::read_dir(&goldens).expect("tests/rules exists") {
        let p = e.expect("readable entry").path();
        let id = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_owned();
        if !rejects.contains(&id) {
            failures.push(format!(
                "{} belongs to no rule in docs/rules.md",
                p.display()
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_code_has_a_rule() {
    let doc = rules_doc();
    let heads: BTreeSet<&str> = doc
        .lines()
        .filter_map(|l| l.strip_prefix("### "))
        .map(|h| h.trim_matches('`'))
        .collect();
    let mut missing = Vec::new();
    let mut found = 0;
    let files = sources(&root().join("crates/tsw/src")).into_iter();
    for p in files.filter(|p| p.extension().is_some_and(|e| e == "rs")) {
        let src = std::fs::read_to_string(&p).expect("source is readable");
        for code in codes(&src) {
            found += 1;
            if !heads.contains(code.as_str()) {
                missing.push(format!("{}: {code}", p.display()));
            }
        }
    }
    assert!(found >= 100, "only {found} codes found in the compiler");
    assert!(
        missing.is_empty(),
        "codes with no ### heading in docs/rules.md:\n{}",
        missing.join("\n")
    );
}

fn codes(src: &str) -> Vec<String> {
    src.split('"')
        .skip(1)
        .step_by(2)
        .filter(|w| {
            !w.starts_with("tsw-")
                && w.contains('-')
                && w.split('-').all(|part| {
                    !part.is_empty()
                        && part
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                })
        })
        .map(str::to_owned)
        .collect()
}

fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).expect("the source directory exists") {
        let p = e.expect("readable entry").path();
        if p.is_dir() {
            out.extend(sources(&p));
        } else {
            out.push(p);
        }
    }
    out
}
