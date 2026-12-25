use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tsw::{CompileError, Options, World};

use crate::{RULES_URL, compile_over};

struct Server {
    open: BTreeMap<PathBuf, String>,
    shown: BTreeSet<PathBuf>,
    errors: BTreeMap<PathBuf, Vec<CompileError>>,
    world: Option<World>,
    world_error: Option<String>,
}

const MAX_MESSAGE: usize = 64 << 20;

pub(crate) fn serve(input: &mut dyn BufRead, output: &mut dyn Write) -> Result<(), String> {
    let mut s = Server {
        open: BTreeMap::new(),
        shown: BTreeSet::new(),
        errors: BTreeMap::new(),
        world: None,
        world_error: None,
    };
    let mut down = false;
    while let Some(msg) = read(input)? {
        let id = msg.get("id").cloned();
        let method = msg["method"].as_str().unwrap_or_default();
        let params = &msg["params"];
        let mut out = vec![];
        let result = match method {
            "initialize" => Some(s.initialize(params, &mut out)),
            "shutdown" => {
                down = true;
                Some(Value::Null)
            }
            "exit" => {
                return if down {
                    Ok(())
                } else {
                    Err("exit before shutdown".to_owned())
                };
            }
            "textDocument/didOpen" => {
                let d = &params["textDocument"];
                s.set(d["uri"].as_str(), d["text"].as_str(), &mut out);
                None
            }
            "textDocument/didChange" => {
                let text = params["contentChanges"]
                    .as_array()
                    .and_then(|c| c.last())
                    .and_then(|c| c["text"].as_str());
                s.set(params["textDocument"]["uri"].as_str(), text, &mut out);
                None
            }
            "textDocument/didClose" => {
                if let Some(p) = params["textDocument"]["uri"].as_str().map(path_of) {
                    s.open.remove(&p);
                }
                None
            }
            "textDocument/codeAction" => Some(s.actions(params)),
            _ => id.as_ref().map(|_| Value::Null),
        };
        if let (Some(id), Some(r)) = (id, result) {
            out.insert(0, json!({ "jsonrpc": "2.0", "id": id, "result": r }));
        }
        for m in out {
            write(output, &m)?;
        }
    }
    Ok(())
}

impl Server {
    fn initialize(&mut self, params: &Value, out: &mut Vec<Value>) -> Value {
        if let Some(p) = params["initializationOptions"]["world"].as_str() {
            match std::fs::read_to_string(p)
                .map_err(|e| e.to_string())
                .and_then(|t| World::parse(&t))
            {
                Ok(w) => self.world = Some(w),
                Err(e) => {
                    let msg = format!("the world {p} does not load: {e}");
                    out.push(json!({
                        "jsonrpc": "2.0",
                        "method": "window/showMessage",
                        "params": { "type": 1, "message": msg },
                    }));
                    self.world_error = Some(msg);
                }
            }
        }
        json!({
            "capabilities": {
                "textDocumentSync": 1,
                "codeActionProvider": { "codeActionKinds": ["quickfix"] },
            },
            "serverInfo": { "name": "tsw" },
        })
    }

    fn set(&mut self, uri: Option<&str>, text: Option<&str>, out: &mut Vec<Value>) {
        let (Some(uri), Some(text)) = (uri, text) else {
            return;
        };
        let path = path_of(uri);
        self.open.insert(path.clone(), text.to_owned());
        self.check(&path, out);
    }

    fn check(&mut self, entry: &Path, out: &mut Vec<Value>) {
        let texts: Vec<(PathBuf, String)> = self
            .open
            .iter()
            .map(|(p, t)| (p.clone(), t.clone()))
            .collect();
        let dir = entry.parent().unwrap_or(Path::new(""));
        let opts = Options {
            world: self.world.as_ref(),
            ..Options::default()
        };
        let r = match &self.world_error {
            Some(msg) => Err(CompileError {
                msg: msg.clone(),
                line: 1,
                col: 1,
                ..CompileError::default()
            }),
            None => compile_over(&entry.to_string_lossy(), &opts, &texts),
        };
        self.errors.clear();
        let mut now: BTreeMap<PathBuf, Vec<Value>> = BTreeMap::new();
        let found = r.err().map_or_else(Vec::new, |mut e| {
            let more = std::mem::take(&mut e.more);
            std::iter::once(e).chain(more).collect()
        });
        for e in found {
            let at = e
                .file
                .as_ref()
                .map_or_else(|| entry.to_path_buf(), |f| dir.join(f));
            let text = self.text(&at);
            now.entry(at.clone())
                .or_default()
                .push(diagnostic(&e, &text));
            self.errors.entry(at).or_default().push(e);
        }
        let stale: Vec<PathBuf> = self
            .shown
            .iter()
            .filter(|p| !now.contains_key(*p))
            .cloned()
            .collect();
        for p in &stale {
            out.push(publish(p, &[]));
            self.shown.remove(p);
        }
        if !now.contains_key(entry) && !stale.iter().any(|p| p == entry) {
            out.push(publish(entry, &[]));
        }
        for (p, d) in now {
            out.push(publish(&p, &d));
            self.shown.insert(p);
        }
    }

    fn text(&self, p: &Path) -> String {
        self.open
            .get(p)
            .cloned()
            .or_else(|| std::fs::read_to_string(p).ok())
            .unwrap_or_default()
    }

    fn actions(&self, params: &Value) -> Value {
        let Some(uri) = params["textDocument"]["uri"].as_str() else {
            return json!([]);
        };
        let p = path_of(uri);
        let Some(errors) = self.errors.get(&p) else {
            return json!([]);
        };
        let text = self.text(&p);
        let near = |e: &&CompileError| touches(&params["range"], &diagnostic(e, &text)["range"]);
        let actions = errors
            .iter()
            .filter(near)
            .filter_map(|e| action(uri, &text, e));
        Value::Array(actions.collect())
    }
}

fn touches(asked: &Value, shown: &Value) -> bool {
    let at = |v: &Value| Some((v["line"].as_u64()?, v["character"].as_u64()?));
    let (Some(from), Some(to)) = (at(&asked["start"]), at(&asked["end"])) else {
        return true;
    };
    at(&shown["start"]).is_some_and(|s| s <= to) && at(&shown["end"]).is_some_and(|e| from <= e)
}

fn action(uri: &str, text: &str, e: &CompileError) -> Option<Value> {
    let f = e.fix.as_ref()?;
    let old = text.get(f.start..f.end)?;
    let (start, end) = (position(text, f.start)?, position(text, f.end)?);
    Some(json!({
        "title": format!("Replace `{old}` with `{}`", f.text),
        "kind": "quickfix",
        "isPreferred": true,
        "diagnostics": [diagnostic(e, text)],
        "edit": { "changes": { uri: [{
            "range": { "start": start, "end": end },
            "newText": f.text,
        }] } },
    }))
}

fn diagnostic(e: &CompileError, text: &str) -> Value {
    let at = offset(text, e.line, e.col);
    let end = e
        .fix
        .as_ref()
        .filter(|f| f.start == at && f.end > at)
        .map_or_else(|| word_end(text, at), |f| f.end);
    let mut d = json!({
        "range": {
            "start": position(text, at).unwrap_or(json!({ "line": 0, "character": 0 })),
            "end": position(text, end).unwrap_or(json!({ "line": 0, "character": 0 })),
        },
        "severity": 1,
        "source": "tsw",
        "message": e.msg,
    });
    if let (Some(r), Some(m)) = (e.rule, d.as_object_mut()) {
        m.insert("code".to_owned(), json!(r));
        m.insert(
            "codeDescription".to_owned(),
            json!({ "href": format!("{RULES_URL}#{r}") }),
        );
    }
    d
}

fn publish(p: &Path, diags: &[Value]) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/publishDiagnostics",
        "params": { "uri": uri_of(p), "diagnostics": diags },
    })
}

fn offset(text: &str, line: usize, col: usize) -> usize {
    if line == 0 {
        return 0;
    }
    let start: usize = text
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum();
    (start + col.saturating_sub(1)).min(text.len())
}

fn word_end(text: &str, at: usize) -> usize {
    let rest = text.get(at..).unwrap_or_default();
    let n = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .unwrap_or(rest.len());
    if n == 0 {
        rest.chars().next().map_or(at, |c| at + c.len_utf8())
    } else {
        at + n
    }
}

fn position(text: &str, at: usize) -> Option<Value> {
    let pre = text.get(..at)?;
    let line = pre.matches('\n').count();
    let start = pre.rfind('\n').map_or(0, |p| p + 1);
    let character: usize = pre[start..].chars().map(char::len_utf16).sum();
    Some(json!({ "line": line, "character": character }))
}

fn path_of(uri: &str) -> PathBuf {
    let raw = uri.strip_prefix("file://").unwrap_or(uri);
    let b = raw.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    PathBuf::from(String::from_utf8_lossy(&out).into_owned())
}

fn uri_of(p: &Path) -> String {
    let mut s = String::from("file://");
    for b in p.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            s.push(char::from(b));
        } else {
            let _ = write!(s, "%{b:02X}");
        }
    }
    s
}

fn read(input: &mut dyn BufRead) -> Result<Option<Value>, String> {
    let mut len = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(n) = line.strip_prefix("Content-Length:") {
            len = n.trim().parse::<usize>().ok();
        }
    }
    let n = len.ok_or("a message without Content-Length")?;
    if n > MAX_MESSAGE {
        return Err(format!(
            "a message of {n} bytes is over the {MAX_MESSAGE} byte limit"
        ));
    }
    let mut body = vec![0; n];
    input.read_exact(&mut body).map_err(|e| e.to_string())?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn write(output: &mut dyn Write, v: &Value) -> Result<(), String> {
    let body = v.to_string();
    write!(output, "Content-Length: {}\r\n\r\n{body}", body.len()).map_err(|e| e.to_string())?;
    output.flush().map_err(|e| e.to_string())
}
