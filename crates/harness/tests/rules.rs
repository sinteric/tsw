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
    line: usize,
    src: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn blocks(doc: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut lines = doc.lines().enumerate();
    while let Some((n, line)) = lines.next() {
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
        out.push(Block {
            kind,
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
                let got = match tsw::compile(&b.src) {
                    Ok(_) => {
                        failures.push(format!("{at}: compiled, but the rule says it is rejected"));
                        continue;
                    }
                    Err(e) if e.rule.is_some_and(|r| r != b.id) => {
                        failures.push(format!("{at}: the error names rule {:?}", e.rule));
                        continue;
                    }
                    Err(e) => match &e.fix {
                        None => format!("{e}\n"),
                        Some(f) => {
                            let fixed = f.apply(&b.src);
                            if let Err(m) = checker.check(&fixed) {
                                failures.push(format!("{at}: the fix does not work: {}", m.what));
                            }
                            format!(
                                "{e}\nfix {}:{}: `{}` -> `{}`\n",
                                f.line,
                                f.col,
                                &b.src[f.start..f.end],
                                f.text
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
                if let Err(m) = checker.check(&b.src) {
                    failures.push(format!("{at}: {}", m.what));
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
