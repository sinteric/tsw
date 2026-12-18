use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use harness::Checker;

#[derive(Debug)]
enum Kind {
    Reject,
    Fix,
    Example,
}

struct Block {
    kind: Kind,
    id: String,
    code: String,
    line: usize,
    src: String,
}

fn files(src: &str) -> Option<Vec<(String, String)>> {
    if !src.starts_with("// file: ") {
        return None;
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for line in src.lines() {
        if let Some(name) = line.strip_prefix("// file: ") {
            out.push((name.trim().to_owned(), String::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(line);
            last.1.push('\n');
        }
    }
    Some(out)
}

fn refs(files: &[(String, String)]) -> Vec<(&str, &str)> {
    files
        .iter()
        .map(|(n, s)| (n.as_str(), s.as_str()))
        .collect()
}

fn world(src: &str) -> Option<tsw::World> {
    let text: Vec<&str> = src
        .lines()
        .filter_map(|l| l.strip_prefix("// world: "))
        .collect();
    if text.is_empty() {
        return None;
    }
    Some(tsw::World::parse(&text.join("\n")).expect("the block's world reads"))
}

fn compile(src: &str) -> Result<tsw::Output, tsw::CompileError> {
    let w = world(src);
    match (files(src), &w) {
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

fn with_world(src: &str) -> String {
    let Some(w) = world(src) else {
        return src.to_owned();
    };
    let host: String = w
        .declarations()
        .lines()
        .filter(|l| !l.starts_with("export declare "))
        .map(|l| format!("{l}\n"))
        .collect();
    format!("{host}{src}")
}

fn check(checker: &mut Checker, src: &str) -> Result<(), String> {
    let got = match files(src) {
        None => checker.check(&with_world(src)),
        Some(fs) => checker.check_files(&refs(&fs)),
    };
    got.map(|_| ()).map_err(|m| m.what)
}

fn apply(src: &str, file: Option<&str>, f: &tsw::Fix) -> (String, String) {
    match (files(src), file) {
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

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn blocks(doc: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut lines = doc.lines().enumerate();
    let mut parent: Option<String> = None;
    let mut sub = false;
    while let Some((n, line)) = lines.next() {
        if let Some(h) = line.strip_prefix("### ") {
            parent = Some(h.trim_matches('`').to_owned());
            sub = false;
        } else if line.starts_with("#### ") {
            sub = true;
        } else if line.starts_with("## ") {
            parent = None;
            sub = false;
        }
        let Some(info) = line.strip_prefix("```ts ") else {
            continue;
        };
        let mut words = info.split_whitespace();
        let kind = match words.next() {
            Some("reject") => Kind::Reject,
            Some("fix") => Kind::Fix,
            Some("example") => Kind::Example,
            other => panic!("rules.md:{}: unknown block kind {other:?}", n + 1),
        };
        let id = words.next().unwrap_or("example").to_owned();
        let mut src = String::new();
        for (_, l) in lines.by_ref() {
            if l == "```" {
                break;
            }
            src.push_str(l);
            src.push('\n');
        }
        let code = match (&parent, sub) {
            (Some(p), true) => p.clone(),
            _ => id.clone(),
        };
        out.push(Block {
            kind,
            code,
            id,
            line: n + 1,
            src,
        });
    }
    out
}

#[test]
fn rules_doc_examples() {
    let doc =
        std::fs::read_to_string(root().join("docs/rules.md")).expect("docs/rules.md is readable");
    let bless = std::env::var_os("TSW_BLESS").is_some();
    let goldens = root().join("tests/rules");
    let mut checker = Checker::new().expect("node and wasmtime start");
    let mut failures = Vec::new();
    let mut rejects = BTreeSet::new();
    let mut fixes = BTreeSet::new();
    for b in blocks(&doc) {
        let at = format!("rules.md:{} ({:?} {})", b.line, b.kind, b.id);
        match b.kind {
            Kind::Reject => {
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
            Kind::Fix | Kind::Example => {
                if let Kind::Fix = b.kind {
                    fixes.insert(b.id.clone());
                }
                if world(&b.src).is_some()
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
    let doc =
        std::fs::read_to_string(root().join("docs/rules.md")).expect("docs/rules.md is readable");
    let heads: BTreeSet<&str> = doc
        .lines()
        .filter_map(|l| l.strip_prefix("### "))
        .map(|h| h.trim_matches('`'))
        .collect();
    let mut missing = Vec::new();
    let mut found = 0;
    let dir = root().join("crates/tsw/src");
    for e in std::fs::read_dir(&dir).expect("crates/tsw/src exists") {
        let p = e.expect("readable entry").path();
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
    let mut out = Vec::new();
    let words: Vec<&str> = src.split('"').collect();
    for (i, w) in words.iter().enumerate().skip(1).step_by(2) {
        let before = words[i - 1].trim_end();
        let tagged = before.ends_with("rule: Some(")
            || before.ends_with("get_or_insert(")
            || (before.ends_with(',') && before.contains("err_rule"))
            || before.ends_with("=> \"")
            || before.ends_with("rule = Some(");
        let plain = !w.is_empty()
            && w.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && w.contains('-');
        if tagged && plain {
            out.push((*w).to_owned());
        }
    }
    out
}
