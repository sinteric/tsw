use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

const LIBRARY: &str = include_str!("../../tsw/lib/tsw.d.ts");

pub struct Source {
    pub name: String,
    pub files: Vec<(String, String)>,
}

impl Source {
    pub fn single(name: impl Into<String>, text: impl Into<String>) -> Source {
        Source {
            name: name.into(),
            files: vec![("main.ts".to_owned(), text.into())],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TscError {
    pub program: usize,
    pub code: String,
    pub place: String,
    pub message: String,
}

impl std::fmt::Display for TscError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}: {}", self.place, self.code, self.message)
    }
}

pub fn tsc(programs: &[Source]) -> Result<Vec<TscError>, String> {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("node_modules/typescript/bin/tsc");
    if !bin.exists() {
        return Err(format!(
            "{} is missing: run `npm ci --prefix crates/harness`",
            bin.display()
        ));
    }
    let dir = Dir::new()?;
    write(&dir.0.join("tsw.d.ts"), LIBRARY)?;
    for (i, p) in programs.iter().enumerate() {
        for (name, text) in &p.files {
            write(&dir.0.join(format!("p{i}")).join(name), text)?;
        }
    }
    let config = json!({
        "compilerOptions": {
            "strict": true,
            "noLib": true,
            "noEmit": true,
            "target": "es2022",
            "module": "esnext",
            "moduleResolution": "bundler",
            "moduleDetection": "force",
            "allowImportingTsExtensions": true,
            "types": [],
        },
    });
    write(&dir.0.join("tsconfig.json"), &config.to_string())?;
    let node = std::env::var("TSW_NODE").unwrap_or_else(|_| "node".to_owned());
    let out = Command::new(&node)
        .arg(&bin)
        .args(["--pretty", "false", "-p", "."])
        .current_dir(&dir.0)
        .output()
        .map_err(|e| format!("could not start `{node}`: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let errors: Vec<TscError> = text.lines().filter_map(error).collect();
    if errors.is_empty() && !out.status.success() {
        return Err(format!(
            "tsc failed: {text}{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(errors)
}

fn error(line: &str) -> Option<TscError> {
    let (at, rest) = line.split_once(": error ")?;
    let (code, message) = rest.split_once(": ")?;
    let (program, place) = at.strip_prefix('p')?.split_once('/')?;
    Some(TscError {
        program: program.parse().ok()?,
        code: code.to_owned(),
        place: place.to_owned(),
        message: message.to_owned(),
    })
}

struct Dir(PathBuf);

impl Dir {
    fn new() -> Result<Dir, String> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("tsw-tsc-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Dir(path))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    let at = |e| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(at)?;
    }
    std::fs::write(path, text).map_err(at)
}
