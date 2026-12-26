use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use harness::{Checker, root};

const USAGE: &str = "usage: test262 <the file that scripts/test262/convert.mjs wrote>";
const DIFFERS: &str = "differs";
const FIXES: usize = 12;

struct Test {
    file: String,
    whole: Option<String>,
    parts: Vec<Vec<String>>,
}

enum Ran {
    Same,
    Stopped,
    Differs,
    NotPrinted,
}

struct Kept {
    order: (usize, usize),
    area: String,
    src: String,
}

#[derive(Default)]
struct Found {
    kept: Vec<Kept>,
    refused: usize,
    not_printed: usize,
}

fn tests(text: &str) -> Option<Vec<Test>> {
    let all: serde_json::Value = serde_json::from_str(text).ok()?;
    let texts = |v: &serde_json::Value| -> Option<Vec<String>> {
        v.as_array()?
            .iter()
            .map(|s| Some(s.as_str()?.to_owned()))
            .collect()
    };
    all.as_array()?
        .iter()
        .map(|t| {
            Some(Test {
                file: t["file"].as_str()?.to_owned(),
                whole: t["whole"].as_str().map(str::to_owned),
                parts: t["parts"]
                    .as_array()?
                    .iter()
                    .map(texts)
                    .collect::<Option<_>>()?,
            })
        })
        .collect()
}

fn short(file: &str) -> &str {
    let file = file.strip_suffix(".js").unwrap_or(file);
    ["built-ins/", "staging/sm/", "staging/"]
        .iter()
        .find_map(|start| file.strip_prefix(start))
        .unwrap_or(file)
}

fn area(file: &str) -> String {
    let mut parts = short(file).split('/');
    let first = parts.next().unwrap_or_default().to_lowercase();
    match parts.next() {
        Some(kind) if first == "temporal" => format!("{first}_{}", kind.to_lowercase()),
        _ => first,
    }
}

fn name(file: &str) -> String {
    let start = if file.starts_with("staging/") {
        "staging_"
    } else {
        ""
    };
    let plain = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
    format!(
        "{start}{}",
        short(file).chars().map(plain).collect::<String>()
    )
}

fn compiled(src: &str) -> Option<String> {
    let mut src = src.to_owned();
    for _ in 0..FIXES {
        let Err(e) = tsw::compile(&src) else {
            return Some(src);
        };
        let fix = e.all().find_map(|e| e.fix.as_ref())?;
        src = fix.apply(&src)?;
    }
    None
}

fn ran(checker: &mut Checker, src: &str) -> Option<Ran> {
    match checker.check(src) {
        Ok(r) if r.calls == 0 => None,
        Ok(r) if r.traps > 0 => Some(Ran::Stopped),
        Ok(_) => Some(Ran::Same),
        Err(m) if m.what.starts_with("printer") => Some(Ran::NotPrinted),
        Err(_) => Some(Ran::Differs),
    }
}

fn tried(checker: &mut Checker, form: &str, name: &str) -> Option<(Ran, String)> {
    let src = compiled(&form.replacen("NAME", name, 1))?;
    let ran = ran(checker, &src)?;
    Some((ran, src))
}

fn convert(checker: &mut Checker, (at, test): (usize, &Test), found: &mut Found) {
    let (area, name) = (area(&test.file), name(&test.file));
    let whole = test
        .whole
        .as_ref()
        .and_then(|w| tried(checker, w, &name))
        .filter(|(ran, _)| matches!(ran, Ran::Same | Ran::Differs));
    let mut kept = vec![];
    if !matches!(whole, Some((Ran::Same, _))) {
        for (i, forms) in test.parts.iter().enumerate() {
            let name = format!("{name}_{}", i + 1);
            match forms.iter().find_map(|f| tried(checker, f, &name)) {
                Some((Ran::NotPrinted, _)) => found.not_printed += 1,
                Some(one) => kept.push((i + 1, one)),
                None => found.refused += 1,
            }
        }
    }
    if !kept.iter().any(|(_, (ran, _))| matches!(ran, Ran::Differs)) {
        kept.extend(whole.map(|one| (0, one)));
    }
    found
        .kept
        .extend(kept.into_iter().map(|(i, (ran, src))| Kept {
            order: (at, i),
            area: match ran {
                Ran::Differs => DIFFERS.to_owned(),
                _ => area.clone(),
            },
            src,
        }));
}

fn all_found(tests: &[Test]) -> Result<Found, String> {
    let next = AtomicUsize::new(0);
    let work = || -> Result<Found, String> {
        let mut checker = Checker::new()?;
        let mut found = Found::default();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(test) = tests.get(at) else {
                return Ok(found);
            };
            convert(&mut checker, (at, test), &mut found);
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let done = Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let found = work();
                done.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(found);
            });
        }
    });
    let mut all = Found::default();
    for one in done.into_inner().unwrap_or_else(PoisonError::into_inner) {
        let one = one?;
        all.kept.extend(one.kept);
        all.refused += one.refused;
        all.not_printed += one.not_printed;
    }
    all.kept.sort_by_key(|k| k.order);
    Ok(all)
}

fn body(src: &str) -> &str {
    src.find("()").map_or(src, |at| &src[at..])
}

fn written(dir: &Path, found: &Found) -> std::io::Result<usize> {
    let mut seen = HashSet::new();
    let mut files: BTreeMap<&str, String> = BTreeMap::new();
    for k in &found.kept {
        if seen.insert(body(&k.src)) {
            let text = files.entry(&k.area).or_default();
            let gap = if text.is_empty() { "" } else { "\n" };
            let _ = write!(text, "{gap}{}", k.src);
        }
    }
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    for (area, text) in files {
        std::fs::write(dir.join(format!("{area}.ts")), text)?;
    }
    Ok(seen.len())
}

fn run(path: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let tests = tests(&text).ok_or_else(|| format!("{path} is not a list of tests"))?;
    let found = all_found(&tests)?;
    let count = written(&root().join("tests/test262"), &found).map_err(|e| e.to_string())?;
    let differ = found.kept.iter().filter(|k| k.area == DIFFERS).count();
    Ok(format!(
        "{count} functions, {differ} that differ from Node, {} checks refused by the compiler, {} not printed as JavaScript",
        found.refused, found.not_printed
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [path] = args.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(path) {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
