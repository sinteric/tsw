use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};
use tsw::{CompileError, Options, Output, World};

mod lsp;

pub(crate) const RULES_URL: &str = "https://github.com/sinteric/tsw/blob/main/docs/rules.md";
const MAX_FIXES: usize = 100;

const USAGE: &str = "usage:
  tsw check <entry.ts> [--world <file.wit>] [--json]
  tsw build <entry.ts> -o <out.wasm> [--world <file.wit>] [--strip-sites] [--call-stack] [--json]
  tsw fix <entry.ts> [--world <file.wit>] [--dry-run] [--json]
  tsw site <module.wasm> [<site>] [--json]
  tsw dts <file.wit>
  tsw lsp";

struct Args {
    cmd: String,
    pos: Vec<String>,
    world: Option<String>,
    out: Option<String>,
    json: bool,
    dry_run: bool,
    strip: bool,
    call_stack: bool,
}

fn parse(argv: Vec<String>) -> Result<Args, String> {
    let mut it = argv.into_iter();
    let cmd = it.next().ok_or("no command")?;
    let mut a = Args {
        cmd,
        pos: vec![],
        world: None,
        out: None,
        json: false,
        dry_run: false,
        strip: false,
        call_stack: false,
    };
    while let Some(s) = it.next() {
        match s.as_str() {
            "--json" => a.json = true,
            "--dry-run" => a.dry_run = true,
            "--strip-sites" => a.strip = true,
            "--call-stack" => a.call_stack = true,
            "--world" => a.world = Some(it.next().ok_or("--world needs a file")?),
            "-o" => a.out = Some(it.next().ok_or("-o needs a file")?),
            f if f.starts_with('-') => return Err(format!("unknown flag `{f}`")),
            _ => a.pos.push(s),
        }
    }
    Ok(a)
}

fn main() -> ExitCode {
    let a = match parse(std::env::args().skip(1).collect()) {
        Ok(a) => a,
        Err(e) => return usage(&e),
    };
    let r = match a.cmd.as_str() {
        "check" => check(&a),
        "build" => build(&a),
        "fix" => fix(&a),
        "site" => site(&a),
        "dts" => dts(&a),
        "lsp" => lsp(),
        _ => return usage(&format!("unknown command `{}`", a.cmd)),
    };
    match r {
        Ok(code) => code,
        Err(e) => fail(&a, &e),
    }
}

fn usage(msg: &str) -> ExitCode {
    eprintln!("tsw: {msg}\n{USAGE}");
    ExitCode::from(2)
}

fn fail(a: &Args, msg: &str) -> ExitCode {
    if a.json {
        println!("{}", json!({ "ok": false, "failure": msg }));
    } else {
        eprintln!("tsw: {msg}");
    }
    ExitCode::from(2)
}

fn one<'a>(a: &'a Args, what: &str) -> Result<&'a str, String> {
    match a.pos.as_slice() {
        [p] => Ok(p),
        _ => Err(format!("give one {what}")),
    }
}

fn entry(a: &Args) -> Result<&str, String> {
    let p = one(a, "entry file")?;
    std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?;
    Ok(p)
}

fn world(a: &Args) -> Result<Option<World>, String> {
    let Some(p) = &a.world else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?;
    World::parse(&text)
        .map(Some)
        .map_err(|e| format!("{p}: {e}"))
}

fn split(entry: &str) -> (PathBuf, String) {
    let p = Path::new(entry);
    let dir = p.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let name = p
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    (dir, name)
}

fn error_json(e: &CompileError) -> Value {
    let fix = e.fix.as_ref().map(|f| {
        json!({
            "start": f.start,
            "end": f.end,
            "line": f.line,
            "col": f.col,
            "text": f.text,
        })
    });
    json!({
        "code": e.rule,
        "message": e.msg,
        "file": e.file,
        "line": e.line,
        "col": e.col,
        "fix": fix,
        "docs": e.rule.map(|r| format!("{RULES_URL}#{r}")),
    })
}

fn print_error(e: &CompileError) {
    eprintln!("{e}");
    if let Some(f) = &e.fix {
        eprintln!("  fix at {}:{}: {}", f.line, f.col, f.text);
    }
    if let Some(r) = e.rule {
        eprintln!("  see {RULES_URL}#{r}");
    }
}

fn report(a: &Args, r: &Result<Output, CompileError>, extra: Value) -> ExitCode {
    match r {
        Ok(out) => {
            if a.json {
                let v = json!({
                    "ok": true,
                    "errors": [],
                    "wasm_bytes": out.wasm.len(),
                    "sites": out.sites.len(),
                });
                println!("{}", merged(v, &extra));
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if a.json {
                let v =
                    json!({ "ok": false, "errors": e.all().map(error_json).collect::<Vec<_>>() });
                println!("{}", merged(v, &extra));
            } else {
                e.all().for_each(print_error);
            }
            ExitCode::from(1)
        }
    }
}

fn merged(mut v: Value, extra: &Value) -> Value {
    if let (Some(m), Some(x)) = (v.as_object_mut(), extra.as_object()) {
        m.extend(x.clone());
    }
    v
}

fn check(a: &Args) -> Result<ExitCode, String> {
    let entry = entry(a)?;
    let w = world(a)?;
    let opts = Options {
        world: w.as_ref(),
        ..Options::default()
    };
    Ok(report(a, &compile_over(entry, &opts, &[]), json!({})))
}

fn build(a: &Args) -> Result<ExitCode, String> {
    let entry = entry(a)?;
    let out = a.out.as_deref().ok_or("build needs -o <out.wasm>")?;
    let w = world(a)?;
    let opts = Options {
        world: w.as_ref(),
        call_stack: a.call_stack,
    };
    let mut r = compile_over(entry, &opts, &[]);
    if let Ok(o) = &mut r {
        if a.strip {
            o.wasm = tsw::strip_sites(&o.wasm);
        }
        std::fs::write(out, &o.wasm).map_err(|e| format!("{out}: {e}"))?;
    }
    Ok(report(a, &r, json!({ "out": out })))
}

fn fix(a: &Args) -> Result<ExitCode, String> {
    let entry = entry(a)?;
    let w = world(a)?;
    let (dir, _) = split(entry);
    let mut texts: Vec<(PathBuf, String)> = vec![];
    let mut applied = vec![];
    let r = loop {
        let opts = Options {
            world: w.as_ref(),
            ..Options::default()
        };
        let r = compile_over(entry, &opts, &texts);
        let Err(e) = &r else { break r };
        let fixable = e
            .all()
            .find_map(|e| Some((e, e.fix.as_ref()?, e.file.as_ref()?)));
        let Some((e, f, file)) = fixable else {
            break r;
        };
        if applied.len() == MAX_FIXES {
            break r;
        }
        let path = dir.join(file);
        let old = match texts.iter().find(|(p, _)| *p == path) {
            Some((_, t)) => t.clone(),
            None => std::fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?,
        };
        let Some(new) = f.apply(&old) else {
            break r;
        };
        if new == old {
            break r;
        }
        applied.push(json!({
            "code": e.rule,
            "file": file,
            "line": f.line,
            "col": f.col,
            "removed": old[f.start..f.end],
            "inserted": f.text,
        }));
        texts.retain(|(p, _)| *p != path);
        texts.push((path, new));
    };
    if !a.dry_run {
        for (p, t) in &texts {
            std::fs::write(p, t).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    if !a.json {
        for x in &applied {
            eprintln!(
                "fixed {}:{}:{}: {} -> {}",
                x["file"].as_str().unwrap_or_default(),
                x["line"],
                x["col"],
                x["removed"],
                x["inserted"]
            );
        }
    }
    Ok(report(
        a,
        &r,
        json!({ "fixed": applied, "written": !a.dry_run }),
    ))
}

pub(crate) fn compile_over(
    entry: &str,
    opts: &Options<'_>,
    texts: &[(PathBuf, String)],
) -> Result<Output, CompileError> {
    let (dir, name) = split(entry);
    let read = |p: &str| {
        let path = dir.join(p);
        match texts.iter().find(|(q, _)| *q == path) {
            Some((_, t)) => Some(t.clone()),
            None => std::fs::read_to_string(path).ok(),
        }
    };
    tsw::compile_files_with(&name, &read, opts)
}

fn site_json(id: usize, s: &tsw::TrapSite) -> Value {
    json!({
        "site": id,
        "kind": format!("{:?}", s.kind).to_lowercase(),
        "message": s.kind.message(),
        "file": s.file,
        "line": s.line,
        "col": s.col,
        "end_line": s.end_line,
        "end_col": s.end_col,
    })
}

fn site(a: &Args) -> Result<ExitCode, String> {
    let (path, id) = match a.pos.as_slice() {
        [p] => (p, None),
        [p, n] => (
            p,
            Some(n.parse::<u32>().map_err(|_| "site must be a number")?),
        ),
        _ => return Err("give a module and at most one site".to_owned()),
    };
    let wasm = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let list: Vec<(usize, tsw::TrapSite)> = match id {
        Some(n) => {
            let s = tsw::trap_site(&wasm, n).ok_or(format!("no site {n} in {path}"))?;
            vec![(n as usize, s)]
        }
        None => tsw::trap_sites(&wasm)
            .into_iter()
            .enumerate()
            .map(|(i, s)| (tsw::site_number(i, s.kind) as usize, s))
            .collect(),
    };
    if a.json {
        let v: Vec<Value> = list.iter().map(|(i, s)| site_json(*i, s)).collect();
        println!("{}", json!({ "ok": true, "sites": v }));
    } else {
        for (i, s) in &list {
            println!("{i}: {s}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn dts(a: &Args) -> Result<ExitCode, String> {
    let p = one(a, "WIT file")?;
    let text = std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?;
    let w = World::parse(&text).map_err(|e| format!("{p}: {e}"))?;
    if a.json {
        println!(
            "{}",
            json!({ "ok": true, "declarations": w.declarations() })
        );
    } else {
        print!("{}", w.declarations());
    }
    Ok(ExitCode::SUCCESS)
}

fn lsp() -> Result<ExitCode, String> {
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut output = std::io::stdout().lock();
    lsp::serve(&mut input, &mut output)?;
    Ok(ExitCode::SUCCESS)
}
