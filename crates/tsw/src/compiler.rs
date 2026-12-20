use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{SourceType, Span};

use crate::cx::Cx;
use crate::sites::TrapSite;
use crate::wit::{Interface, Wit};
use crate::world::World;
use crate::{files, handlers, iface, layout, leaves, limits, sitetable, version, worldcheck};

pub const RUNTIME_HELPERS: usize = layout::N_HELPERS as usize;

#[derive(Debug, Default)]
pub struct CompileError {
    pub msg: String,
    pub file: Option<String>,
    pub line: usize,
    pub col: usize,
    pub fix: Option<Box<Fix>>,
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
    pub fn apply(&self, src: &str) -> Option<String> {
        let head = src.get(..self.start)?;
        let tail = src.get(self.end..)?;
        (self.start <= self.end).then(|| format!("{head}{}{tail}", self.text))
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(p) = &self.file {
            write!(f, "{p}:")?;
        }
        write!(f, "{}:{}: {}", self.line, self.col, self.msg)?;
        match self.rule {
            Some(r) => write!(f, " [{r}]"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for CompileError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberAt {
    pub start: u32,
    pub end: u32,
    pub wit: Wit,
}

pub struct Output {
    pub wasm: Vec<u8>,
    pub numbers: Vec<NumberAt>,
    pub interface: Interface,
    pub modules: Vec<Module>,
    pub sites: Vec<TrapSite>,
}

pub struct Module {
    pub path: String,
    pub numbers: Vec<NumberAt>,
}

pub(crate) type R<T> = Result<T, CompileError>;

#[derive(Clone, Copy, Debug, Default)]
pub struct Options<'w> {
    pub world: Option<&'w World>,
    pub call_stack: bool,
}

pub fn compile(src: &str) -> Result<Output, CompileError> {
    compile_with(src, &Options::default())
}

pub fn compile_for(src: &str, world: &World) -> Result<Output, CompileError> {
    compile_with(
        src,
        &Options {
            world: Some(world),
            ..Options::default()
        },
    )
}

pub fn compile_with(src: &str, opts: &Options<'_>) -> Result<Output, CompileError> {
    let pre = Prelude::of(opts);
    let text = format!("{}{src}", pre.text);
    let mut out =
        compile_text(&text, pre.text.len(), pre.text.len(), opts).map_err(|e| pre.error(e))?;
    pre.shift(&mut out);
    Ok(with_sites(out))
}

struct Prelude {
    text: String,
    lines: usize,
}

impl Prelude {
    fn of(opts: &Options<'_>) -> Prelude {
        let text = opts.world.map_or_else(String::new, World::prelude);
        let lines = text.matches('\n').count();
        Prelude { text, lines }
    }

    fn error(&self, mut e: CompileError) -> CompileError {
        if e.line == 0 {
            return e;
        }
        if e.line <= self.lines {
            return in_prelude(e);
        }
        e.line -= self.lines;
        let bytes = self.text.len();
        e.fix = e.fix.and_then(|mut f| {
            if f.start < bytes {
                return None;
            }
            f.start -= bytes;
            f.end -= bytes;
            f.line -= self.lines;
            Some(f)
        });
        e
    }

    fn shift(&self, out: &mut Output) {
        let bytes = self.text.len();
        for n in &mut out.numbers {
            n.start -= bytes as u32;
            n.end -= bytes as u32;
        }
        for m in &mut out.modules {
            m.numbers.clone_from(&out.numbers);
        }
        for s in &mut out.sites {
            s.start -= bytes;
            s.end -= bytes;
            s.line -= self.lines;
            s.end_line -= self.lines;
        }
    }
}

pub(crate) fn in_prelude(e: CompileError) -> CompileError {
    CompileError {
        msg: format!("in the world's declarations: {}", e.msg),
        file: None,
        line: 0,
        col: 0,
        fix: None,
        rule: e.rule,
    }
}

fn with_sites(mut out: Output) -> Output {
    sitetable::append_section(&mut out.wasm, &out.sites);
    iface::append_section(&mut out.wasm, &out.interface);
    version::append_section(&mut out.wasm);
    out
}

pub fn compile_files(
    entry: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Result<Output, CompileError> {
    compile_files_with(entry, read, &Options::default())
}

pub fn compile_files_for(
    entry: &str,
    read: &dyn Fn(&str) -> Option<String>,
    world: &World,
) -> Result<Output, CompileError> {
    compile_files_with(
        entry,
        read,
        &Options {
            world: Some(world),
            ..Options::default()
        },
    )
}

pub fn compile_files_with(
    entry: &str,
    read: &dyn Fn(&str) -> Option<String>,
    opts: &Options<'_>,
) -> Result<Output, CompileError> {
    let pre = Prelude::of(opts);
    let b = files::bundle(entry, read, &pre.text)?;
    let from = b.units.last().map_or(0, |u| u.start);
    let mut out = compile_text(&b.text, pre.text.len(), from, opts).map_err(|e| b.relocate(e))?;
    let mut modules: Vec<Module> = b
        .units
        .iter()
        .map(|u| Module {
            path: u.path.clone(),
            numbers: vec![],
        })
        .collect();
    for n in &out.numbers {
        let i = b
            .units
            .partition_point(|u| u.start <= n.start as usize)
            .saturating_sub(1);
        let base = b.units[i].start as u32;
        modules[i].numbers.push(NumberAt {
            start: n.start - base,
            end: n.end - base,
            wit: n.wit.clone(),
        });
    }
    out.numbers = modules.last().map_or_else(Vec::new, |m| m.numbers.clone());
    out.modules = modules;
    b.relocate_sites(&mut out.sites);
    Ok(with_sites(out))
}

fn compile_text(
    src: &str,
    prelude: usize,
    from: usize,
    opts: &Options<'_>,
) -> Result<Output, CompileError> {
    let peak = limits::check(src).map_err(|e| locate(src, e))?;
    let small = peak <= limits::INLINE_OPEN && src.len() <= limits::INLINE_BYTES;
    deep_stack(small, &|| compile_here(src, prelude, from, opts))
}

pub(crate) fn deep_stack<T: Send>(small: bool, work: &(dyn Fn() -> T + Sync)) -> T {
    if small {
        return work();
    }
    std::thread::scope(|s| {
        for bytes in limits::STACK_BYTES {
            let spawned = std::thread::Builder::new()
                .name("tsw-compile".into())
                .stack_size(bytes)
                .spawn_scoped(s, work);
            if let Ok(h) = spawned {
                return h.join().unwrap_or_else(|p| std::panic::resume_unwind(p));
            }
        }
        work()
    })
}

pub(crate) fn line_col(src: &str, span: Span) -> (usize, usize) {
    let pre = &src[..span.start as usize];
    let line = pre.matches('\n').count() + 1;
    let col = pre.len() - pre.rfind('\n').map_or(0, |p| p + 1) + 1;
    (line, col)
}

pub(crate) fn locate(src: &str, mut e: CompileError) -> CompileError {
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

fn error_at(src: &str, at: Option<Span>, msg: String, rule: Option<&'static str>) -> CompileError {
    let (line, col) = at.map_or((0, 0), |s| line_col(src, s));
    CompileError {
        msg,
        line,
        col,
        fix: None,
        rule,
        file: None,
    }
}

fn compile_here(
    src: &str,
    prelude: usize,
    from: usize,
    opts: &Options<'_>,
) -> Result<Output, CompileError> {
    let at = |e| locate(src, e);
    let alloc = Allocator::default();
    let ret = Parser::new(&alloc, src, SourceType::ts()).parse();
    if let Some(d) = ret.diagnostics.first() {
        let span = d
            .labels
            .first()
            .map(|l| Span::new(l.offset(), l.offset() + l.len()));
        let (msg, rule) = syntax_message(&d.message);
        return Err(error_at(src, span, msg, rule));
    }
    if let Some(w) = opts.world {
        worldcheck::hosts_fit(&ret.program, prelude as u32, w).map_err(at)?;
    }
    let sem = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .with_build_nodes(true)
        .build(&ret.program);
    if let Some(d) = sem.diagnostics.first() {
        let span = d
            .labels
            .first()
            .map(|l| Span::new(l.offset(), l.offset() + l.len()));
        return Err(error_at(
            src,
            span,
            format!("semantic: {}", d.message),
            None,
        ));
    }
    let sharing = leaves::share(&sem.semantic);
    let fresh = || {
        let mut cx = Cx::new(
            src,
            &alloc,
            handlers::free_names(&sem.semantic),
            sharing.clone(),
        );
        cx.entry_from = from as u32;
        cx.keep_call_stack(opts.call_stack);
        cx
    };
    let mut cx = fresh();
    let mut wasm = cx.program(&ret.program, vec![]).map_err(at)?;
    if !cx.late.is_empty() {
        let late = std::mem::take(&mut cx.late);
        cx = fresh();
        wasm = cx.program(&ret.program, late).map_err(at)?;
        if !cx.late.is_empty() {
            return Err(CompileError {
                msg: "internal: host imports changed between passes".into(),
                line: 0,
                col: 0,
                fix: None,
                rule: None,
                file: None,
            });
        }
    }
    wasmparser::Validator::new()
        .validate_all(&wasm)
        .map_err(|e| CompileError {
            msg: format!("internal: invalid wasm: {e}"),
            line: 0,
            col: 0,
            fix: None,
            rule: None,
            file: None,
        })?;
    let numbers: Vec<NumberAt> = std::mem::take(&mut cx.numbers)
        .into_iter()
        .map(|((start, end), n)| NumberAt {
            start,
            end,
            wit: n.wit(),
        })
        .collect();
    let interface = cx.interface();
    if let Some(w) = opts.world {
        worldcheck::check(&ret.program, from as u32, &interface, w).map_err(at)?;
    }
    let modules = vec![Module {
        path: String::new(),
        numbers: numbers.clone(),
    }];
    let sites = cx.sites.borrow().resolve(src);
    Ok(Output {
        sites,
        interface,
        modules,
        numbers,
        wasm,
    })
}

pub(crate) fn syntax_message(text: &str) -> (String, Option<&'static str>) {
    if text.starts_with("`await` is only allowed within async functions") {
        return (
            format!(
                "syntax: {text}: make this function `async` with a `Promise<...>` result, or hand an `async` arrow to a host function that takes a function returning `Promise`"
            ),
            Some("await-in-async"),
        );
    }
    (format!("syntax: {text}"), None)
}

pub(crate) fn err<T>(span: Span, msg: impl Into<String>) -> R<T> {
    Err(CompileError {
        msg: msg.into(),
        line: 0,
        col: span.start as usize + 1,
        fix: None,
        rule: None,
        file: None,
    })
}

pub(crate) fn err_fix<T>(span: Span, msg: impl Into<String>, fix: Option<(Span, String)>) -> R<T> {
    Err(CompileError {
        msg: msg.into(),
        line: 0,
        col: span.start as usize + 1,
        fix: fix.map(|(at, text)| {
            Box::new(Fix {
                start: at.start as usize,
                end: at.end as usize,
                line: 0,
                col: 0,
                text,
            })
        }),
        rule: None,
        file: None,
    })
}

pub(crate) fn err_rule_fix<T>(
    span: Span,
    rule: &'static str,
    msg: impl Into<String>,
    fix: Option<(Span, String)>,
) -> R<T> {
    err_fix(span, msg, fix).map_err(|mut e| {
        e.rule = Some(rule);
        e
    })
}

pub(crate) fn err_rule<T>(span: Span, rule: &'static str, msg: impl Into<String>) -> R<T> {
    Err(CompileError {
        msg: msg.into(),
        line: 0,
        col: span.start as usize + 1,
        fix: None,
        rule: Some(rule),
        file: None,
    })
}
