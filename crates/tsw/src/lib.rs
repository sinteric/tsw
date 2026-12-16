use std::collections::HashMap;

use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{SourceType, Span};

use crate::cx::Cx;
use crate::types::Ty;

mod asyncs;
mod closures;
mod cx;
mod expr;
mod layout;
mod module;
mod program;
mod runtime;
mod stmt;
mod strings;
mod syntax;
mod text;
mod types;

#[derive(Debug)]
pub struct CompileError {
    pub msg: String,
    pub line: usize,
    pub col: usize,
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

pub fn compile(src: &str) -> Result<Output, CompileError> {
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
        });
    }
    let sem = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .build(&ret.program);
    if let Some(d) = sem.diagnostics.first() {
        return Err(CompileError {
            msg: format!("semantic: {}", d.message),
            line: 0,
            col: 0,
        });
    }
    let parse_us = t0.elapsed().as_secs_f64() * 1e6;
    let t1 = std::time::Instant::now();
    let mut cx = Cx {
        src,
        structs: vec![],
        unions: vec![],
        aliases: HashMap::new(),
        fns: HashMap::new(),
        types: vec![],
        strings: HashMap::new(),
        data: vec![0u8; 16],
        code: vec![],
        locals: vec![],
        n_params: 0,
        scopes: vec![],
        labels: vec![],
        ret: Ty::Void,
        resources: vec![],
        imports: vec![],
        host_fns: HashMap::new(),
        fb: 0,
        keep_idx: None,
        arr_tids: vec![],
        stage_scope: vec![],
        classes: vec![],
        cur_class: None,
        in_ctor: false,
        await_span: None,
        asy: None,
        guarded: false,
        var_types: HashMap::new(),
        uses_ftos: false,
        float_lits: vec![],
        lam_defs: vec![],
        lam_stack: vec![],
        lam_active: vec![],
    };
    let wasm = cx.program(&ret.program).map_err(|mut e| {
        if e.line == 0 && e.col > 0 {
            let (l, c) = line_col(Span::new(e.col as u32 - 1, e.col as u32));
            e.line = l;
            e.col = c;
        }
        e
    })?;
    let check_emit_us = t1.elapsed().as_secs_f64() * 1e6;
    let t2 = std::time::Instant::now();
    wasmparser::Validator::new()
        .validate_all(&wasm)
        .map_err(|e| CompileError {
            msg: format!("internal: invalid wasm: {e}"),
            line: 0,
            col: 0,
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
    })
}
