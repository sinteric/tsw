use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{SourceType, Span};

use crate::cx::Cx;

mod abi;
mod asyncs;
mod casedata;
mod casemap;
mod chains;
mod closures;
mod consts;
mod cx;
mod expr;
mod generics;
mod handlers;
mod layout;
mod limits;
mod module;
mod program;
mod readonly;
mod runtime;
mod sort;
mod stmt;
mod strings;
mod strops;
mod syntax;
mod text;
mod typepass;
mod types;

pub use abi::{Interface, Item, Wit};

pub const RUNTIME_HELPERS: usize = layout::N_HELPERS as usize;

#[derive(Debug)]
pub struct CompileError {
    pub msg: String,
    pub line: usize,
    pub col: usize,
    pub fix: Option<Fix>,
    pub rule: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub col: usize,
    pub text: String,
}

impl Fix {
    pub fn apply(&self, src: &str) -> String {
        format!("{}{}{}", &src[..self.start], self.text, &src[self.end..])
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.col, self.msg)?;
        match self.rule {
            Some(r) => write!(f, " [{r}]"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for CompileError {}

pub struct Output {
    pub wasm: Vec<u8>,
    pub parse_us: f64,
    pub check_emit_us: f64,
    pub validate_us: f64,
    pub float_literals: Vec<u32>,
    pub interface: Interface,
}

pub(crate) type R<T> = Result<T, CompileError>;

pub fn compile(src: &str) -> Result<Output, CompileError> {
    let peak = limits::check(src).map_err(|e| locate(src, e))?;
    if peak <= limits::INLINE_OPEN && src.len() <= limits::INLINE_BYTES {
        return compile_here(src);
    }
    std::thread::scope(|s| {
        for bytes in limits::STACK_BYTES {
            let spawned = std::thread::Builder::new()
                .name("tsw-compile".into())
                .stack_size(bytes)
                .spawn_scoped(s, || compile_here(src));
            if let Ok(h) = spawned {
                return h.join().unwrap_or_else(|p| std::panic::resume_unwind(p));
            }
        }
        compile_here(src)
    })
}

fn line_col(src: &str, span: Span) -> (usize, usize) {
    let pre = &src[..span.start as usize];
    let line = pre.matches('\n').count() + 1;
    let col = pre.len() - pre.rfind('\n').map_or(0, |p| p + 1) + 1;
    (line, col)
}

fn locate(src: &str, mut e: CompileError) -> CompileError {
    if e.line == 0 && e.col > 0 {
        let (l, c) = line_col(src, Span::new(e.col as u32 - 1, e.col as u32));
        e.line = l;
        e.col = c;
    }
    if let Some(f) = &mut e.fix {
        let (l, c) = line_col(src, Span::new(f.start as u32, f.end as u32));
        f.line = l;
        f.col = c;
    }
    e
}

fn compile_here(src: &str) -> Result<Output, CompileError> {
    let t0 = std::time::Instant::now();
    let at = |e| locate(src, e);
    let alloc = Allocator::default();
    let ret = Parser::new(&alloc, src, SourceType::ts()).parse();
    if let Some(d) = ret.diagnostics.first() {
        let span = d
            .labels
            .first()
            .map(|l| Span::new(l.offset(), l.offset() + l.len()));
        let (line, col) = span.map_or((0, 0), |s| line_col(src, s));
        return Err(CompileError {
            msg: format!("syntax: {}", d.message),
            line,
            col,
            fix: None,
            rule: None,
        });
    }
    let sem = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .with_build_nodes(true)
        .build(&ret.program);
    if let Some(d) = sem.diagnostics.first() {
        return Err(CompileError {
            msg: format!("semantic: {}", d.message),
            line: 0,
            col: 0,
            fix: None,
            rule: None,
        });
    }
    let parse_us = t0.elapsed().as_secs_f64() * 1e6;
    let t1 = std::time::Instant::now();
    let mut cx = Cx::new(src, handlers::free_names(&sem.semantic));
    let mut wasm = cx.program(&ret.program, vec![]).map_err(at)?;
    if !cx.late.is_empty() {
        let late = std::mem::take(&mut cx.late);
        cx = Cx::new(src, handlers::free_names(&sem.semantic));
        wasm = cx.program(&ret.program, late).map_err(at)?;
        if !cx.late.is_empty() {
            return Err(CompileError {
                msg: "internal: host imports changed between passes".into(),
                line: 0,
                col: 0,
                fix: None,
                rule: None,
            });
        }
    }
    let check_emit_us = t1.elapsed().as_secs_f64() * 1e6;
    let t2 = std::time::Instant::now();
    wasmparser::Validator::new()
        .validate_all(&wasm)
        .map_err(|e| CompileError {
            msg: format!("internal: invalid wasm: {e}"),
            line: 0,
            col: 0,
            fix: None,
            rule: None,
        })?;
    let validate_us = t2.elapsed().as_secs_f64() * 1e6;
    let mut float_literals = std::mem::take(&mut cx.float_lits);
    float_literals.sort_unstable();
    float_literals.dedup();
    let interface = cx.interface();
    Ok(Output {
        interface,
        float_literals,
        wasm,
        parse_us,
        check_emit_us,
        validate_us,
    })
}

pub(crate) fn err<T>(span: Span, msg: impl Into<String>) -> R<T> {
    Err(CompileError {
        msg: msg.into(),
        line: 0,
        col: span.start as usize + 1,
        fix: None,
        rule: None,
    })
}

pub(crate) fn err_fix<T>(span: Span, msg: impl Into<String>, fix: Option<(Span, String)>) -> R<T> {
    Err(CompileError {
        msg: msg.into(),
        line: 0,
        col: span.start as usize + 1,
        fix: fix.map(|(at, text)| Fix {
            start: at.start as usize,
            end: at.end as usize,
            line: 0,
            col: 0,
            text,
        }),
        rule: None,
    })
}

pub(crate) fn err_rule<T>(span: Span, rule: &'static str, msg: impl Into<String>) -> R<T> {
    Err(CompileError {
        msg: msg.into(),
        line: 0,
        col: span.start as usize + 1,
        fix: None,
        rule: Some(rule),
    })
}
