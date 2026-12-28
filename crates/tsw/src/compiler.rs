use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::Program;
use oxc_diagnostics::OxcDiagnostic;
use oxc_parser::Parser;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::{SourceType, Span};

use crate::files::{Spelling, Texts};
use crate::lower::Statics;
use crate::sites::TrapSite;
use crate::widenings::Turn;
use crate::wit::{Interface, Wit};
use crate::world::World;
use crate::worldcheck::Given;
use crate::write::{self, Written};
use crate::{
    check, files, iface, layout, leaves, library, limits, lower, sitetable, version, waits,
    worldcheck,
};

const MAX_ERRORS: usize = 100;

pub const RUNTIME_HELPERS: usize = layout::N_HELPERS as usize;

#[derive(Debug, Default)]
pub struct CompileError {
    pub msg: String,
    pub file: Option<String>,
    pub line: usize,
    pub col: usize,
    pub fix: Option<Box<Fix>>,
    pub rule: Option<&'static str>,
    pub more: Vec<CompileError>,
}

impl CompileError {
    pub fn all(&self) -> impl Iterator<Item = &CompileError> {
        std::iter::once(self).chain(&self.more)
    }

    fn first_of(mut all: Vec<CompileError>) -> CompileError {
        all.truncate(MAX_ERRORS);
        let mut all = all.into_iter();
        let first = all.next().unwrap_or_default();
        CompileError {
            more: all.collect(),
            ..first
        }
    }

    pub(crate) fn each(mut self, f: impl Fn(CompileError) -> CompileError) -> CompileError {
        let more = std::mem::take(&mut self.more);
        let first = f(self);
        CompileError {
            more: more.into_iter().map(f).collect(),
            ..first
        }
    }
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnAt {
    pub start: u32,
    pub end: u32,
    pub turn: Turn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextAt {
    pub start: u32,
    pub end: u32,
    pub call: String,
    pub param: String,
    pub path: Vec<String>,
    pub parts: Vec<String>,
}

pub struct Output {
    pub wasm: Vec<u8>,
    pub numbers: Vec<NumberAt>,
    pub turned: Vec<TurnAt>,
    pub texts: Vec<TextAt>,
    pub interface: Interface,
    pub modules: Vec<Module>,
    pub sites: Vec<TrapSite>,
}

pub struct Module {
    pub path: String,
    pub numbers: Vec<NumberAt>,
    pub turned: Vec<TurnAt>,
    pub texts: Vec<TextAt>,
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
    let mut out = compile_text(&text, &[pre.text.len(); 2], &Spelling::default(), opts)
        .map_err(|e| e.each(|e| pre.error(e)))?;
    pre.shift(&mut out);
    Ok(with_sites(out))
}

struct Prelude {
    text: String,
    lines: usize,
}

impl Prelude {
    fn of(opts: &Options<'_>) -> Prelude {
        let text = opts
            .world
            .map_or_else(String::new, |w| w.declared(|s| !check::GIVEN.contains(&s)));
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
        for w in &mut out.turned {
            w.start -= bytes as u32;
            w.end -= bytes as u32;
        }
        for t in &mut out.texts {
            t.start -= bytes as u32;
            t.end -= bytes as u32;
        }
        for m in &mut out.modules {
            m.numbers.clone_from(&out.numbers);
            m.turned.clone_from(&out.turned);
            m.texts.clone_from(&out.texts);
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
        rule: e.rule,
        ..CompileError::default()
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
    let b = files::bundle(entry, read, &pre.text, opts.world)?;
    let from = b.units.last().map_or(0, |u| u.start);
    let mut out = compile_text(&b.text, &[pre.text.len(), from], &b.spelling, opts)
        .map_err(|e| e.each(|e| b.relocate(e)))?;
    let mut modules: Vec<Module> = b
        .units
        .iter()
        .map(|u| Module {
            path: u.path.clone(),
            numbers: vec![],
            turned: vec![],
            texts: vec![],
        })
        .collect();
    let unit = |start: u32| {
        let i = b.units.partition_point(|u| u.start <= start as usize);
        let i = i.saturating_sub(1);
        (i, b.units[i].start as u32)
    };
    for n in &out.numbers {
        let (i, base) = unit(n.start);
        modules[i].numbers.push(NumberAt {
            start: n.start - base,
            end: n.end - base,
            wit: n.wit.clone(),
        });
    }
    for w in &out.turned {
        let (i, base) = unit(w.start);
        modules[i].turned.push(TurnAt {
            start: w.start - base,
            end: w.end - base,
            turn: w.turn.clone(),
        });
    }
    for t in &out.texts {
        let (i, base) = unit(t.start);
        modules[i].texts.push(TextAt {
            start: t.start - base,
            end: t.end - base,
            ..t.clone()
        });
    }
    out.numbers = modules.last().map_or_else(Vec::new, |m| m.numbers.clone());
    out.turned = modules.last().map_or_else(Vec::new, |m| m.turned.clone());
    out.texts = modules.last().map_or_else(Vec::new, |m| m.texts.clone());
    out.modules = modules;
    b.relocate_sites(&mut out.sites);
    Ok(with_sites(out))
}

fn compile_text(
    src: &str,
    &[prelude, from]: &[usize; 2],
    spelling: &Spelling,
    opts: &Options<'_>,
) -> Result<Output, CompileError> {
    let scanned = limits::check(src).map_err(|e| locate(src, e))?;
    let plain = scanned.without_comments(src);
    let small = scanned.peak <= limits::INLINE_OPEN && src.len() <= limits::INLINE_BYTES;
    let text = Text {
        whole: format!("{src}{}", library::used_by(&plain, scanned.patterns)),
        waits_for_all: library::waits_for_all(&plain),
        own: src.len(),
        prelude,
        from,
        spelling,
    };
    deep_stack(small, &|| compile_here(&text, opts))
}

struct Text<'n> {
    whole: String,
    waits_for_all: bool,
    own: usize,
    prelude: usize,
    from: usize,
    spelling: &'n Spelling,
}

impl Text<'_> {
    fn at(&self, e: CompileError) -> CompileError {
        let placed = e.line == 0 && e.col > 0;
        if placed && e.col > self.own {
            return CompileError {
                msg: format!("internal: in the library: {}", e.msg),
                rule: e.rule,
                ..CompileError::default()
            };
        }
        locate(&self.whole, e)
    }

    fn syntax_error(&self, d: &OxcDiagnostic) -> CompileError {
        let alloc = Allocator::default();
        let src = &self.whole[..self.own];
        let ret = Parser::new(&alloc, src, SourceType::ts().with_module(true)).parse();
        let d = ret.diagnostics.first().unwrap_or(d);
        let (msg, rule) = syntax_message(&d.message);
        error_at(src, first_label(d), msg, rule)
    }
}

fn first_label(d: &OxcDiagnostic) -> Option<Span> {
    let l = d.labels.first()?;
    Some(Span::new(l.offset(), l.offset() + l.len()))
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
    let end = src.len() as u32;
    let at = at.map(|s| Span::new(s.start.min(end), s.end.min(end)));
    let (line, col) = at.map_or((0, 0), |s| line_col(src, s));
    CompileError {
        msg,
        line,
        col,
        rule,
        ..CompileError::default()
    }
}

fn lowered<'a>(
    program: &mut Program<'a>,
    text: &Text<'_>,
    alloc: &'a Allocator,
) -> Result<(), CompileError> {
    let own = &text.whole[..text.own];
    if lower::needed(own) {
        let statics = as_written(text)?;
        lower::spelled(program, text.spelling, alloc);
        lower::lower(program, &statics, alloc).map_err(|e| text.at(e))?;
    } else {
        lower::spelled(program, text.spelling, alloc);
    }
    if own.contains("interface") {
        lower::as_records(program, alloc);
    }
    if own.contains("Array") {
        lower::as_lists(program, alloc);
    }
    if own.contains("constructor") {
        lower::as_fields(program, alloc);
    }
    if own.contains("Symbol") {
        lower::named_walks(program, alloc);
    }
    lower::as_arrows(program, alloc).map_err(|e| text.at(e))?;
    if lower::may_take(own) {
        lower::as_functions(program, alloc);
    }
    if own.contains(library::YIELD) {
        lower::one_by_one(program, alloc);
    }
    if text.waits_for_all {
        lower::as_waits(program, alloc);
    }
    Ok(())
}

fn compile_here(text: &Text<'_>, opts: &Options<'_>) -> Result<Output, CompileError> {
    let src = text.whole.as_str();
    let at = |e| text.at(e);
    let alloc = Allocator::default();
    let mut ret = Parser::new(&alloc, src, SourceType::ts().with_module(true)).parse();
    if let Some(d) = ret.diagnostics.first() {
        return Err(text.syntax_error(d));
    }
    if let Some(w) = opts.world {
        worldcheck::hosts_fit(&ret.program, text.prelude as u32, w).map_err(at)?;
    }
    lowered(&mut ret.program, text, &alloc)?;
    let sem = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .with_build_nodes(true)
        .build(&ret.program);
    semantics_fit(src, &sem.diagnostics)?;
    own_names(&sem.semantic, text.own as u32).map_err(at)?;
    let sharing = leaves::share(&sem.semantic);
    let input = check::Input {
        src,
        alloc: &alloc,
        scoping: sem.semantic.scoping(),
        sharing: &sharing,
        entry_from: text.from as u32,
        spelling: text.spelling,
        library_from: text.own as u32,
        world: opts.world,
    };
    let mut checked =
        check::check(&ret.program, &input).map_err(|all| CompileError::first_of(all).each(at))?;
    waits::as_statements(&mut checked.funcs);
    write::reach::drop_unused(&mut checked);
    let numbers: Vec<NumberAt> = checked
        .numbers
        .iter()
        .filter(|((_, end), _)| *end as usize <= text.own)
        .map(|((start, end), n)| NumberAt {
            start: *start,
            end: *end,
            wit: n.wit(),
        })
        .collect();
    let texts: Vec<TextAt> = std::mem::take(&mut checked.texts)
        .into_values()
        .filter(|t| t.end as usize <= text.own)
        .collect();
    let Written {
        wasm,
        interface,
        sites,
        widenings,
    } = write::write(
        &mut checked,
        (text.own as u32, opts.call_stack),
        &Texts {
            src,
            entry_from: text.from as u32,
            spelling: text.spelling,
        },
    )
    .map_err(at)?;
    let turned: Vec<TurnAt> = widenings
        .into_iter()
        .filter(|w| w.end as usize <= text.own)
        .map(|w| TurnAt {
            start: w.start,
            end: w.end,
            turn: w.turn,
        })
        .collect();
    wasmparser::Validator::new()
        .validate_all(&wasm)
        .map_err(|e| CompileError {
            msg: format!("internal: invalid wasm: {e}"),
            ..CompileError::default()
        })?;
    if let Some(w) = opts.world {
        let given = Given {
            from: text.from as u32,
            also: &text.spelling.main,
        };
        worldcheck::check(&ret.program, &given, &interface, w).map_err(at)?;
    }
    let modules = vec![Module {
        path: String::new(),
        numbers: numbers.clone(),
        turned: turned.clone(),
        texts: texts.clone(),
    }];
    Ok(Output {
        sites,
        interface,
        modules,
        numbers,
        turned,
        texts,
        wasm,
    })
}

fn semantics_fit(src: &str, found: &[OxcDiagnostic]) -> Result<(), CompileError> {
    if found.is_empty() {
        return Ok(());
    }
    let all = found.iter().map(|d| {
        let (msg, rule) = semantic_message(&d.message);
        error_at(src, first_label(d), msg, rule)
    });
    Err(CompileError::first_of(all.collect()))
}

fn as_written(text: &Text<'_>) -> Result<Statics, CompileError> {
    let src = text.whole.as_str();
    let alloc = Allocator::default();
    let mut ret = Parser::new(&alloc, src, SourceType::ts().with_module(true)).parse();
    lower::spelled(&mut ret.program, text.spelling, &alloc);
    let sem = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .with_build_nodes(true)
        .build(&ret.program);
    semantics_fit(src, &sem.diagnostics)?;
    Ok(Statics::of(&ret.program, &sem.semantic))
}

fn own_names(sem: &Semantic<'_>, library: u32) -> R<()> {
    if !sem.source_text()[..library as usize].contains(library::PREFIX) {
        return Ok(());
    }
    for n in sem.nodes().iter() {
        let (name, span) = match n.kind() {
            AstKind::BindingIdentifier(b) => (b.name.as_str(), b.span),
            AstKind::IdentifierReference(r) => (r.name.as_str(), r.span),
            _ => continue,
        };
        if span.start < library && name.starts_with(library::PREFIX) {
            return err_rule(
                span,
                "library-names",
                format!(
                    "names that start with `{}` are the library's own: give this another name",
                    library::PREFIX
                ),
            );
        }
    }
    Ok(())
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
    (format!("syntax: {text}"), Some("valid-syntax"))
}

pub(crate) fn semantic_message(text: &str) -> (String, Option<&'static str>) {
    let rule = if text.ends_with("has already been declared") {
        "one-definition"
    } else {
        "valid-syntax"
    };
    (format!("semantic: {text}"), Some(rule))
}

pub(crate) fn rule_error(span: Span, rule: &'static str, msg: impl Into<String>) -> CompileError {
    CompileError {
        msg: msg.into(),
        col: span.start as usize + 1,
        rule: Some(rule),
        ..CompileError::default()
    }
}

pub(crate) fn err_rule_fix<T>(
    span: Span,
    rule: &'static str,
    msg: impl Into<String>,
    fix: Option<(Span, String)>,
) -> R<T> {
    Err(CompileError {
        fix: fix.map(|(at, text)| {
            Box::new(Fix {
                start: at.start as usize,
                end: at.end as usize,
                line: 0,
                col: 0,
                text,
            })
        }),
        ..rule_error(span, rule, msg)
    })
}

pub(crate) fn err_rule<T>(span: Span, rule: &'static str, msg: impl Into<String>) -> R<T> {
    err_rule_fix(span, rule, msg, None)
}
