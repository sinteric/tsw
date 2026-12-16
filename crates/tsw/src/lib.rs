use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{SourceType, Span};

use crate::cx::Cx;

mod asyncs;
mod casedata;
mod casemap;
mod closures;
mod consts;
mod cx;
mod expr;
mod generics;
mod handlers;
mod layout;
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
mod types;

#[derive(Debug)]
pub struct CompileError {
    pub msg: String,
    pub line: usize,
    pub col: usize,
    pub fix: Option<Fix>,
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
        write!(f, "{}:{}: {}", self.line, self.col, self.msg)
    }
}

pub struct Output {
    pub wasm: Vec<u8>,
    pub parse_us: f64,
    pub check_emit_us: f64,
    pub validate_us: f64,
    pub float_literals: Vec<u32>,
}

pub(crate) type R<T> = Result<T, CompileError>;

const MAX_PAGES: u32 = 65536;

pub struct Options {
    pub max_memory_pages: u32,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            max_memory_pages: 4096,
        }
    }
}

pub fn compile(src: &str) -> Result<Output, CompileError> {
    compile_with(src, &Options::default())
}

pub fn compile_with(src: &str, opts: &Options) -> Result<Output, CompileError> {
    if !(1..=MAX_PAGES).contains(&opts.max_memory_pages) {
        return Err(CompileError {
            msg: format!(
                "options: max_memory_pages is 1 to {MAX_PAGES} pages of 64 KiB, not {}",
                opts.max_memory_pages
            ),
            line: 0,
            col: 0,
            fix: None,
        });
    }
    let t0 = std::time::Instant::now();
    let alloc = Allocator::default();
    let ret = Parser::new(&alloc, src, SourceType::ts()).parse();
    let line_col = |span: Span| {
        let pre = &src[..span.start as usize];
        let line = pre.matches('\n').count() + 1;
        let col = pre.len() - pre.rfind('\n').map(|p| p + 1).unwrap_or(0) + 1;
        (line, col)
    };
    if let Some(d) = ret.diagnostics.first() {
        let span = d
            .labels
            .first()
            .map(|l| Span::new(l.offset() as u32, (l.offset() + l.len()) as u32));
        let (line, col) = span.map(line_col).unwrap_or((0, 0));
        return Err(CompileError {
            msg: format!("syntax: {}", d.message),
            line,
            col,
            fix: None,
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
        });
    }
    let parse_us = t0.elapsed().as_secs_f64() * 1e6;
    let t1 = std::time::Instant::now();
    let at = |mut e: CompileError| {
        if e.line == 0 && e.col > 0 {
            let (l, c) = line_col(Span::new(e.col as u32 - 1, e.col as u32));
            e.line = l;
            e.col = c;
        }
        if let Some(f) = &mut e.fix {
            let (l, c) = line_col(Span::new(f.start as u32, f.end as u32));
            f.line = l;
            f.col = c;
        }
        e
    };
    let mut cx = Cx::new(src, handlers::free_names(&sem.semantic));
    cx.max_pages = opts.max_memory_pages;
    let mut wasm = cx.program(&ret.program, vec![]).map_err(at)?;
    if !cx.late.is_empty() {
        let late = std::mem::take(&mut cx.late);
        cx = Cx::new(src, handlers::free_names(&sem.semantic));
        cx.max_pages = opts.max_memory_pages;
        wasm = cx.program(&ret.program, late).map_err(at)?;
        if !cx.late.is_empty() {
            return Err(CompileError {
                msg: "internal: host imports changed between passes".into(),
                line: 0,
                col: 0,
                fix: None,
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
        })?;
    let validate_us = t2.elapsed().as_secs_f64() * 1e6;
    let mut float_literals = std::mem::take(&mut cx.float_lits);
    float_literals.sort_unstable();
    float_literals.dedup();
    Ok(Output {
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
    })
}
