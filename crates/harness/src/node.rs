use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value as Json, json};

use crate::{Outcome, Value};

const ORACLE: &str = include_str!("oracle.mjs");

pub struct Node {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Outcome(Outcome),
    Rejected(String),
    Slow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub answer: Answer,
    pub later: Vec<Answer>,
    pub said: Vec<String>,
}

impl Node {
    pub fn start() -> Result<Node, String> {
        let bin = std::env::var("TSW_NODE").unwrap_or_else(|_| "node".to_owned());
        let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("node_modules");
        let mut child = Command::new(&bin)
            .args(["--input-type=module", "-e", ORACLE])
            .env("TSW_TEMPORAL", modules.join("temporal-polyfill/global.js"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("could not start `{bin}`: {e}"))?;
        let input = child.stdin.take().ok_or("node has no stdin")?;
        let output = BufReader::new(child.stdout.take().ok_or("node has no stdout")?);
        Ok(Node {
            child,
            input,
            output,
        })
    }

    pub fn run(
        &mut self,
        js: &str,
        calls: &[(&str, &[Value], bool)],
    ) -> Result<Vec<Reply>, String> {
        let calls: Vec<Json> = calls
            .iter()
            .map(|(f, args, waits)| {
                let args: Vec<Json> = args.iter().map(arg).collect();
                json!({ "f": f, "args": args, "waits": waits })
            })
            .collect();
        let req = json!({ "js": js, "calls": calls });
        writeln!(self.input, "{req}").map_err(|e| format!("node stdin: {e}"))?;
        self.input.flush().map_err(|e| format!("node stdin: {e}"))?;
        let mut line = String::new();
        self.output
            .read_line(&mut line)
            .map_err(|e| format!("node stdout: {e}"))?;
        if line.is_empty() {
            return Err("node exited".into());
        }
        let reply: Json =
            serde_json::from_str(&line).map_err(|e| format!("node reply: {e}: {line}"))?;
        if let Some(m) = reply.get("load") {
            return Err(format!(
                "the printed JS did not load: {}",
                m.as_str().unwrap_or("")
            ));
        }
        let results = reply
            .get("results")
            .and_then(Json::as_array)
            .ok_or("node reply has no results")?;
        results.iter().map(to_reply).collect()
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn arg(v: &Value) -> Json {
    match v {
        Value::I64(x) => json!({ "t": "i", "v": x.to_string() }),
        Value::F64(b) => json!({ "t": "f", "v": format!("{b:x}") }),
        Value::Bool(b) => json!({ "t": "b", "v": b }),
        Value::Str(s) => json!({ "t": "s", "v": s }),
        Value::Void => json!({ "t": "v" }),
    }
}

fn to_reply(r: &Json) -> Result<Reply, String> {
    let later = match r.get("later").and_then(Json::as_array) {
        Some(xs) => xs.iter().map(answer).collect::<Result<_, _>>()?,
        None => vec![],
    };
    let said = r.get("said").and_then(Json::as_array);
    let said = said.map_or(&[][..], Vec::as_slice).iter();
    Ok(Reply {
        answer: answer(r)?,
        later,
        said: said.filter_map(Json::as_str).map(str::to_owned).collect(),
    })
}

fn answer(r: &Json) -> Result<Answer, String> {
    let t = r
        .get("t")
        .and_then(Json::as_str)
        .ok_or("result without a tag")?;
    let text = |k: &str| r.get(k).and_then(Json::as_str).unwrap_or("").to_owned();
    Ok(match t {
        "i" => Answer::Outcome(Outcome::Value(Value::I64(
            text("v")
                .parse()
                .map_err(|e| format!("bad i64 from node: {e}"))?,
        ))),
        "f" => Answer::Outcome(Outcome::Value(Value::F64(
            u64::from_str_radix(&text("v"), 16).map_err(|e| format!("bad f64 from node: {e}"))?,
        ))),
        "nan" => Answer::Outcome(Outcome::Value(Value::F64(f64::NAN.to_bits()))),
        "b" => Answer::Outcome(Outcome::Value(Value::Bool(
            r.get("v").and_then(Json::as_bool).unwrap_or(false),
        ))),
        "s" => Answer::Outcome(Outcome::Value(Value::Str(text("v")))),
        "v" => Answer::Outcome(Outcome::Value(Value::Void)),
        "trap" => Answer::Outcome(Outcome::Trap(text("m"))),
        "thrown" => Answer::Outcome(Outcome::Thrown(text("m"))),
        "slow" => Answer::Slow,
        _ => Answer::Rejected(text("m")),
    })
}
