use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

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
