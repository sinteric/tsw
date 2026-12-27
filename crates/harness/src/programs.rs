use std::path::{Path, PathBuf};

use crate::{
    Source, generate, generate_dates, generate_json, generate_kinds, generate_maps,
    generate_members, generate_objects, generate_patterns, generate_records, generate_steps,
    generate_texts, generate_together, split,
};

#[derive(Debug)]
pub enum BlockKind {
    Reject,
    Fix,
    Example,
}

pub struct Block {
    pub kind: BlockKind,
    pub id: String,
    pub code: String,
    pub line: usize,
    pub src: String,
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn sources() -> Vec<(String, String)> {
    let root = root();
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

fn under(dir: &Path, at: &str, out: &mut Vec<(String, String)>) {
    let mut paths: Vec<_> = std::fs::read_dir(dir.join(at))
        .expect("the program's folder exists")
        .map(|e| e.expect("readable entry").path())
        .collect();
    paths.sort_by_key(|p| (p.file_name() != Some("main.ts".as_ref()), p.clone()));
    for p in paths {
        let name = p.strip_prefix(dir).unwrap_or(&p).display().to_string();
        if p.is_dir() {
            under(dir, &name, out);
        } else {
            out.push((name, std::fs::read_to_string(&p).expect("readable source")));
        }
    }
}

pub fn folders() -> Vec<Source> {
    let dir = root().join("tests/programs");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .expect("the programs exist")
        .map(|e| e.expect("readable entry").path())
        .collect();
    names.sort();
    names
        .iter()
        .map(|p| {
            let mut files = vec![];
            under(p, "", &mut files);
            Source {
                name: p.strip_prefix(root()).unwrap_or(p).display().to_string(),
                files,
            }
        })
        .collect()
}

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

pub fn generated(seed: u64) -> Vec<(String, String)> {
    if seed % 4 == 1 {
        let src = generate_objects(&bytes(seed, 4096));
        return vec![("main.ts".to_owned(), src)];
    }
    if seed % 8 == 3 {
        let made = if seed % 16 == 3 {
            generate_texts
        } else {
            generate_dates
        };
        let src = made(&bytes(seed, 4096));
        return vec![("main.ts".to_owned(), src)];
    }
    if seed % 8 == 7 {
        let made = if seed % 16 == 7 {
            generate_maps
        } else {
            generate_records
        };
        let src = made(&bytes(seed, 4096));
        return vec![("main.ts".to_owned(), src)];
    }
    if seed % 8 == 2 {
        let made = if seed % 16 == 10 {
            generate_patterns
        } else {
            generate_json
        };
        let src = made(&bytes(seed, 4096));
        return vec![("main.ts".to_owned(), src)];
    }
    if seed % 8 == 4 {
        let made = if seed % 16 == 12 {
            generate_members
        } else {
            generate_kinds
        };
        let src = made(&bytes(seed, 4096));
        return vec![("main.ts".to_owned(), src)];
    }
    if seed % 16 == 14 {
        let src = generate_together(&bytes(seed, 4096));
        return vec![("main.ts".to_owned(), src)];
    }
    if seed % 16 == 6 {
        let src = generate_steps(&bytes(seed, 4096));
        return vec![("main.ts".to_owned(), src)];
    }
    let src = generate(&bytes(seed, 4096));
    if seed.is_multiple_of(3) {
        split(&src, 1 + (seed as usize / 3) % 3)
    } else {
        vec![("main.ts".to_owned(), src)]
    }
}

pub fn rules_doc() -> String {
    std::fs::read_to_string(root().join("docs/rules.md")).expect("docs/rules.md is readable")
}

pub fn block_files(src: &str) -> Option<Vec<(String, String)>> {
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

pub fn block_world(src: &str) -> Option<tsw::World> {
    let text: Vec<&str> = src
        .lines()
        .filter_map(|l| l.strip_prefix("// world: "))
        .collect();
    if text.is_empty() {
        return None;
    }
    Some(tsw::World::parse(&text.join("\n")).expect("the block's world reads"))
}

pub fn with_world(src: &str) -> String {
    let Some(w) = block_world(src) else {
        return src.to_owned();
    };
    let host: String = w
        .declarations()
        .lines()
        .filter(|l| !l.starts_with("export "))
        .map(|l| format!("{l}\n"))
        .collect();
    format!("{host}{src}")
}

pub fn rule_blocks(doc: &str) -> Vec<Block> {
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
            Some("reject") => BlockKind::Reject,
            Some("fix") => BlockKind::Fix,
            Some("example") => BlockKind::Example,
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
