use std::fmt;

use crate::js::{Export, Scalar, exports, to_js};
use crate::node::{Answer, Node, Reply};
use crate::wasm::{CallError, Mode, Program, Runner};
use crate::{Outcome, Value};

const INTS: [i64; 12] = [0, 1, 2, 3, 5, 7, 10, -1, -4, 13, 100, 41];
const FLOATS: [f64; 8] = [0.0, 1.5, -2.25, 10.0, 0.1, -0.0, 1e300, 3.0];
const STRS: [&str; 8] = [
    "",
    "a",
    "Hello, World",
    "가나 abc",
    "  Mixed Case  ",
    "\u{df}\u{1c5} \u{3a3}x",
    "\u{1f600}x",
    "a,b,,c",
];
const SETS: usize = 4;

pub struct Checker {
    runner: Runner,
    node: Node,
    skips_slow: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub calls: usize,
    pub traps: usize,
    pub thrown: usize,
    pub out_of_fuel: usize,
    pub slow: usize,
}

#[derive(Debug)]
pub struct Mismatch {
    pub what: String,
    pub src: String,
    pub js: String,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.what)?;
        writeln!(f, "--- source ---\n{}", self.src)?;
        write!(f, "--- printed JS ---\n{}", self.js)
    }
}

impl std::error::Error for Mismatch {}

struct Call<'a> {
    export: &'a Export,
    args: Vec<Value>,
    mode: Mode,
    wasm: Outcome,
    later: Vec<Outcome>,
    said: Vec<String>,
}

fn arg_sets(ex: &Export) -> Vec<Vec<Value>> {
    let n = if ex.params.is_empty() { 1 } else { SETS };
    (0..n)
        .map(|j| {
            ex.params
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let at = j * (i + 3) + i * 5;
                    match p {
                        Scalar::I64 => Value::I64(INTS[at % INTS.len()]),
                        Scalar::F64 => Value::F64(FLOATS[at % FLOATS.len()].to_bits()),
                        Scalar::Bool => Value::Bool((i + j) % 2 == 0),
                        Scalar::Str => Value::Str(STRS[at % STRS.len()].to_owned()),
                        Scalar::Void => Value::Void,
                    }
                })
                .collect()
        })
        .collect()
}

fn describe(args: &[Value]) -> String {
    args.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn run_wasm<'e>(
    prog: &mut Program,
    exports: &'e [Export],
    args_for: &dyn Fn(&Export) -> Vec<Vec<Value>>,
    report: &mut Report,
) -> Result<Vec<Call<'e>>, String> {
    let mut calls = Vec::new();
    for ex in exports {
        let modes: &[Mode] = if ex.is_async {
            &[Mode::Ready, Mode::Suspend]
        } else {
            &[Mode::Ready]
        };
        for args in args_for(ex) {
            for &mode in modes {
                match prog.call(ex, &args, mode) {
                    Ok(wasm) => calls.push(Call {
                        export: ex,
                        args: args.clone(),
                        mode,
                        wasm,
                        later: prog.take_later(),
                        said: prog.take_said(),
                    }),
                    Err(CallError::OutOfFuel) => report.out_of_fuel += 1,
                    Err(CallError::Harness(m)) => {
                        return Err(format!("{}({}) {mode:?}: {m}", ex.name, describe(&args)));
                    }
                }
            }
        }
    }
    Ok(calls)
}

impl Checker {
    pub fn new() -> Result<Checker, String> {
        Ok(Checker {
            runner: Runner::new()?,
            node: Node::start()?,
            skips_slow: false,
        })
    }

    #[must_use]
    pub fn skipping_slow(self) -> Checker {
        Checker {
            skips_slow: true,
            ..self
        }
    }

    pub fn check(&mut self, src: &str) -> Result<Report, Box<Mismatch>> {
        self.check_with(src, &arg_sets)
    }

    pub fn check_with(
        &mut self,
        src: &str,
        args_for: &dyn Fn(&Export) -> Vec<Vec<Value>>,
    ) -> Result<Report, Box<Mismatch>> {
        let fail = |what: String, js: &str| {
            Box::new(Mismatch {
                what,
                src: src.to_owned(),
                js: js.to_owned(),
            })
        };
        let out = tsw::compile_with(src, &crate::options())
            .map_err(|e| fail(format!("compile error: {e}"), ""))?;
        let js = to_js(src, &out.numbers, &out.widened)
            .map_err(|e| fail(format!("printer: {e}"), ""))?;
        self.compare(out, js, args_for, &fail)
    }

    pub fn check_files(&mut self, files: &[(&str, &str)]) -> Result<Report, Box<Mismatch>> {
        let shown = shown_files(files);
        let fail = |what: String, js: &str| {
            Box::new(Mismatch {
                what,
                src: shown.clone(),
                js: js.to_owned(),
            })
        };
        let read = |p: &str| {
            files
                .iter()
                .find(|(n, _)| *n == p)
                .map(|(_, s)| (*s).to_owned())
        };
        let entry = files.first().map_or("main.ts", |(n, _)| n);
        let out = tsw::compile_files_with(entry, &read, &crate::options())
            .map_err(|e| fail(format!("compile error: {e}"), ""))?;
        let mut code = String::new();
        for m in &out.modules {
            let src = read(&m.path).unwrap_or_default();
            let js = to_js(&src, &m.numbers, &m.widened)
                .map_err(|e| fail(format!("printer: {}: {e}", m.path), ""))?;
            code.push_str(&js);
        }
        self.compare(out, code, &arg_sets, &fail)
    }

    fn compare(
        &mut self,
        out: tsw::Output,
        js: String,
        args_for: &dyn Fn(&Export) -> Vec<Vec<Value>>,
        fail: &dyn Fn(String, &str) -> Box<Mismatch>,
    ) -> Result<Report, Box<Mismatch>> {
        let mut prog = self
            .runner
            .load_with(&out.wasm, &out.interface)
            .map_err(|e| fail(e, &js))?;
        let mut report = Report::default();
        let exports = exports(&out.interface);
        let calls =
            run_wasm(&mut prog, &exports, args_for, &mut report).map_err(|e| fail(e, &js))?;
        let req: Vec<(&str, &[Value])> = calls
            .iter()
            .map(|c| (c.export.name.as_str(), c.args.as_slice()))
            .collect();
        let answers = self
            .node
            .run(&js, &req)
            .map_err(|e| fail(format!("node: {e}"), &js))?;
        for (c, r) in calls.iter().zip(&answers) {
            if self.skips_slow && r.answer == Answer::Slow {
                report.slow += 1;
                continue;
            }
            if let Some(what) = differ(c, r) {
                return Err(fail(what, &js));
            }
            report.calls += 1 + c.later.len();
            match c.wasm {
                Outcome::Trap(_) => report.traps += 1,
                Outcome::Thrown(_) => report.thrown += 1,
                Outcome::Value(_) => {}
            }
        }
        Ok(report)
    }
}

fn same_text(node: &str, wasm: &str) -> bool {
    match node.strip_suffix('\0') {
        Some(start) => wasm.starts_with(start),
        None => node == wasm,
    }
}

fn same(a: &Answer, w: &Outcome) -> bool {
    match (a, w) {
        (Answer::Outcome(Outcome::Value(Value::Str(n))), Outcome::Value(Value::Str(w)))
        | (Answer::Outcome(Outcome::Thrown(n)), Outcome::Thrown(w)) => same_text(n, w),
        (Answer::Outcome(Outcome::Value(n)), Outcome::Value(w)) => n.same(w),
        (Answer::Outcome(Outcome::Trap(_)), Outcome::Trap(_)) => true,
        _ => false,
    }
}

fn shown(a: &Answer) -> String {
    match a {
        Answer::Outcome(o) => o.to_string(),
        Answer::Rejected(m) => format!("rejected by the oracle: {m}"),
        Answer::Slow => "no answer in time".to_owned(),
    }
}

fn differ(c: &Call<'_>, r: &Reply) -> Option<String> {
    let at = format!("{}({}) {:?}", c.export.name, describe(&c.args), c.mode);
    if !same(&r.answer, &c.wasm) {
        return Some(format!(
            "{at}: wasm gave {}, node gave {}",
            c.wasm,
            shown(&r.answer)
        ));
    }
    if c.said != r.said {
        return Some(format!(
            "{at}: wasm wrote {:?} to the console, node wrote {:?}",
            c.said, r.said
        ));
    }
    if c.later.len() != r.later.len() {
        return Some(format!(
            "{at}: wasm ran {} kept function(s), node ran {}",
            c.later.len(),
            r.later.len()
        ));
    }
    for (k, (w, a)) in c.later.iter().zip(&r.later).enumerate() {
        if !same(a, w) {
            return Some(format!(
                "{at}, kept function {k}: wasm gave {w}, node gave {}",
                shown(a)
            ));
        }
    }
    None
}

fn shown_files(files: &[(&str, &str)]) -> String {
    files
        .iter()
        .map(|(n, s)| format!("// file: {n}\n{s}"))
        .collect::<Vec<_>>()
        .join("\n")
}
