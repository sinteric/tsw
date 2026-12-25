use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Client {
    fn start() -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tsw"))
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("tsw lsp starts");
        let input = child.stdin.take().expect("stdin");
        let output = BufReader::new(child.stdout.take().expect("stdout"));
        Client {
            child,
            input,
            output,
        }
    }

    fn send(&mut self, v: &Value) {
        let body = v.to_string();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len()).expect("sent");
        self.input.flush().expect("flushed");
    }

    fn recv(&mut self) -> Value {
        let mut len = 0;
        loop {
            let mut line = String::new();
            self.output.read_line(&mut line).expect("header");
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some(n) = line.strip_prefix("Content-Length:") {
                len = n.trim().parse().expect("length");
            }
        }
        let mut body = vec![0; len];
        self.output.read_exact(&mut body).expect("body");
        serde_json::from_slice(&body).expect("json")
    }

    fn diagnostics_for(&mut self, uri: &str) -> Vec<Value> {
        loop {
            let m = self.recv();
            if m["method"] == "textDocument/publishDiagnostics" && m["params"]["uri"] == uri {
                return m["params"]["diagnostics"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
            }
        }
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tsw-lsp-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp folder");
    dir
}

const BAD: &str = "function rate(): decimal {\n  const s: string = \"가나\";\n  return decimal(\"1\").add(0.1);\n}\nexport function show(): string {\n  return rate().toString();\n}\n";

#[test]
fn diagnostics_fixes_and_shutdown() {
    let dir = folder("one");
    let uri = format!("file://{}/main.ts", dir.display());
    let mut c = Client::start();
    c.send(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }));
    let init = c.recv();
    assert_eq!(
        init["result"]["capabilities"]["textDocumentSync"], 1,
        "{init}"
    );
    c.send(&json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));
    c.send(
        &json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
            "textDocument": { "uri": uri, "languageId": "typescript", "version": 1, "text": BAD }
        }}),
    );
    let d = c.diagnostics_for(&uri);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0]["code"], "decimal-literal", "{d:?}");
    assert_eq!(
        d[0]["range"]["start"],
        json!({ "line": 2, "character": 26 }),
        "{d:?}"
    );
    assert_eq!(
        d[0]["range"]["end"],
        json!({ "line": 2, "character": 29 }),
        "{d:?}"
    );
    assert!(
        d[0]["codeDescription"]["href"]
            .as_str()
            .is_some_and(|h| h.ends_with("#decimal-literal")),
        "{d:?}"
    );
    c.send(
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/codeAction", "params": {
            "textDocument": { "uri": uri },
            "range": d[0]["range"],
            "context": { "diagnostics": d },
        }}),
    );
    let a = c.recv();
    let edit = &a["result"][0]["edit"]["changes"][&uri][0];
    assert_eq!(edit["newText"], "decimal(\"0.1\")", "{a}");
    assert_eq!(edit["range"], d[0]["range"], "{a}");
    let fixed = BAD.replace("add(0.1)", "add(decimal(\"0.1\"))");
    c.send(
        &json!({ "jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": { "uri": uri, "version": 2 },
            "contentChanges": [{ "text": fixed }],
        }}),
    );
    assert!(
        c.diagnostics_for(&uri).is_empty(),
        "the fixed text has no error"
    );
    c.send(&json!({ "jsonrpc": "2.0", "id": 3, "method": "shutdown" }));
    assert_eq!(c.recv()["id"], 3, "shutdown answered");
    c.send(&json!({ "jsonrpc": "2.0", "method": "exit" }));
    let status = c.child.wait().expect("server ends");
    assert!(status.success(), "{status}");
}

#[test]
fn an_error_in_an_imported_file_shows_on_that_file() {
    let dir = folder("two");
    std::fs::write(
        dir.join("half.ts"),
        "export function half(n: i64): i64 {\n  return n / 2;\n}\n",
    )
    .expect("written");
    let main = format!("file://{}/main.ts", dir.display());
    let half = format!("file://{}/half.ts", dir.display());
    let mut c = Client::start();
    c.send(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }));
    c.recv();
    c.send(&json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
        "textDocument": { "uri": main, "languageId": "typescript", "version": 1,
            "text": "import { half } from \"./half.ts\";\nexport function run(n: i64): i64 {\n  return half(n);\n}\n" }
    }}));
    let d = c.diagnostics_for(&half);
    assert_eq!(d[0]["code"], "int-division", "{d:?}");
    assert_eq!(
        d[0]["range"]["start"],
        json!({ "line": 1, "character": 9 }),
        "{d:?}"
    );
    c.send(
        &json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
            "textDocument": { "uri": half, "languageId": "typescript", "version": 1,
                "text": "export function half(n: i64): i64 {\n  return idiv(n, 2);\n}\n" }
        }}),
    );
    assert!(c.diagnostics_for(&half).is_empty(), "fixed in the editor");
    c.send(&json!({ "jsonrpc": "2.0", "id": 2, "method": "shutdown" }));
    c.recv();
    c.send(&json!({ "jsonrpc": "2.0", "method": "exit" }));
    assert!(c.child.wait().expect("server ends").success(), "clean exit");
}

#[test]
fn each_error_shows_on_its_file_and_its_fix_at_its_place() {
    let dir = folder("many");
    std::fs::write(
        dir.join("half.ts"),
        "export function half(n: i64): i64 {\n  return n / 2;\n}\n",
    )
    .expect("written");
    let main = format!("file://{}/main.ts", dir.display());
    let half = format!("file://{}/half.ts", dir.display());
    let mut c = Client::start();
    c.send(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }));
    c.recv();
    c.send(&json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
        "textDocument": { "uri": main, "languageId": "typescript", "version": 1,
            "text": "import { half } from \"./half.ts\";\nexport function run(n: i64): i64 {\n  const a = decimal(\"1\").add(0.3);\n  const b = decimal(\"2\").add(0.5);\n  return half(n);\n}\n" }
    }}));
    let in_half = c.diagnostics_for(&half);
    assert_eq!(in_half.len(), 1, "{in_half:?}");
    let d = c.diagnostics_for(&main);
    assert_eq!(d.len(), 2, "{d:?}");
    c.send(
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/codeAction", "params": {
            "textDocument": { "uri": main },
            "range": d[1]["range"],
            "context": { "diagnostics": [d[1]] },
        }}),
    );
    let a = c.recv();
    assert_eq!(a["result"].as_array().map(Vec::len), Some(1), "{a}");
    assert_eq!(
        a["result"][0]["edit"]["changes"][&main][0]["newText"], "decimal(\"0.5\")",
        "{a}"
    );
    c.send(&json!({ "jsonrpc": "2.0", "id": 3, "method": "shutdown" }));
    c.recv();
    c.send(&json!({ "jsonrpc": "2.0", "method": "exit" }));
    assert!(c.child.wait().expect("server ends").success(), "clean exit");
}

fn world_diagnostics(world: &str, dir: &std::path::Path) -> (Vec<Value>, Vec<Value>) {
    let uri = format!("file://{}/main.ts", dir.display());
    let mut c = Client::start();
    c.send(
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "initializationOptions": { "world": world }
        }}),
    );
    let init = c.recv();
    assert_eq!(init["id"], 1, "{init}");
    c.send(&json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
        "textDocument": { "uri": uri, "languageId": "typescript", "version": 1,
            "text": "declare function nope(): i64;\nexport function run(): i64 {\n  return nope();\n}\n" }
    }}));
    let mut shown = vec![];
    let d = loop {
        let m = c.recv();
        if m["method"] == "window/showMessage" {
            shown.push(m["params"].clone());
        }
        if m["method"] == "textDocument/publishDiagnostics" && m["params"]["uri"] == uri {
            break m["params"]["diagnostics"]
                .as_array()
                .cloned()
                .unwrap_or_default();
        }
    };
    c.send(&json!({ "jsonrpc": "2.0", "id": 2, "method": "shutdown" }));
    c.recv();
    c.send(&json!({ "jsonrpc": "2.0", "method": "exit" }));
    assert!(c.child.wait().expect("server ends").success(), "clean exit");
    (shown, d)
}

#[test]
fn a_world_that_does_not_load_is_reported() {
    let dir = folder("world");
    let good = dir.join("app.wit");
    std::fs::write(&good, "world app { export run: func() -> s64; }").expect("written");
    let bad = dir.join("broken.wit");
    std::fs::write(&bad, "world app { this is not wit").expect("written");
    let (shown, d) = world_diagnostics(&good.to_string_lossy(), &dir);
    assert!(shown.is_empty(), "{shown:?}");
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0]["code"], "host-from-world", "{d:?}");
    for w in [bad, dir.join("missing.wit")] {
        let (shown, d) = world_diagnostics(&w.to_string_lossy(), &dir);
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert_eq!(shown[0]["type"], 1, "{shown:?}");
        assert_eq!(d.len(), 1, "{d:?}");
        let msg = d[0]["message"].as_str().unwrap_or_default();
        assert!(msg.contains("does not load"), "{d:?}");
        assert!(msg.contains(&*w.to_string_lossy()), "{d:?}");
        assert_eq!(shown[0]["message"], d[0]["message"], "{shown:?}");
    }
}

#[test]
fn a_message_over_the_size_limit_ends_the_server() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tsw"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("tsw lsp starts");
    let mut input = child.stdin.take().expect("stdin");
    input
        .write_all(b"Content-Length: 1099511627776\r\n\r\n")
        .expect("sent");
    input.flush().expect("flushed");
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().expect("waits") {
            break s;
        }
        if start.elapsed() > Duration::from_secs(10) {
            let _ = child.kill();
            panic!("the server is still reading");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    drop(input);
    let mut err = String::new();
    child
        .stderr
        .take()
        .expect("stderr")
        .read_to_string(&mut err)
        .expect("read");
    assert_eq!(status.code(), Some(2), "{err}");
    assert!(err.contains("byte limit"), "{err}");
}
