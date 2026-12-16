use std::collections::HashMap;

use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType, Span};
use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, DataSection, EntityType, ExportKind, ExportSection,
    Function as WFunction, FunctionSection, GlobalSection, GlobalType, ImportSection,
    Instruction as I, MemArg, MemorySection, MemoryType, Module, TypeSection, ValType,
};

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
}

#[derive(Clone, Debug, PartialEq)]
enum Ty {
    I64,
    F64,
    Bool,
    Str,
    Void,
    NullLit,
    Struct(usize),
    Union(usize),
    Variant(usize, usize),
    Array(Box<Ty>),
    Null(Box<Ty>),
    Res(usize),
}

impl Ty {
    fn is_ptr(&self) -> bool {
        matches!(
            self,
            Ty::Str | Ty::Struct(_) | Ty::Union(_) | Ty::Variant(..) | Ty::Array(_)
        )
    }
    fn scalar_vt(&self) -> Option<ValType> {
        match self {
            Ty::I64 => Some(ValType::I64),
            Ty::F64 => Some(ValType::F64),
            Ty::Bool | Ty::Res(_) => Some(ValType::I32),
            _ => None,
        }
    }
    fn vals(&self) -> Vec<ValType> {
        match self {
            Ty::Void | Ty::NullLit => vec![],
            Ty::Null(t) if t.is_ptr() => vec![ValType::I32],
            Ty::Null(t) => vec![t.scalar_vt().unwrap(), ValType::I32],
            t if t.is_ptr() => vec![ValType::I32],
            t => vec![t.scalar_vt().unwrap()],
        }
    }
    fn elem_shift(&self) -> u32 {
        match self {
            Ty::I64 | Ty::F64 => 3,
            _ => 2,
        }
    }
}

struct StructDef {
    name: String,
    fields: Vec<(String, Ty)>,
    cls: Option<usize>,
}

struct Method {
    name: String,
    sig: FnSig,
    private: bool,
}

struct ClassDef {
    st: usize,
    methods: Vec<Method>,
    ctor: u32,
    ctor_params: Vec<Ty>,
    readonly: Vec<bool>,
    private: Vec<bool>,
}

#[derive(Clone, Debug)]
enum AsyncSig {
    App { body: u32, frame: usize },
    Host { result: u32 },
}

struct AsyncCx {
    frame: usize,
    fp: u32,
    rs: u32,
    next: i64,
    slots: HashMap<u32, u32>,
}

struct Variant {
    kind: String,
    fields: Vec<(String, Ty)>,
}

struct UnionDef {
    name: String,
    variants: Vec<Variant>,
}

#[derive(Clone)]
struct FnSig {
    idx: u32,
    params: Vec<Ty>,
    ret: Ty,
    asy: Option<AsyncSig>,
}

#[derive(Clone)]
struct Local {
    ty: Ty,
    idx: u32,
    mutable: bool,
}

#[derive(PartialEq, Clone, Copy)]
enum Label {
    Other,
    Break,
    Continue,
    Stage,
}

enum Alias<'s> {
    Struct(usize),
    Union(usize),
    Res(usize),
    Plain(&'s TSType<'s>),
}

const ZERO_ADDR: i32 = 8;
const G_HEAP: u32 = 0;
const G_HEAP_BASE: u32 = 1;
const G_VBUF: u32 = 2;
const G_STAGE: u32 = 3;
const G_FROM_LO: u32 = 4;
const G_FROM_HI: u32 = 5;
const G_TO: u32 = 6;
const G_LIVE_LO: u32 = 7;
const G_LIVE_HI: u32 = 8;
const F_ALLOC: u32 = 0;
const F_RESERVE: u32 = 1;
const F_RESET: u32 = 2;
const F_VIEW_BEGIN: u32 = 3;
const F_VPUSH: u32 = 4;
const F_WB: u32 = 5;
const F_FWD: u32 = 6;
const F_SCAN: u32 = 7;
const F_GC: u32 = 8;
const F_ENSURE: u32 = 9;
const F_RELF: u32 = 10;
const F_RSCAN: u32 = 11;
const F_PACK: u32 = 12;
const F_BLOB: u32 = 13;
const F_UNPACK: u32 = 14;
const N_HELPERS: u32 = 15;
const G_RMODE: u32 = 9;
const G_RLO: u32 = 10;
const G_RHI: u32 = 11;
const G_RBASE: u32 = 12;
const PACK_BIT: i32 = i32::MIN;
const TID_RAW: i32 = 0;
const TID_FWD: i32 = -1;

struct ResDef {
    name: String,
    methods: Vec<(String, u32, Vec<Ty>, Ty)>,
    drop_idx: u32,
}

struct Import {
    name: String,
    params: Vec<ValType>,
    results: Vec<ValType>,
}

struct Cx<'s> {
    src: &'s str,
    structs: Vec<StructDef>,
    unions: Vec<UnionDef>,
    aliases: HashMap<&'s str, Alias<'s>>,
    fns: HashMap<&'s str, FnSig>,
    types: Vec<(Vec<ValType>, Vec<ValType>)>,
    strings: HashMap<String, i32>,
    data: Vec<u8>,
    code: Vec<I<'static>>,
    locals: Vec<ValType>,
    n_params: u32,
    scopes: Vec<HashMap<String, Local>>,
    labels: Vec<Label>,
    ret: Ty,
    resources: Vec<ResDef>,
    imports: Vec<Import>,
    host_fns: HashMap<&'s str, FnSig>,
    fb: u32,
    keep_idx: Option<u32>,
    arr_tids: Vec<Ty>,
    stage_scope: Vec<usize>,
    classes: Vec<ClassDef>,
    cur_class: Option<usize>,
    in_ctor: bool,
    await_span: Option<Span>,
    asy: Option<AsyncCx>,
    guarded: bool,
    var_types: HashMap<u32, Ty>,
}

type R<T> = Result<T, CompileError>;

fn ma(off: u32, align: u32) -> MemArg {
    MemArg {
        offset: off as u64,
        align,
        target: wasm_encoder::MemArgTarget::Memory(0),
        ordering: None,
    }
}

fn unparen<'a, 'b>(e: &'b Expression<'a>) -> &'b Expression<'a> {
    match e {
        Expression::ParenthesizedExpression(p) => unparen(&p.expression),
        _ => e,
    }
}

fn num_lit_raw<'a>(e: &Expression<'a>) -> bool {
    match unparen(e) {
        Expression::NumericLiteral(_) => true,
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::UnaryNegation && num_lit_raw(&u.argument)
        }
        _ => false,
    }
}

fn ident_of<'a>(e: &Expression<'a>) -> Option<&'a str> {
    match unparen(e) {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

fn null_test<'a>(e: &Expression<'a>, want_eq: bool) -> Option<&'a str> {
    if let Expression::BinaryExpression(b) = unparen(e) {
        let op_ok = if want_eq {
            b.operator == BinaryOperator::StrictEquality
        } else {
            b.operator == BinaryOperator::StrictInequality
        };
        if op_ok && matches!(unparen(&b.right), Expression::NullLiteral(_)) {
            return ident_of(&b.left);
        }
        if op_ok && matches!(unparen(&b.left), Expression::NullLiteral(_)) {
            return ident_of(&b.right);
        }
    }
    None
}

fn and_nonnull<'a>(e: &Expression<'a>, out: &mut Vec<&'a str>) {
    match unparen(e) {
        Expression::LogicalExpression(l) if l.operator == LogicalOperator::And => {
            and_nonnull(&l.left, out);
            and_nonnull(&l.right, out);
        }
        e => {
            if let Some(n) = null_test(e, false) {
                out.push(n)
            }
        }
    }
}

fn or_isnull<'a>(e: &Expression<'a>, out: &mut Vec<&'a str>) -> bool {
    match unparen(e) {
        Expression::LogicalExpression(l) if l.operator == LogicalOperator::Or => {
            or_isnull(&l.left, out) && or_isnull(&l.right, out)
        }
        e => match null_test(e, true) {
            Some(n) => {
                out.push(n);
                true
            }
            None => false,
        },
    }
}

fn jumps_out(s: &Statement) -> bool {
    match s {
        Statement::ReturnStatement(_)
        | Statement::BreakStatement(_)
        | Statement::ContinueStatement(_) => true,
        Statement::BlockStatement(b) => b.body.last().is_some_and(jumps_out),
        Statement::IfStatement(i) => {
            jumps_out(&i.consequent) && i.alternate.as_ref().is_some_and(jumps_out)
        }
        _ => false,
    }
}

fn always_returns(s: &Statement) -> bool {
    match s {
        Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(b) => b.body.iter().any(always_returns),
        Statement::IfStatement(i) => {
            always_returns(&i.consequent) && i.alternate.as_ref().is_some_and(always_returns)
        }
        Statement::SwitchStatement(sw) => {
            !sw.cases.is_empty()
                && sw.cases.iter().all(|c| {
                    c.consequent.is_empty() || c.consequent.last().is_some_and(always_returns)
                })
        }
        _ => false,
    }
}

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
    Ok(Output {
        wasm,
        parse_us,
        check_emit_us,
        validate_us,
    })
}

fn err<T>(span: Span, msg: impl Into<String>) -> R<T> {
    Err(CompileError {
        msg: msg.into(),
        line: 0,
        col: span.start as usize + 1,
    })
}

enum Job<'s> {
    Plain {
        f: &'s Function<'s>,
        sig: FnSig,
        this: Option<usize>,
    },
    Ctor {
        cls: usize,
        c: &'s Class<'s>,
    },
    ABody {
        f: &'s Function<'s>,
        sig: FnSig,
        this: Option<usize>,
        frame: usize,
    },
    AStart {
        sig: FnSig,
        frame: usize,
        this: Option<usize>,
    },
    AResult {
        ret: Ty,
        frame: usize,
    },
}

impl<'s> Cx<'s> {
    fn ty_name(&self, t: &Ty) -> String {
        match t {
            Ty::I64 => "i64".into(),
            Ty::F64 => "f64".into(),
            Ty::Bool => "boolean".into(),
            Ty::Str => "string".into(),
            Ty::Void => "void".into(),
            Ty::NullLit => "null".into(),
            Ty::Struct(i) => self.structs[*i].name.clone(),
            Ty::Union(i) => self.unions[*i].name.clone(),
            Ty::Variant(u, v) => {
                format!(
                    "{} (kind \"{}\")",
                    self.unions[*u].name, self.unions[*u].variants[*v].kind
                )
            }
            Ty::Array(t) => format!("{}[]", self.ty_name(t)),
            Ty::Null(t) => format!("{} | null", self.ty_name(t)),
            Ty::Res(i) => self.resources[*i].name.clone(),
        }
    }

    fn tid_of(&mut self, t: &Ty) -> i32 {
        let ns = self.structs.len() as i32;
        let nu = self.unions.len() as i32;
        match t {
            Ty::Struct(i) => 1 + *i as i32,
            Ty::Union(u) | Ty::Variant(u, _) => 1 + ns + *u as i32,
            Ty::Array(_) => {
                let pos = match self.arr_tids.iter().position(|x| x == t) {
                    Some(p) => p,
                    None => {
                        self.arr_tids.push(t.clone());
                        self.arr_tids.len() - 1
                    }
                };
                1 + ns + nu + pos as i32
            }
            _ => TID_RAW,
        }
    }

    fn barrier(&mut self, t: &Ty, target: u32) {
        if t.is_ptr() || matches!(t, Ty::Null(x) if x.is_ptr()) {
            let v = self.tmp(ValType::I32);
            self.e(I::LocalTee(v));
            self.e(I::LocalGet(target));
            self.e(I::LocalGet(v));
            self.e(I::Call(self.fb + F_WB));
        }
    }

    fn type_idx(&mut self, p: Vec<ValType>, r: Vec<ValType>) -> u32 {
        if let Some(i) = self.types.iter().position(|(a, b)| *a == p && *b == r) {
            return i as u32;
        }
        self.types.push((p, r));
        (self.types.len() - 1) as u32
    }

    fn block_type(&mut self, t: &Ty) -> BlockType {
        let v = t.vals();
        match v.len() {
            0 => BlockType::Empty,
            1 => BlockType::Result(v[0]),
            _ => BlockType::FunctionType(self.type_idx(vec![], v)),
        }
    }

    fn intern(&mut self, s: &str) -> i32 {
        if let Some(p) = self.strings.get(s) {
            return *p;
        }
        while self.data.len() % 4 != 0 {
            self.data.push(0);
        }
        let p = self.data.len() as i32;
        self.data.extend_from_slice(&(s.len() as u32).to_le_bytes());
        self.data.extend_from_slice(s.as_bytes());
        self.strings.insert(s.to_string(), p);
        p
    }

    fn e(&mut self, i: I<'static>) {
        self.code.push(i);
    }

    fn new_local(&mut self, t: &Ty) -> u32 {
        let idx = self.n_params + self.locals.len() as u32;
        self.locals.extend(t.vals());
        idx
    }

    fn tmp(&mut self, v: ValType) -> u32 {
        let idx = self.n_params + self.locals.len() as u32;
        self.locals.push(v);
        idx
    }

    fn lookup(&self, n: &str) -> Option<&Local> {
        self.scopes.iter().rev().find_map(|s| s.get(n))
    }

    fn narrow_null(&mut self, names: &[&str]) {
        for n in names {
            if let Some(l) = self.lookup(n).cloned() {
                if !l.mutable {
                    if let Ty::Null(inner) = &l.ty {
                        let nl = Local {
                            ty: (**inner).clone(),
                            ..l
                        };
                        self.scopes.last_mut().unwrap().insert(n.to_string(), nl);
                    }
                }
            }
        }
    }

    fn buffered<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<(T, Vec<I<'static>>)> {
        let saved = std::mem::take(&mut self.code);
        let r = f(self);
        let got = std::mem::replace(&mut self.code, saved);
        Ok((r?, got))
    }

    fn resolve(&mut self, t: &'s TSType<'s>) -> R<Ty> {
        Ok(match t {
            TSType::TSBooleanKeyword(_) => Ty::Bool,
            TSType::TSStringKeyword(_) => Ty::Str,
            TSType::TSVoidKeyword(_) => Ty::Void,
            TSType::TSNumberKeyword(k) => {
                return err(k.span, "`number` is not allowed: write i64 or f64");
            }
            TSType::TSAnyKeyword(k) => return err(k.span, "`any` is not allowed"),
            TSType::TSUnknownKeyword(k) => return err(k.span, "`unknown` is not allowed"),
            TSType::TSUndefinedKeyword(k) => {
                return err(k.span, "`undefined` does not exist here: use `T | null`");
            }
            TSType::TSNullKeyword(k) => return err(k.span, "write `T | null`, not bare `null`"),
            TSType::TSParenthesizedType(p) => self.resolve(&p.type_annotation)?,
            TSType::TSArrayType(a) => {
                let el = self.resolve(&a.element_type)?;
                if matches!(el, Ty::Null(_) | Ty::Void) {
                    return err(a.span, "arrays of nullable values are not supported yet");
                }
                Ty::Array(Box::new(el))
            }
            TSType::TSUnionType(u) => {
                let mut has_null = false;
                let mut rest = vec![];
                for m in &u.types {
                    match m {
                        TSType::TSNullKeyword(_) => has_null = true,
                        TSType::TSUndefinedKeyword(k) => {
                            return err(k.span, "`undefined` does not exist here: use `T | null`");
                        }
                        _ => rest.push(m),
                    }
                }
                if has_null && rest.len() == 1 {
                    let inner = self.resolve(rest[0])?;
                    if matches!(inner, Ty::Null(_)) {
                        return err(u.span, "`T | null | null`");
                    }
                    Ty::Null(Box::new(inner))
                } else {
                    return err(
                        u.span,
                        "a union of object types must be named with `type X = ...`; other unions are only `T | null`",
                    );
                }
            }
            TSType::TSTypeReference(r) => {
                let TSTypeName::IdentifierReference(id) = &r.type_name else {
                    return err(r.span, "qualified type names are not supported");
                };
                if r.type_arguments.is_some() && id.name.as_str() == "Promise" {
                    return err(
                        r.span,
                        "`Promise<T>` is only allowed as the return type of an async function: await the call where you need the value",
                    );
                }
                if r.type_arguments.is_some() {
                    return err(r.span, "generics are not supported yet");
                }
                match id.name.as_str() {
                    "i64" => Ty::I64,
                    "f64" => Ty::F64,
                    n => match self.aliases.get(n) {
                        Some(Alias::Struct(i)) => Ty::Struct(*i),
                        Some(Alias::Union(i)) => Ty::Union(*i),
                        Some(Alias::Res(i)) => Ty::Res(*i),
                        Some(Alias::Plain(t)) => {
                            let t: &'s TSType<'s> = t;
                            self.resolve(t)?
                        }
                        None => return err(r.span, format!("unknown type `{n}`")),
                    },
                }
            }
            TSType::TSTypeLiteral(l) => {
                return err(l.span, "object types must be named with `type X = { ... }`");
            }
            other => return err(other.span(), "this type form is not supported"),
        })
    }

    fn fields(
        &mut self,
        members: &'s [TSSignature<'s>],
        kind_out: Option<&mut Option<String>>,
    ) -> R<Vec<(String, Ty)>> {
        let mut out = vec![];
        let mut kind = None;
        for m in members {
            let TSSignature::TSPropertySignature(p) = m else {
                return err(m.span(), "only `name: Type` members are allowed");
            };
            let PropertyKey::StaticIdentifier(key) = &p.key else {
                return err(p.span, "field names must be plain identifiers");
            };
            if p.optional {
                return err(
                    p.span,
                    "optional fields (`?:`) are not allowed: write `name: T | null`",
                );
            }
            let Some(ta) = &p.type_annotation else {
                return err(p.span, "field needs a type");
            };
            let name = key.name.as_str();
            if name == "kind" {
                if let TSType::TSLiteralType(lt) = &ta.type_annotation {
                    if let TSLiteral::StringLiteral(s) = &lt.literal {
                        kind = Some(s.value.as_str().unwrap_or("").to_string());
                        continue;
                    }
                }
            }
            let t = self.resolve(&ta.type_annotation)?;
            if let Ty::Null(inner) = &t {
                if !inner.is_ptr() {
                    return err(
                        p.span,
                        "nullable number/boolean fields are not supported yet",
                    );
                }
            }
            if out.iter().any(|(n, _)| n == name) {
                return err(p.span, format!("duplicate field `{name}`"));
            }
            out.push((name.to_string(), t));
        }
        match kind_out {
            Some(k) => *k = kind,
            None => {
                if kind.is_some() {
                    return err(
                        members[0].span(),
                        "`kind` literal fields only belong in a union variant",
                    );
                }
            }
        }
        Ok(out)
    }

    fn program(&mut self, p: &'s Program<'s>) -> R<Vec<u8>> {
        let mut aliases: Vec<(&'s str, &'s TSType<'s>, Span)> = vec![];
        let mut ifaces: Vec<&'s TSInterfaceDeclaration<'s>> = vec![];
        let mut funcs: Vec<(&'s Function<'s>, bool)> = vec![];
        let mut host_decls: Vec<&'s Function<'s>> = vec![];
        let mut classes: Vec<&'s Class<'s>> = vec![];
        let mut uclasses: Vec<&'s Class<'s>> = vec![];
        for st in &p.body {
            let (decl, exported) = match st {
                Statement::ExportDeclaration(x) => (&x.declaration, true),
                Statement::ExportNamedDeclaration(x) => {
                    return err(x.span, "only `export function` is supported");
                }
                _ => match st.as_declaration() {
                    Some(d) => (d, false),
                    None => {
                        return err(st.span(), "only functions, classes and types at top level");
                    }
                },
            };
            match decl {
                Declaration::FunctionDeclaration(f) if f.declare || f.body.is_none() => {
                    host_decls.push(f)
                }
                Declaration::FunctionDeclaration(f) => funcs.push((f, exported)),
                Declaration::ClassDeclaration(c) if c.declare => classes.push(c),
                Declaration::ClassDeclaration(c) => {
                    if exported {
                        return err(
                            c.span,
                            "classes are not exported: export a function that uses the class",
                        );
                    }
                    uclasses.push(c)
                }
                Declaration::TSTypeAliasDeclaration(t) => {
                    if t.type_parameters.is_some() {
                        return err(t.span, "generic types are not supported yet");
                    }
                    aliases.push((t.id.name.as_str(), &t.type_annotation, t.span))
                }
                Declaration::TSInterfaceDeclaration(i) => ifaces.push(i),
                other => {
                    return err(
                        other.span(),
                        "only functions, classes and types at top level",
                    );
                }
            }
        }
        for (name, t, _) in &aliases {
            let a = match t {
                TSType::TSTypeLiteral(_) => {
                    self.structs.push(StructDef {
                        name: name.to_string(),
                        fields: vec![],
                        cls: None,
                    });
                    Alias::Struct(self.structs.len() - 1)
                }
                TSType::TSUnionType(u)
                    if u.types
                        .iter()
                        .all(|m| matches!(m, TSType::TSTypeLiteral(_))) =>
                {
                    self.unions.push(UnionDef {
                        name: name.to_string(),
                        variants: vec![],
                    });
                    Alias::Union(self.unions.len() - 1)
                }
                _ => Alias::Plain(t),
            };
            self.aliases.insert(name, a);
        }
        for i in &ifaces {
            self.structs.push(StructDef {
                name: i.id.name.to_string(),
                fields: vec![],
                cls: None,
            });
            self.aliases
                .insert(i.id.name.as_str(), Alias::Struct(self.structs.len() - 1));
        }
        for c in &classes {
            let Some(id) = &c.id else {
                return err(c.span, "resource class needs a name");
            };
            self.resources.push(ResDef {
                name: id.name.to_string(),
                methods: vec![],
                drop_idx: 0,
            });
            self.aliases
                .insert(id.name.as_str(), Alias::Res(self.resources.len() - 1));
        }
        for c in &uclasses {
            let Some(id) = &c.id else {
                return err(c.span, "class needs a name");
            };
            if c.heritage.is_some() {
                return err(
                    c.span,
                    "class inheritance (`extends`) is not supported: keep the other object in a field, or use a union with `kind`",
                );
            }
            if !c.implements.is_empty() {
                return err(
                    c.span,
                    "`implements` is not supported: a class is checked by its own fields and methods",
                );
            }
            if c.r#abstract {
                return err(
                    c.span,
                    "abstract classes are not supported (there is no inheritance)",
                );
            }
            if c.type_parameters.is_some() {
                return err(c.span, "generic classes are not supported yet");
            }
            if !c.decorators.is_empty() {
                return err(c.span, "decorators are not supported");
            }
            let n = id.name.as_str();
            if self.aliases.contains_key(n) {
                return err(id.span, format!("`{n}` is already defined"));
            }
            self.structs.push(StructDef {
                name: n.to_string(),
                fields: vec![],
                cls: Some(self.classes.len()),
            });
            self.classes.push(ClassDef {
                st: self.structs.len() - 1,
                methods: vec![],
                ctor: 0,
                ctor_params: vec![],
                readonly: vec![],
                private: vec![],
            });
            self.aliases
                .insert(n, Alias::Struct(self.structs.len() - 1));
        }
        for (name, t, span) in &aliases {
            match (self.aliases.get(name), t) {
                (Some(Alias::Struct(i)), TSType::TSTypeLiteral(l)) => {
                    let i = *i;
                    let f = self.fields(&l.members, None)?;
                    self.structs[i].fields = f;
                }
                (Some(Alias::Union(i)), TSType::TSUnionType(u)) => {
                    let i = *i;
                    let mut vs: Vec<Variant> = vec![];
                    for m in &u.types {
                        let TSType::TSTypeLiteral(l) = m else {
                            unreachable!()
                        };
                        let mut kind = None;
                        let f = self.fields(&l.members, Some(&mut kind))?;
                        let Some(kind) = kind else {
                            return err(l.span, "each union member needs `kind: \"...\"`");
                        };
                        if vs.iter().any(|v| v.kind == kind) {
                            return err(l.span, format!("duplicate kind \"{kind}\""));
                        }
                        vs.push(Variant { kind, fields: f });
                    }
                    self.unions[i].variants = vs;
                }
                _ => {
                    let _ = span;
                }
            }
        }
        for i in &ifaces {
            if !i.extends.is_empty() {
                return err(i.span, "interface extends is not supported");
            }
            let idx = match self.aliases.get(i.id.name.as_str()) {
                Some(Alias::Struct(x)) => *x,
                _ => unreachable!(),
            };
            let f = self.fields(&i.body.body, None)?;
            self.structs[idx].fields = f;
        }
        for (ci, c) in uclasses.iter().enumerate() {
            self.class_fields(ci, c)?;
        }
        for (ri, c) in classes.iter().enumerate() {
            let rname = self.resources[ri].name.clone();
            for el in &c.body.body {
                let ClassElement::MethodDefinition(m) = el else {
                    return err(el.span(), "a resource class only declares methods");
                };
                let PropertyKey::StaticIdentifier(k) = &m.key else {
                    return err(m.span, "method names must be identifiers");
                };
                let (params, ret, promise) = self.decl_sig(&m.value)?;
                if promise {
                    return err(
                        m.span,
                        "async resource methods are not supported yet: declare an async host function",
                    );
                }
                let mut pv = vec![ValType::I32];
                pv.extend(params.iter().flat_map(|t| t.vals()));
                let idx = self.imports.len() as u32;
                self.imports.push(Import {
                    name: format!("[method]{rname}.{}", k.name),
                    params: pv,
                    results: ret.vals(),
                });
                self.resources[ri]
                    .methods
                    .push((k.name.to_string(), idx, params, ret));
            }
            let idx = self.imports.len() as u32;
            self.imports.push(Import {
                name: format!("[resource-drop]{rname}"),
                params: vec![ValType::I32],
                results: vec![],
            });
            self.resources[ri].drop_idx = idx;
        }
        for f in &host_decls {
            let Some(id) = &f.id else {
                return err(f.span, "function needs a name");
            };
            let (params, ret, promise) = self.decl_sig(f)?;
            let idx = self.imports.len() as u32;
            let pv: Vec<ValType> = params.iter().flat_map(|t| t.vals()).collect();
            if promise {
                if !matches!(ret, Ty::I64 | Ty::F64 | Ty::Bool | Ty::Res(_)) {
                    return err(
                        f.span,
                        "an awaited host result must be i64, f64, boolean or a resource handle for now",
                    );
                }
                self.imports.push(Import {
                    name: id.name.to_string(),
                    params: pv,
                    results: vec![ValType::I32],
                });
                let ridx = self.imports.len() as u32;
                self.imports.push(Import {
                    name: format!("[result]{}", id.name),
                    params: vec![],
                    results: ret.vals(),
                });
                self.host_fns.insert(
                    id.name.as_str(),
                    FnSig {
                        idx,
                        params,
                        ret,
                        asy: Some(AsyncSig::Host { result: ridx }),
                    },
                );
            } else {
                self.imports.push(Import {
                    name: id.name.to_string(),
                    params: pv,
                    results: ret.vals(),
                });
                self.host_fns.insert(
                    id.name.as_str(),
                    FnSig {
                        idx,
                        params,
                        ret,
                        asy: None,
                    },
                );
            }
        }
        if !self.resources.is_empty() {
            self.keep_idx = Some(self.imports.len() as u32);
            self.imports.push(Import {
                name: "__keep".into(),
                params: vec![ValType::I32],
                results: vec![],
            });
        }
        self.fb = self.imports.len() as u32;
        let base = self.fb + N_HELPERS;
        let mut jobs: Vec<Job<'s>> = vec![];
        let mut exports = vec![];
        for (f, exported) in &funcs {
            let Some(id) = &f.id else {
                return err(f.span, "function needs a name");
            };
            let (params, ret, is_async) = self.fn_sig(f)?;
            let name = id.name.as_str();
            if self.fns.contains_key(name)
                || self.host_fns.contains_key(name)
                || builtin(name)
                || self.aliases.contains_key(name)
            {
                return err(id.span, format!("`{name}` is already defined"));
            }
            let sig = self.push_fn(
                &mut jobs,
                f,
                name,
                params,
                ret,
                is_async,
                None,
                if *exported { Some(&mut exports) } else { None },
            )?;
            self.fns.insert(name, sig);
        }
        for (ci, c) in uclasses.iter().enumerate() {
            let st = self.classes[ci].st;
            let cname = self.structs[st].name.clone();
            let mut ctor_params = vec![];
            let mut has_ctor = false;
            for el in &c.body.body {
                let ClassElement::MethodDefinition(m) = el else {
                    continue;
                };
                let PropertyKey::StaticIdentifier(k) = &m.key else {
                    return err(m.span, "method names must be plain identifiers");
                };
                if m.r#static {
                    return err(
                        m.span,
                        "static methods are not supported: write a top-level function",
                    );
                }
                if m.r#override || m.r#type == MethodDefinitionType::TSAbstractMethodDefinition {
                    return err(
                        m.span,
                        "override/abstract need inheritance, which is not supported",
                    );
                }
                if !m.decorators.is_empty() {
                    return err(m.span, "decorators are not supported");
                }
                if m.optional {
                    return err(m.span, "optional methods are not supported");
                }
                if matches!(m.accessibility, Some(TSAccessibility::Protected)) {
                    return err(
                        m.span,
                        "`protected` needs inheritance, which is not supported: use `private`",
                    );
                }
                match m.kind {
                    MethodDefinitionKind::Get | MethodDefinitionKind::Set => {
                        return err(
                            m.span,
                            "getters and setters are not supported: write a method",
                        );
                    }
                    MethodDefinitionKind::Constructor => {
                        if m.value.r#async {
                            return err(m.span, "a constructor cannot be async");
                        }
                        for prm in &m.value.params.items {
                            if prm.accessibility.is_some() || prm.readonly {
                                return err(
                                    prm.span,
                                    "parameter properties are not supported: declare the field and assign it",
                                );
                            }
                            let Some(ta) = &prm.type_annotation else {
                                return err(prm.span, "parameter needs a type");
                            };
                            ctor_params.push(self.resolve(&ta.type_annotation)?);
                        }
                        has_ctor = true;
                    }
                    MethodDefinitionKind::Method => {
                        let (params, ret, is_async) = self.fn_sig(&m.value)?;
                        let mname = k.name.as_str();
                        if self.classes[ci].methods.iter().any(|x| x.name == mname)
                            || self.structs[st].fields.iter().any(|(n, _)| n == mname)
                        {
                            return err(
                                m.span,
                                format!("`{mname}` is already a member of {cname}"),
                            );
                        }
                        let fname = format!("{cname}.{mname}");
                        let sig = self.push_fn(
                            &mut jobs,
                            &m.value,
                            &fname,
                            params,
                            ret,
                            is_async,
                            Some(ci),
                            None,
                        )?;
                        let private = matches!(m.accessibility, Some(TSAccessibility::Private));
                        self.classes[ci].methods.push(Method {
                            name: mname.to_string(),
                            sig,
                            private,
                        });
                    }
                }
            }
            let _ = has_ctor;
            self.classes[ci].ctor = base + jobs.len() as u32;
            self.classes[ci].ctor_params = ctor_params;
            jobs.push(Job::Ctor { cls: ci, c });
        }
        let mut types = vec![];
        let mut bodies = vec![];
        for job in &jobs {
            let (t, b) = match job {
                Job::Plain { f, sig, this } => {
                    let mut p: Vec<ValType> = if this.is_some() {
                        vec![ValType::I32]
                    } else {
                        vec![]
                    };
                    p.extend(sig.params.iter().flat_map(|t| t.vals()));
                    ((p, sig.ret.vals()), self.function(f, sig, *this)?)
                }
                Job::Ctor { cls, c } => {
                    let p: Vec<ValType> = self.classes[*cls]
                        .ctor_params
                        .iter()
                        .flat_map(|t| t.vals())
                        .collect();
                    ((p, vec![ValType::I32]), self.ctor(*cls, c)?)
                }
                Job::ABody {
                    f,
                    sig,
                    this,
                    frame,
                } => (
                    (vec![ValType::I32], vec![]),
                    self.async_body(f, sig, *this, *frame)?,
                ),
                Job::AStart { sig, frame, this } => {
                    let mut p: Vec<ValType> = if this.is_some() {
                        vec![ValType::I32]
                    } else {
                        vec![]
                    };
                    p.extend(sig.params.iter().flat_map(|t| t.vals()));
                    (
                        (p, vec![ValType::I32]),
                        self.async_start(sig, *frame, *this),
                    )
                }
                Job::AResult { ret, frame } => {
                    let ret = ret.clone();
                    let _ = frame;
                    self.code.clear();
                    self.e(I::LocalGet(0));
                    if ret != Ty::Void {
                        self.load(&ret, 8);
                    } else {
                        self.e(I::Drop);
                    }
                    self.e(I::End);
                    let mut func = WFunction::new([]);
                    for i in &self.code {
                        func.instruction(i);
                    }
                    ((vec![ValType::I32], ret.vals()), func)
                }
            };
            types.push(t);
            bodies.push(b);
        }
        self.finish(types, bodies, exports)
    }

    fn push_fn(
        &mut self,
        jobs: &mut Vec<Job<'s>>,
        f: &'s Function<'s>,
        name: &str,
        params: Vec<Ty>,
        ret: Ty,
        is_async: bool,
        this: Option<usize>,
        exports: Option<&mut Vec<(String, u32)>>,
    ) -> R<FnSig> {
        let base = self.fb + N_HELPERS;
        if is_async {
            self.structs.push(StructDef {
                name: format!("{name}$frame"),
                fields: vec![
                    ("$state".into(), Ty::I64),
                    (
                        "$ret".into(),
                        if ret == Ty::Void {
                            Ty::I64
                        } else {
                            ret.clone()
                        },
                    ),
                ],
                cls: None,
            });
            let frame = self.structs.len() - 1;
            let body = base + jobs.len() as u32;
            let start = body + 1;
            let sig = FnSig {
                idx: start,
                params,
                ret: ret.clone(),
                asy: Some(AsyncSig::App { body, frame }),
            };
            jobs.push(Job::ABody {
                f,
                sig: sig.clone(),
                this,
                frame,
            });
            jobs.push(Job::AStart {
                sig: sig.clone(),
                frame,
                this,
            });
            if let Some(ex) = exports {
                let result = start + 1;
                jobs.push(Job::AResult { ret, frame });
                ex.push((name.to_string(), start));
                ex.push((format!("{name}$resume"), body));
                ex.push((format!("{name}$result"), result));
            }
            Ok(sig)
        } else {
            let idx = base + jobs.len() as u32;
            let sig = FnSig {
                idx,
                params,
                ret,
                asy: None,
            };
            jobs.push(Job::Plain {
                f,
                sig: sig.clone(),
                this,
            });
            if let Some(ex) = exports {
                ex.push((name.to_string(), idx));
            }
            Ok(sig)
        }
    }

    fn class_fields(&mut self, ci: usize, c: &'s Class<'s>) -> R<()> {
        let st = self.classes[ci].st;
        let mut fields = vec![];
        let mut ro = vec![];
        let mut pv = vec![];
        for el in &c.body.body {
            match el {
                ClassElement::PropertyDefinition(p) => {
                    let PropertyKey::StaticIdentifier(k) = &p.key else {
                        return err(
                            p.span,
                            "field names must be plain identifiers (no `#private`, no computed names)",
                        );
                    };
                    if p.r#static {
                        return err(
                            p.span,
                            "static fields are not supported: module state is not allowed; keep it in `state`",
                        );
                    }
                    if p.r#type == PropertyDefinitionType::TSAbstractPropertyDefinition
                        || p.r#override
                    {
                        return err(
                            p.span,
                            "abstract/override fields need inheritance, which is not supported",
                        );
                    }
                    if p.optional {
                        return err(
                            p.span,
                            "optional fields (`?:`) are not allowed: write `name: T | null`",
                        );
                    }
                    if p.definite {
                        return err(p.span, "`!:` is not allowed: give the field a value");
                    }
                    if p.declare || !p.decorators.is_empty() {
                        return err(p.span, "declare/decorated fields are not supported");
                    }
                    if matches!(p.accessibility, Some(TSAccessibility::Protected)) {
                        return err(
                            p.span,
                            "`protected` needs inheritance, which is not supported: use `private`",
                        );
                    }
                    if let Some(
                        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_),
                    ) = &p.value
                    {
                        return err(
                            p.span,
                            "function-valued fields are closures, which are not supported: write a method",
                        );
                    }
                    let Some(ta) = &p.type_annotation else {
                        return err(p.span, "a class field needs a type: `name: T`");
                    };
                    let t = self.resolve(&ta.type_annotation)?;
                    if let Ty::Null(inner) = &t {
                        if !inner.is_ptr() {
                            return err(
                                p.span,
                                "nullable number/boolean fields are not supported yet",
                            );
                        }
                    }
                    let n = k.name.to_string();
                    if fields.iter().any(|(f, _): &(String, Ty)| *f == n) {
                        return err(p.span, format!("duplicate field `{n}`"));
                    }
                    fields.push((n, t));
                    ro.push(p.readonly);
                    pv.push(matches!(p.accessibility, Some(TSAccessibility::Private)));
                }
                ClassElement::MethodDefinition(_) => {}
                ClassElement::StaticBlock(b) => {
                    return err(b.span, "static blocks are not supported");
                }
                ClassElement::AccessorProperty(a) => {
                    return err(a.span, "accessor fields are not supported");
                }
                ClassElement::TSIndexSignature(s) => {
                    return err(s.span, "index signatures are not supported");
                }
            }
        }
        self.structs[st].fields = fields;
        self.classes[ci].readonly = ro;
        self.classes[ci].private = pv;
        Ok(())
    }

    fn promise_of(&mut self, t: &'s TSType<'s>) -> R<Option<Ty>> {
        if let TSType::TSTypeReference(r) = t {
            if let TSTypeName::IdentifierReference(id) = &r.type_name {
                if id.name.as_str() == "Promise" {
                    let Some(ta) = &r.type_arguments else {
                        return err(r.span, "write `Promise<T>`");
                    };
                    if ta.params.len() != 1 {
                        return err(r.span, "write `Promise<T>`");
                    }
                    let inner = self.resolve(&ta.params[0])?;
                    if let Ty::Null(x) = &inner {
                        if !x.is_ptr() {
                            return err(r.span, "an async result cannot be a nullable number yet");
                        }
                    }
                    return Ok(Some(inner));
                }
            }
        }
        Ok(None)
    }

    fn fn_sig(&mut self, f: &'s Function<'s>) -> R<(Vec<Ty>, Ty, bool)> {
        if f.generator {
            return err(f.span, "generator functions are not supported");
        }
        if f.type_parameters.is_some() {
            return err(f.span, "generic functions are not supported yet");
        }
        if f.this_param.is_some() {
            return err(f.span, "`this` parameters are not supported");
        }
        let mut params = vec![];
        for prm in &f.params.items {
            let Some(ta) = &prm.type_annotation else {
                return err(prm.span, "parameter needs a type");
            };
            if prm.optional || prm.initializer.is_some() {
                return err(
                    prm.span,
                    "optional and default parameters are not supported",
                );
            }
            params.push(self.resolve(&ta.type_annotation)?);
        }
        if f.params.rest.is_some() {
            return err(f.span, "rest parameters are not supported");
        }
        let Some(rt) = &f.return_type else {
            return err(f.span, "function needs a return type");
        };
        let p = self.promise_of(&rt.type_annotation)?;
        let ret = match (f.r#async, p) {
            (true, Some(t)) => t,
            (true, None) => return err(rt.span, "an async function returns `Promise<T>`"),
            (false, Some(_)) => {
                return err(
                    rt.span,
                    "only an async function returns `Promise<T>`: add `async`",
                );
            }
            (false, None) => self.resolve(&rt.type_annotation)?,
        };
        Ok((params, ret, f.r#async))
    }

    fn decl_sig(&mut self, f: &'s Function<'s>) -> R<(Vec<Ty>, Ty, bool)> {
        let mut params = vec![];
        for prm in &f.params.items {
            let Some(ta) = &prm.type_annotation else {
                return err(prm.span, "parameter needs a type");
            };
            params.push(self.resolve(&ta.type_annotation)?);
        }
        let Some(rt) = &f.return_type else {
            return err(f.span, "host function needs a return type");
        };
        if let Some(t) = self.promise_of(&rt.type_annotation)? {
            return Ok((params, t, true));
        }
        let ret = self.resolve(&rt.type_annotation)?;
        Ok((params, ret, false))
    }

    fn begin_fn(&mut self, ret: &Ty, this: Option<usize>) {
        self.code.clear();
        self.locals.clear();
        self.labels.clear();
        self.scopes = vec![HashMap::new()];
        self.var_types.clear();
        self.ret = ret.clone();
        self.cur_class = this;
        self.in_ctor = false;
        self.asy = None;
        self.guarded = false;
    }

    fn bind(&mut self, name: &str, ty: Ty, idx: u32, mutable: bool) {
        self.var_types.insert(idx, ty.clone());
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name.to_string(), Local { ty, idx, mutable });
    }

    fn end_fn(&mut self) -> WFunction {
        self.e(I::End);
        let mut func = WFunction::new(self.locals.iter().map(|v| (1u32, *v)));
        for i in &self.code {
            func.instruction(i);
        }
        self.cur_class = None;
        self.asy = None;
        func
    }

    fn function(&mut self, f: &'s Function<'s>, sig: &FnSig, this: Option<usize>) -> R<WFunction> {
        self.begin_fn(&sig.ret, this);
        let mut idx = 0u32;
        if let Some(ci) = this {
            self.bind("this", Ty::Struct(self.classes[ci].st), 0, false);
            idx = 1;
        }
        for (prm, t) in f.params.items.iter().zip(&sig.params) {
            let BindingPattern::BindingIdentifier(b) = &prm.pattern else {
                return err(prm.span, "destructuring is not supported");
            };
            self.bind(b.name.as_str(), t.clone(), idx, false);
            idx += t.vals().len() as u32;
        }
        self.n_params = idx;
        let body = f.body.as_ref().unwrap();
        self.stmts(&body.statements)?;
        if sig.ret != Ty::Void {
            if !body.statements.iter().any(always_returns) {
                return err(f.span, "not every path returns a value");
            }
            self.e(I::Unreachable);
        }
        Ok(self.end_fn())
    }

    fn ctor(&mut self, ci: usize, c: &'s Class<'s>) -> R<WFunction> {
        let st = self.classes[ci].st;
        let cty = Ty::Struct(st);
        self.begin_fn(&cty, Some(ci));
        self.in_ctor = true;
        let ctor = c.body.body.iter().find_map(|el| match el {
            ClassElement::MethodDefinition(m) if m.kind == MethodDefinitionKind::Constructor => {
                Some(m)
            }
            _ => None,
        });
        let params = self.classes[ci].ctor_params.clone();
        let mut idx = 0u32;
        if let Some(m) = ctor {
            for (prm, t) in m.value.params.items.iter().zip(&params) {
                let BindingPattern::BindingIdentifier(b) = &prm.pattern else {
                    return err(prm.span, "destructuring is not supported");
                };
                self.bind(b.name.as_str(), t.clone(), idx, false);
                idx += t.vals().len() as u32;
            }
        }
        self.n_params = idx;
        let size = (8 * self.structs[st].fields.len() as u32).max(8);
        let tid = self.tid_of(&cty);
        let me = self.tmp(ValType::I32);
        self.e(I::I32Const(size as i32));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalTee(me));
        self.e(I::I32Const(0));
        self.e(I::I32Const(size as i32));
        self.e(I::MemoryFill(0));
        self.bind("this", cty.clone(), me, false);
        let mut assigned: Vec<String> = vec![];
        for el in &c.body.body {
            if let ClassElement::PropertyDefinition(p) = el {
                if let (PropertyKey::StaticIdentifier(k), Some(v)) = (&p.key, &p.value) {
                    let (off, ft) = self.field(&cty, k.name.as_str(), p.span)?;
                    self.e(I::LocalGet(me));
                    self.expr_as(v, &ft)?;
                    self.store(&ft, off);
                    assigned.push(k.name.to_string());
                }
            }
        }
        if let Some(m) = ctor {
            let body = m.value.body.as_ref().unwrap();
            for s in &body.statements {
                if let Statement::ExpressionStatement(es) = s {
                    if let Expression::AssignmentExpression(a) = &es.expression {
                        if let AssignmentTarget::StaticMemberExpression(sm) = &a.left {
                            if matches!(sm.object, Expression::ThisExpression(_)) {
                                assigned.push(sm.property.name.to_string());
                            }
                        }
                    }
                }
            }
            self.stmts(&body.statements)?;
        }
        for (n, _) in self.structs[st].fields.clone() {
            if !assigned.contains(&n) {
                return err(
                    c.span,
                    format!(
                        "field `{n}` of {} is never set: give it a value or assign `this.{n} = ...` in the constructor",
                        self.structs[st].name
                    ),
                );
            }
        }
        self.e(I::LocalGet(me));
        Ok(self.end_fn())
    }

    fn slot_for(&mut self, idx: u32, ty: &Ty) -> u32 {
        let a = self.asy.as_ref().unwrap();
        if let Some(f) = a.slots.get(&idx) {
            return *f;
        }
        let frame = a.frame;
        let fi = self.structs[frame].fields.len() as u32;
        match ty {
            Ty::Null(t) if !t.is_ptr() => {
                self.structs[frame]
                    .fields
                    .push((format!("$v{idx}"), (**t).clone()));
                self.structs[frame]
                    .fields
                    .push((format!("$v{idx}t"), Ty::Bool));
            }
            t => self.structs[frame]
                .fields
                .push((format!("$v{idx}"), t.clone())),
        }
        self.asy.as_mut().unwrap().slots.insert(idx, fi);
        fi
    }

    fn store_vt(&mut self, v: ValType, off: u32) {
        match v {
            ValType::I64 => self.e(I::I64Store(ma(off, 3))),
            ValType::F64 => self.e(I::F64Store(ma(off, 3))),
            _ => self.e(I::I32Store(ma(off, 2))),
        }
    }

    fn load_vt(&mut self, v: ValType, off: u32) {
        match v {
            ValType::I64 => self.e(I::I64Load(ma(off, 3))),
            ValType::F64 => self.e(I::F64Load(ma(off, 3))),
            _ => self.e(I::I32Load(ma(off, 2))),
        }
    }

    fn visible(&self) -> Vec<(u32, Ty)> {
        let mut out: Vec<(u32, Ty)> = vec![];
        for sc in &self.scopes {
            for l in sc.values() {
                if out.iter().any(|(i, _)| *i == l.idx) {
                    continue;
                }
                if let Some(t) = self.var_types.get(&l.idx) {
                    if !t.vals().is_empty() {
                        out.push((l.idx, t.clone()));
                    }
                }
            }
        }
        out.sort_by_key(|x| x.0);
        out
    }

    fn spill(&mut self, restore: bool) {
        let fp = self.asy.as_ref().unwrap().fp;
        for (idx, t) in self.visible() {
            let fi = self.slot_for(idx, &t);
            for (k, v) in t.vals().into_iter().enumerate() {
                let off = 8 * (fi + k as u32);
                self.e(I::LocalGet(fp));
                if restore {
                    self.load_vt(v, off);
                    self.e(I::LocalSet(idx + k as u32));
                } else {
                    self.e(I::LocalGet(idx + k as u32));
                    self.store_vt(v, off);
                }
            }
        }
    }

    fn set_state(&mut self, k: i64) {
        let fp = self.asy.as_ref().unwrap().fp;
        self.e(I::LocalGet(fp));
        self.e(I::I64Const(k));
        self.e(I::I64Store(ma(0, 3)));
    }

    fn rs_zero(&mut self) {
        let rs = self.asy.as_ref().unwrap().rs;
        self.e(I::LocalGet(rs));
        self.e(I::I64Eqz);
    }

    fn in_range(&mut self, lo: i64, n: i64) {
        if n == 0 {
            self.e(I::I32Const(0));
            return;
        }
        let rs = self.asy.as_ref().unwrap().rs;
        self.e(I::LocalGet(rs));
        self.e(I::I64Const(lo));
        self.e(I::I64GeS);
        self.e(I::LocalGet(rs));
        self.e(I::I64Const(lo + n - 1));
        self.e(I::I64LeS);
        self.e(I::I32And);
    }

    fn next_state(&self) -> i64 {
        self.asy.as_ref().map(|a| a.next).unwrap_or(0)
    }

    fn rewind_cond(&mut self, lo: i64, n: i64, normal: impl FnOnce(&mut Self) -> R<()>) -> R<()> {
        self.rs_zero();
        self.e(I::If(BlockType::Result(ValType::I32)));
        self.labels.push(Label::Other);
        normal(self)?;
        self.e(I::Else);
        self.in_range(lo, n);
        self.labels.pop();
        self.e(I::End);
        Ok(())
    }

    fn guard_open(&mut self) {
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
        self.labels.push(Label::Other);
        self.guarded = true;
    }

    fn guard_close(&mut self) {
        self.guarded = false;
        self.labels.pop();
        self.e(I::End);
    }

    fn async_body(
        &mut self,
        f: &'s Function<'s>,
        sig: &FnSig,
        this: Option<usize>,
        frame: usize,
    ) -> R<WFunction> {
        self.begin_fn(&sig.ret, this);
        self.n_params = 1;
        let rs = self.tmp(ValType::I64);
        self.asy = Some(AsyncCx {
            frame,
            fp: 0,
            rs,
            next: 1,
            slots: HashMap::new(),
        });
        let mut plist = vec![];
        if let Some(ci) = this {
            let t = Ty::Struct(self.classes[ci].st);
            let idx = self.new_local(&t);
            self.bind("this", t.clone(), idx, false);
            plist.push((idx, t));
        }
        for (prm, t) in f.params.items.iter().zip(&sig.params) {
            let BindingPattern::BindingIdentifier(b) = &prm.pattern else {
                return err(prm.span, "destructuring is not supported");
            };
            let idx = self.new_local(t);
            self.bind(b.name.as_str(), t.clone(), idx, false);
            plist.push((idx, t.clone()));
        }
        for (idx, t) in &plist {
            self.slot_for(*idx, t);
        }
        self.e(I::LocalGet(0));
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::LocalSet(rs));
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
        for (idx, t) in plist {
            let fi = self.slot_for(idx, &t);
            for (k, v) in t.vals().into_iter().enumerate() {
                self.e(I::LocalGet(0));
                self.load_vt(v, 8 * (fi + k as u32));
                self.e(I::LocalSet(idx + k as u32));
            }
        }
        self.e(I::End);
        let body = f.body.as_ref().unwrap();
        self.stmts(&body.statements)?;
        if sig.ret != Ty::Void {
            if !body.statements.iter().any(always_returns) {
                return err(f.span, "not every path returns a value");
            }
            self.e(I::Unreachable);
        } else {
            self.set_state(-1);
        }
        Ok(self.end_fn())
    }

    fn async_start(&mut self, sig: &FnSig, frame: usize, this: Option<usize>) -> WFunction {
        self.begin_fn(&Ty::Void, None);
        let mut ps: Vec<Ty> = vec![];
        if let Some(ci) = this {
            ps.push(Ty::Struct(self.classes[ci].st));
        }
        ps.extend(sig.params.iter().cloned());
        self.n_params = ps.iter().map(|t| t.vals().len() as u32).sum();
        let fp = self.tmp(ValType::I32);
        let size = 8 * self.structs[frame].fields.len() as i32;
        let tid = self.tid_of(&Ty::Struct(frame));
        self.e(I::I32Const(size));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalTee(fp));
        self.e(I::I32Const(0));
        self.e(I::I32Const(size));
        self.e(I::MemoryFill(0));
        let mut fi = 2u32;
        let mut li = 0u32;
        for t in &ps {
            let vs = t.vals();
            for (k, v) in vs.iter().enumerate() {
                self.e(I::LocalGet(fp));
                self.e(I::LocalGet(li + k as u32));
                self.store_vt(*v, 8 * (fi + k as u32));
            }
            li += vs.len() as u32;
            fi += vs.len() as u32;
        }
        let Some(AsyncSig::App { body, .. }) = &sig.asy else {
            unreachable!()
        };
        self.e(I::LocalGet(fp));
        self.e(I::Call(*body));
        self.e(I::LocalGet(fp));
        self.end_fn()
    }

    fn await_value(&mut self, a: &'s AwaitExpression<'s>) -> R<Ty> {
        if self.asy.is_none() {
            return err(a.span, "await is only allowed inside an async function");
        }
        if self.await_span != Some(a.span) {
            return err(
                a.span,
                "await must be the whole value of a statement: `const x = await f(...)`, `x = await f(...)`, `await f(...);` or `return await f(...);`",
            );
        }
        self.await_span = None;
        if !self.stage_scope.is_empty() {
            return err(a.span, "await is not allowed inside a stage");
        }
        let Expression::CallExpression(c) = unparen(&a.argument) else {
            return err(
                a.span,
                "await takes a direct call of an async function: `await f(...)`",
            );
        };
        let mut args = vec![];
        for x in &c.arguments {
            match x.as_expression() {
                Some(e) => args.push(e),
                None => return err(c.span, "spread is not supported"),
            }
        }
        let callee = unparen(&c.callee);
        let (sig, this_obj, name): (FnSig, Option<(&'s Expression<'s>, Ty)>, String) = match callee
        {
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                match self.host_fns.get(n).or_else(|| self.fns.get(n)) {
                    Some(s) => (s.clone(), None, n.to_string()),
                    None => return err(id.span, format!("unknown function `{n}`")),
                }
            }
            Expression::StaticMemberExpression(m) => {
                let ot = self.expr_type_of_code(&m.object)?;
                let Some(ci) = self.class_of(&ot) else {
                    return err(
                        m.span,
                        format!(
                            "{} has no async method `{}`",
                            self.ty_name(&ot),
                            m.property.name
                        ),
                    );
                };
                let mname = m.property.name.as_str();
                let Some(md) = self.classes[ci].methods.iter().find(|x| x.name == mname) else {
                    return err(
                        m.span,
                        format!("{} has no method `{mname}`", self.ty_name(&ot)),
                    );
                };
                if md.private && self.cur_class != Some(ci) {
                    return err(
                        m.span,
                        format!("`{mname}` is private to {}", self.ty_name(&ot)),
                    );
                }
                (md.sig.clone(), Some((&m.object, ot)), mname.to_string())
            }
            _ => {
                return err(
                    c.span,
                    "await takes a direct call of an async function: `await f(...)`",
                );
            }
        };
        let Some(asig) = sig.asy.clone() else {
            return err(
                c.span,
                format!("`{name}` is not async: call it without `await`"),
            );
        };
        if args.len() != sig.params.len() {
            return err(
                c.span,
                format!("`{name}` takes {} argument(s)", sig.params.len()),
            );
        }
        let (fp, rs, k) = {
            let x = self.asy.as_mut().unwrap();
            let k = x.next;
            x.next += 1;
            (x.fp, x.rs, k)
        };
        let sub_off = match &asig {
            AsyncSig::App { frame, .. } => {
                let fr = self.asy.as_ref().unwrap().frame;
                let fi = self.structs[fr].fields.len() as u32;
                self.structs[fr]
                    .fields
                    .push((format!("$sub{k}"), Ty::Null(Box::new(Ty::Struct(*frame)))));
                8 * fi
            }
            AsyncSig::Host { .. } => 0,
        };
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
        self.labels.push(Label::Other);
        if let Some((o, t)) = &this_obj {
            self.expr_as(o, &t.clone())?;
        }
        for (x, p) in args.iter().zip(&sig.params) {
            self.expr_as(x, p)?;
        }
        self.e(I::Call(sig.idx));
        match &asig {
            AsyncSig::Host { .. } => {
                self.e(I::I32Eqz);
            }
            AsyncSig::App { .. } => {
                let sub = self.tmp(ValType::I32);
                self.e(I::LocalSet(sub));
                self.e(I::LocalGet(fp));
                self.e(I::LocalGet(sub));
                self.e(I::I32Store(ma(sub_off, 2)));
                self.e(I::LocalGet(sub));
                self.e(I::I64Load(ma(0, 3)));
                self.e(I::I64Const(-1));
                self.e(I::I64Ne);
            }
        }
        self.e(I::If(BlockType::Empty));
        self.spill(false);
        self.set_state(k);
        self.e(I::Return);
        self.e(I::End);
        self.e(I::Else);
        self.spill(true);
        self.e(I::I64Const(0));
        self.e(I::LocalSet(rs));
        if let AsyncSig::App { body, .. } = &asig {
            self.e(I::LocalGet(fp));
            self.e(I::I32Load(ma(sub_off, 2)));
            self.e(I::Call(*body));
            self.e(I::LocalGet(fp));
            self.e(I::I32Load(ma(sub_off, 2)));
            self.e(I::I64Load(ma(0, 3)));
            self.e(I::I64Const(-1));
            self.e(I::I64Ne);
            self.e(I::If(BlockType::Empty));
            self.set_state(k);
            self.e(I::Return);
            self.e(I::End);
        }
        self.labels.pop();
        self.e(I::End);
        match &asig {
            AsyncSig::Host { result } => self.e(I::Call(*result)),
            AsyncSig::App { .. } => {
                if sig.ret != Ty::Void {
                    self.e(I::LocalGet(fp));
                    self.e(I::I32Load(ma(sub_off, 2)));
                    self.load(&sig.ret.clone(), 8);
                }
            }
        }
        Ok(sig.ret)
    }

    fn new_expr(&mut self, x: &'s NewExpression<'s>) -> R<Ty> {
        let Expression::Identifier(id) = &x.callee else {
            return err(x.span, "`new` needs a class name");
        };
        let name = id.name.as_str();
        let Some(st) = self
            .structs
            .iter()
            .position(|s| s.name == name && s.cls.is_some())
        else {
            return err(x.span, format!("`{name}` is not a class"));
        };
        if x.type_arguments.is_some() {
            return err(x.span, "classes have no type parameters");
        }
        let ci = self.structs[st].cls.unwrap();
        let params = self.classes[ci].ctor_params.clone();
        if x.arguments.len() != params.len() {
            return err(
                x.span,
                format!("`new {name}` takes {} argument(s)", params.len()),
            );
        }
        for (a, p) in x.arguments.iter().zip(&params) {
            let Some(e) = a.as_expression() else {
                return err(x.span, "spread arguments are not supported");
            };
            self.expr_as(e, p)?;
        }
        self.e(I::Call(self.classes[ci].ctor));
        Ok(Ty::Struct(st))
    }

    fn class_of(&self, t: &Ty) -> Option<usize> {
        match t {
            Ty::Struct(i) => self.structs[*i].cls,
            _ => None,
        }
    }

    fn must_use(&self, t: &Ty) -> Option<String> {
        let u = match t {
            Ty::Union(u) | Ty::Variant(u, _) => *u,
            _ => return None,
        };
        if self.unions[u].variants.iter().any(|v| v.kind == "err") {
            Some(self.unions[u].name.clone())
        } else {
            None
        }
    }

    fn stmts(&mut self, ss: &'s [Statement<'s>]) -> R<()> {
        self.scopes.push(HashMap::new());
        let group = self.asy.is_some() && !self.guarded;
        let mut open = false;
        for s in ss {
            if group {
                let n = count_awaits(s);
                if n == 0 && !open {
                    self.guard_open();
                    open = true;
                } else if n > 0 && open {
                    self.guard_close();
                    open = false;
                }
            }
            self.stmt(s)?;
            if let Statement::IfStatement(i) = s {
                if i.alternate.is_none() && jumps_out(&i.consequent) {
                    let mut names = vec![];
                    if or_isnull(&i.test, &mut names) {
                        self.narrow_null(&names);
                    }
                    if let Some((n, k, eq)) = kind_test(&i.test) {
                        self.narrow_kind(n, &k, !eq);
                    }
                }
            }
        }
        if open {
            self.guard_close();
        }
        self.scopes.pop();
        Ok(())
    }

    fn narrow_kind(&mut self, name: &str, kind: &str, to_it: bool) {
        let Some(l) = self.lookup(name).cloned() else {
            return;
        };
        if l.mutable {
            return;
        }
        let u = match l.ty {
            Ty::Union(u) => u,
            _ => return,
        };
        let Some(v) = self.unions[u].variants.iter().position(|x| x.kind == kind) else {
            return;
        };
        let target = if to_it {
            Some(v)
        } else if self.unions[u].variants.len() == 2 {
            Some(1 - v)
        } else {
            None
        };
        if let Some(t) = target {
            let nl = Local {
                ty: Ty::Variant(u, t),
                ..l
            };
            self.scopes.last_mut().unwrap().insert(name.to_string(), nl);
        }
    }

    fn label_depth(&self, want: Label, span: Span) -> R<u32> {
        match self.labels.iter().rev().position(|l| *l == want) {
            Some(d) => {
                if want != Label::Stage
                    && self.labels.iter().rev().take(d).any(|l| *l == Label::Stage)
                {
                    return err(
                        span,
                        "break/continue cannot leave a stage: use `break stage`",
                    );
                }
                Ok(d as u32)
            }
            None => err(span, "break/continue outside a loop"),
        }
    }

    fn cond(&mut self, e: &'s Expression<'s>) -> R<()> {
        let t = self.expr(e, Some(&Ty::Bool))?;
        if t != Ty::Bool {
            return err(
                e.span(),
                format!(
                    "condition must be boolean, got {} (no truthiness)",
                    self.ty_name(&t)
                ),
            );
        }
        Ok(())
    }

    fn stmt(&mut self, s: &'s Statement<'s>) -> R<()> {
        if self.asy.is_some() && !self.guarded && count_awaits(s) == 0 {
            self.guard_open();
            let r = self.stmt_inner(s);
            self.guard_close();
            return r;
        }
        if self.asy.is_some() && is_await_stmt(s) {
            let lo = self.next_state();
            let n = count_awaits(s);
            self.rs_zero();
            self.in_range(lo, n);
            self.e(I::I32Or);
            self.e(I::If(BlockType::Empty));
            self.labels.push(Label::Other);
            let r = self.stmt_inner(s);
            self.labels.pop();
            self.e(I::End);
            return r;
        }
        self.stmt_inner(s)
    }

    fn stmt_inner(&mut self, s: &'s Statement<'s>) -> R<()> {
        let nawait = if self.asy.is_some() {
            count_awaits(s)
        } else {
            0
        };
        match s {
            Statement::BlockStatement(b) => self.stmts(&b.body),
            Statement::EmptyStatement(_) => Ok(()),
            Statement::VariableDeclaration(v) => self.var_decl(v),
            Statement::ExpressionStatement(es) => self.expr_stmt(&es.expression),
            Statement::ReturnStatement(r) => {
                if !self.stage_scope.is_empty() {
                    return err(
                        r.span,
                        "return is not allowed inside a stage: set a value and `break stage`",
                    );
                }
                if self.in_ctor {
                    return err(r.span, "a constructor does not return: it makes `this`");
                }
                let rt = self.ret.clone();
                if let Some(Expression::AwaitExpression(a)) = &r.argument {
                    self.await_span = Some(a.span);
                }
                let fp = self.asy.as_ref().map(|a| a.fp);
                if let (Some(fp), Some(_)) = (fp, &r.argument) {
                    self.e(I::LocalGet(fp));
                }
                match (&r.argument, &rt) {
                    (None, Ty::Void) => {}
                    (None, _) => return err(r.span, "missing return value"),
                    (Some(a), Ty::Void) => return err(a.span(), "void function returns a value"),
                    (Some(a), rt) => self.expr_as(a, rt)?,
                }
                if fp.is_some() {
                    if r.argument.is_some() {
                        self.store(&rt, 8);
                    }
                    self.set_state(-1);
                }
                self.e(I::Return);
                Ok(())
            }
            Statement::IfStatement(i) => {
                if nawait > 0 {
                    let lo = self.next_state();
                    let nthen = count_awaits(&i.consequent);
                    self.rewind_cond(lo, nthen, |me| me.cond(&i.test))?;
                } else {
                    self.cond(&i.test)?;
                }
                self.e(I::If(BlockType::Empty));
                self.labels.push(Label::Other);
                let mut nn = vec![];
                and_nonnull(&i.test, &mut nn);
                self.scopes.push(HashMap::new());
                self.narrow_null(&nn);
                if let Some((n, k, eq)) = kind_test(&i.test) {
                    self.narrow_kind(n, &k, eq);
                }
                self.stmt(&i.consequent)?;
                self.scopes.pop();
                if let Some(alt) = &i.alternate {
                    self.e(I::Else);
                    let mut isn = vec![];
                    self.scopes.push(HashMap::new());
                    if or_isnull(&i.test, &mut isn) {
                        self.narrow_null(&isn);
                    }
                    if let Some((n, k, eq)) = kind_test(&i.test) {
                        self.narrow_kind(n, &k, !eq);
                    }
                    self.stmt(alt)?;
                    self.scopes.pop();
                }
                self.labels.pop();
                self.e(I::End);
                Ok(())
            }
            Statement::WhileStatement(w) => {
                self.e(I::Block(BlockType::Empty));
                self.labels.push(Label::Break);
                self.e(I::Loop(BlockType::Empty));
                self.labels.push(Label::Continue);
                if nawait > 0 {
                    self.rs_zero();
                    self.e(I::If(BlockType::Result(ValType::I32)));
                    self.cond(&w.test)?;
                    self.e(I::Else);
                    self.e(I::I32Const(1));
                    self.e(I::End);
                } else {
                    self.cond(&w.test)?;
                }
                self.e(I::I32Eqz);
                self.e(I::BrIf(1));
                self.stmt(&w.body)?;
                self.e(I::Br(0));
                self.labels.pop();
                self.e(I::End);
                self.labels.pop();
                self.e(I::End);
                Ok(())
            }
            Statement::ForStatement(f) => {
                self.scopes.push(HashMap::new());
                if nawait > 0 && f.init.is_some() {
                    self.guard_open();
                }
                match &f.init {
                    None => {}
                    Some(ForStatementInit::VariableDeclaration(v)) => self.var_decl(v)?,
                    Some(other) => {
                        let e = other.as_expression().unwrap();
                        self.expr_stmt(e)?
                    }
                }
                if nawait > 0 && f.init.is_some() {
                    self.guard_close();
                }
                self.e(I::Block(BlockType::Empty));
                self.labels.push(Label::Break);
                self.e(I::Loop(BlockType::Empty));
                self.labels.push(Label::Other);
                if let Some(t) = &f.test {
                    if nawait > 0 {
                        self.rs_zero();
                        self.e(I::If(BlockType::Result(ValType::I32)));
                        self.cond(t)?;
                        self.e(I::Else);
                        self.e(I::I32Const(1));
                        self.e(I::End);
                    } else {
                        self.cond(t)?;
                    }
                    self.e(I::I32Eqz);
                    self.e(I::BrIf(1));
                }
                self.e(I::Block(BlockType::Empty));
                self.labels.push(Label::Continue);
                self.stmt(&f.body)?;
                self.labels.pop();
                self.e(I::End);
                if let Some(u) = &f.update {
                    self.expr_stmt(u)?;
                }
                self.e(I::Br(0));
                self.labels.pop();
                self.e(I::End);
                self.labels.pop();
                self.e(I::End);
                self.scopes.pop();
                Ok(())
            }
            Statement::BreakStatement(b) => {
                if let Some(l) = &b.label {
                    if l.name.as_str() != "stage" {
                        return err(b.span, "only `break stage` is supported");
                    }
                    let d = self.label_depth(Label::Stage, b.span)?;
                    self.e(I::Br(d));
                    return Ok(());
                }
                let d = self.label_depth(Label::Break, b.span)?;
                self.e(I::Br(d));
                Ok(())
            }
            Statement::ContinueStatement(c) => {
                if c.label.is_some() {
                    return err(c.span, "labels are not supported");
                }
                let d = self.label_depth(Label::Continue, c.span)?;
                self.e(I::Br(d));
                Ok(())
            }
            Statement::SwitchStatement(sw) => self.switch(sw),
            Statement::LabeledStatement(ls) if ls.label.name.as_str() == "stage" => {
                let Statement::BlockStatement(b) = &ls.body else {
                    return err(ls.span, "`stage:` needs a block: `stage: { ... }`");
                };
                if nawait > 0 {
                    return err(ls.span, "await is not allowed inside a stage");
                }
                let prev = self.tmp(ValType::I32);
                let mark = self.tmp(ValType::I32);
                self.e(I::GlobalGet(G_STAGE));
                self.e(I::LocalSet(prev));
                self.e(I::GlobalGet(G_HEAP));
                self.e(I::I32Const(7));
                self.e(I::I32Add);
                self.e(I::I32Const(-8));
                self.e(I::I32And);
                self.e(I::LocalTee(mark));
                self.e(I::GlobalSet(G_HEAP));
                self.e(I::LocalGet(mark));
                self.e(I::GlobalSet(G_STAGE));
                self.e(I::Block(BlockType::Empty));
                self.labels.push(Label::Stage);
                self.stage_scope.push(self.scopes.len());
                self.stmts(&b.body)?;
                self.stage_scope.pop();
                self.labels.pop();
                self.e(I::End);
                self.e(I::LocalGet(mark));
                self.e(I::GlobalSet(G_HEAP));
                self.e(I::LocalGet(prev));
                self.e(I::GlobalSet(G_STAGE));
                Ok(())
            }
            Statement::LabeledStatement(ls) => err(ls.span, "only the `stage:` label is supported"),
            Statement::FunctionDeclaration(f) => {
                err(f.span, "nested functions are not supported yet")
            }
            Statement::ThrowStatement(t) => err(t.span, "throw is not supported"),
            Statement::TryStatement(t) => err(t.span, "try is not supported"),
            Statement::ForOfStatement(f) => err(f.span, "for-of is not supported yet"),
            Statement::ForInStatement(f) => err(f.span, "for-in is not allowed"),
            Statement::DoWhileStatement(d) => err(d.span, "do-while is not supported yet"),
            other => err(other.span(), "statement not supported"),
        }
    }

    fn switch(&mut self, sw: &'s SwitchStatement<'s>) -> R<()> {
        let disc = unparen(&sw.discriminant);
        let Expression::StaticMemberExpression(m) = disc else {
            return err(sw.span, "switch only works on `x.kind` of a union");
        };
        if m.property.name.as_str() != "kind" {
            return err(sw.span, "switch only works on `x.kind` of a union");
        }
        let Some(name) = ident_of(&m.object) else {
            return err(
                m.span,
                "switch on `name.kind` where name is a const or parameter",
            );
        };
        let Some(l) = self.lookup(name).cloned() else {
            return err(m.span, format!("unknown `{name}`"));
        };
        let Ty::Union(u) = l.ty else {
            return err(
                m.span,
                format!("`{name}` is {}, not a union", self.ty_name(&l.ty)),
            );
        };
        if l.mutable {
            return err(
                m.span,
                "switch on `.kind` needs a const or a parameter, so it can narrow",
            );
        }
        let tag = self.tmp(ValType::I32);
        self.e(I::LocalGet(l.idx));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(tag));
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Break);
        let mut seen: Vec<usize> = vec![];
        let mut group: Vec<usize> = vec![];
        let mut has_default = false;
        for c in &sw.cases {
            match &c.test {
                None => {
                    if !group.is_empty() {
                        return err(c.span, "default cannot share a body with cases");
                    }
                    has_default = true;
                }
                Some(t) => {
                    let Expression::StringLiteral(s) = unparen(t) else {
                        return err(t.span(), "case must be a string literal kind");
                    };
                    let k = s.value.as_str().unwrap_or("");
                    let Some(v) = self.unions[u].variants.iter().position(|x| x.kind == k) else {
                        return err(
                            t.span(),
                            format!("\"{k}\" is not a kind of {}", self.unions[u].name),
                        );
                    };
                    if seen.contains(&v) {
                        return err(t.span(), format!("case \"{k}\" appears twice"));
                    }
                    seen.push(v);
                    group.push(v);
                }
            }
            if c.consequent.is_empty() {
                continue;
            }
            let last = c.consequent.last().unwrap();
            if !jumps_out(last) {
                return err(c.span, "each case must end with break, return or continue");
            }
            let case_n: i64 = c.consequent.iter().map(count_awaits).sum();
            let sw_n = if self.asy.is_some() {
                count_awaits_switch(sw)
            } else {
                0
            };
            if sw_n > 0 {
                self.rs_zero();
                self.e(I::If(BlockType::Result(ValType::I32)));
                self.labels.push(Label::Other);
            }
            if has_default {
                self.e(I::I32Const(1));
            } else {
                for (n, v) in group.iter().enumerate() {
                    self.e(I::LocalGet(tag));
                    self.e(I::I32Const(*v as i32));
                    self.e(I::I32Eq);
                    if n > 0 {
                        self.e(I::I32Or);
                    }
                }
            }
            if sw_n > 0 {
                let lo = self.next_state();
                self.e(I::Else);
                self.in_range(lo, case_n);
                self.labels.pop();
                self.e(I::End);
            }
            self.e(I::If(BlockType::Empty));
            self.labels.push(Label::Other);
            self.scopes.push(HashMap::new());
            if group.len() == 1 {
                let nl = Local {
                    ty: Ty::Variant(u, group[0]),
                    ..l.clone()
                };
                self.scopes.last_mut().unwrap().insert(name.to_string(), nl);
            }
            self.stmts(&c.consequent)?;
            self.scopes.pop();
            self.labels.pop();
            self.e(I::End);
            group.clear();
        }
        if !group.is_empty() {
            return err(sw.span, "trailing case without a body");
        }
        if !has_default && seen.len() != self.unions[u].variants.len() {
            let missing: Vec<String> = self.unions[u]
                .variants
                .iter()
                .enumerate()
                .filter(|(i, _)| !seen.contains(i))
                .map(|(_, v)| format!("\"{}\"", v.kind))
                .collect();
            return err(
                sw.span,
                format!("switch is not exhaustive: missing {}", missing.join(", ")),
            );
        }
        self.labels.pop();
        self.e(I::End);
        Ok(())
    }

    fn var_decl(&mut self, v: &'s VariableDeclaration<'s>) -> R<()> {
        let mutable = match v.kind {
            VariableDeclarationKind::Let => true,
            VariableDeclarationKind::Const => false,
            _ => return err(v.span, "use let or const"),
        };
        for d in &v.declarations {
            let BindingPattern::BindingIdentifier(b) = &d.id else {
                return err(d.span, "destructuring is not supported");
            };
            let Some(init) = &d.init else {
                return err(d.span, "a variable needs an initial value");
            };
            if let Expression::AwaitExpression(a) = init {
                self.await_span = Some(a.span);
            }
            let ty = match &d.type_annotation {
                Some(ta) => {
                    let t = self.resolve(&ta.type_annotation)?;
                    self.expr_as(init, &t)?;
                    t
                }
                None => {
                    let t = self.expr(init, None)?;
                    match t {
                        Ty::NullLit => {
                            return err(d.span, "`null` needs a type: `let x: T | null = null`");
                        }
                        Ty::Void => return err(d.span, "void value"),
                        Ty::Variant(u, _) if mutable => Ty::Union(u),
                        t => t,
                    }
                }
            };
            let idx = self.new_local(&ty);
            let n = ty.vals().len() as u32;
            for k in (0..n).rev() {
                self.e(I::LocalSet(idx + k));
            }
            let decl = match (&ty, mutable) {
                (Ty::Variant(u, _), _) => Ty::Union(*u),
                (t, _) => t.clone(),
            };
            self.var_types.insert(idx, decl);
            self.scopes
                .last_mut()
                .unwrap()
                .insert(b.name.to_string(), Local { ty, idx, mutable });
        }
        Ok(())
    }

    fn expr_stmt(&mut self, e: &'s Expression<'s>) -> R<()> {
        match unparen(e) {
            Expression::AssignmentExpression(a) => self.assign(a),
            Expression::UpdateExpression(u) => {
                let op = if u.operator == UpdateOperator::Increment {
                    BinaryOperator::Addition
                } else {
                    BinaryOperator::Subtraction
                };
                self.rmw(&u.argument, Some(op), None, u.span)
            }
            Expression::SequenceExpression(s) => {
                for x in &s.expressions {
                    self.expr_stmt(x)?;
                }
                Ok(())
            }
            Expression::CallExpression(_) | Expression::AwaitExpression(_) => {
                if let Expression::AwaitExpression(a) = unparen(e) {
                    self.await_span = Some(a.span);
                }
                let t = self.expr(e, None)?;
                if let Some(n) = self.must_use(&t) {
                    return err(
                        e.span(),
                        format!(
                            "this {n} may be an error and is ignored: handle it (`switch (r.kind)` or `if (r.kind === \"err\")`)"
                        ),
                    );
                }
                for _ in t.vals() {
                    self.e(I::Drop);
                }
                Ok(())
            }
            other => err(other.span(), "this expression does nothing as a statement"),
        }
    }

    fn assign(&mut self, a: &'s AssignmentExpression<'s>) -> R<()> {
        let op = match a.operator {
            AssignmentOperator::Assign => None,
            AssignmentOperator::Addition => Some(BinaryOperator::Addition),
            AssignmentOperator::Subtraction => Some(BinaryOperator::Subtraction),
            AssignmentOperator::Multiplication => Some(BinaryOperator::Multiplication),
            AssignmentOperator::Division => Some(BinaryOperator::Division),
            AssignmentOperator::Remainder => Some(BinaryOperator::Remainder),
            AssignmentOperator::BitwiseAnd => Some(BinaryOperator::BitwiseAnd),
            AssignmentOperator::BitwiseOR => Some(BinaryOperator::BitwiseOR),
            AssignmentOperator::BitwiseXOR => Some(BinaryOperator::BitwiseXOR),
            AssignmentOperator::ShiftLeft => Some(BinaryOperator::ShiftLeft),
            AssignmentOperator::ShiftRight => Some(BinaryOperator::ShiftRight),
            _ => return err(a.span, "this assignment operator is not supported"),
        };
        let target = match &a.left {
            AssignmentTarget::AssignmentTargetIdentifier(_)
            | AssignmentTarget::StaticMemberExpression(_)
            | AssignmentTarget::ComputedMemberExpression(_) => {
                a.left.as_simple_assignment_target().unwrap()
            }
            _ => return err(a.span, "destructuring assignment is not supported"),
        };
        if let Expression::AwaitExpression(w) = &a.right {
            if !matches!(a.left, AssignmentTarget::AssignmentTargetIdentifier(_)) || op.is_some() {
                return err(
                    w.span,
                    "await can only be assigned to a plain variable: `x = await f(...)`",
                );
            }
            self.await_span = Some(w.span);
        }
        self.rmw(target, op, Some(&a.right), a.span)
    }

    fn rmw(
        &mut self,
        target: &'s SimpleAssignmentTarget<'s>,
        op: Option<BinaryOperator>,
        rhs: Option<&'s Expression<'s>>,
        span: Span,
    ) -> R<()> {
        match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                let n = id.name.as_str();
                let Some(l) = self.lookup(n).cloned() else {
                    return err(id.span, format!("unknown `{n}`"));
                };
                if !l.mutable {
                    return err(id.span, format!("`{n}` is const or a parameter"));
                }
                if let Some(&b) = self.stage_scope.last() {
                    let depth = self.scopes.iter().rposition(|s| s.contains_key(n)).unwrap();
                    let ptr = l.ty.is_ptr() || matches!(&l.ty, Ty::Null(x) if x.is_ptr());
                    if depth < b && ptr {
                        return err(
                            id.span,
                            format!(
                                "`{n}` lives outside this stage: a value made inside a stage cannot be kept in it"
                            ),
                        );
                    }
                }
                let declared = l.ty.clone();
                match op {
                    None => self.expr_as(rhs.unwrap(), &declared)?,
                    Some(o) => {
                        for k in 0..declared.vals().len() as u32 {
                            self.e(I::LocalGet(l.idx + k));
                        }
                        self.arith_rhs(o, &declared, rhs, span)?;
                    }
                }
                for k in (0..declared.vals().len() as u32).rev() {
                    self.e(I::LocalSet(l.idx + k));
                }
                Ok(())
            }
            SimpleAssignmentTarget::StaticMemberExpression(m) => {
                let ot = self.expr(&m.object, None)?;
                let fname = m.property.name.as_str();
                if let Some(ci) = self.class_of(&ot) {
                    let st = self.classes[ci].st;
                    if let Some(p) = self.structs[st].fields.iter().position(|(n, _)| n == fname) {
                        let on_this = matches!(m.object, Expression::ThisExpression(_));
                        if self.classes[ci].readonly[p]
                            && !(self.in_ctor && on_this && self.cur_class == Some(ci))
                        {
                            return err(
                                m.span,
                                format!("`{fname}` is readonly: it is set only in the constructor"),
                            );
                        }
                        if self.classes[ci].private[p] && self.cur_class != Some(ci) {
                            return err(
                                m.span,
                                format!("`{fname}` is private to {}", self.ty_name(&ot)),
                            );
                        }
                    }
                }
                let (off, ft) = self.field(&ot, fname, m.span)?;
                let addr = self.tmp(ValType::I32);
                self.e(I::LocalSet(addr));
                self.e(I::LocalGet(addr));
                if let Some(o) = op {
                    self.e(I::LocalGet(addr));
                    self.load(&ft, off);
                    self.arith_rhs(o, &ft, rhs, span)?;
                } else {
                    self.expr_as(rhs.unwrap(), &ft)?;
                    self.barrier(&ft, addr);
                }
                self.store(&ft, off);
                Ok(())
            }
            SimpleAssignmentTarget::ComputedMemberExpression(c) => {
                let at = self.expr(&c.object, None)?;
                let Ty::Array(el) = at else {
                    return err(c.span, format!("cannot index {}", self.ty_name(&at)));
                };
                let el = *el;
                let arr = self.tmp(ValType::I32);
                self.e(I::LocalSet(arr));
                self.expr_as(&c.expression, &Ty::I64)?;
                let ix = self.tmp(ValType::I64);
                self.e(I::LocalSet(ix));
                self.e(I::LocalGet(ix));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I64ExtendI32U);
                self.e(I::I64GeU);
                self.e(I::If(BlockType::Empty));
                self.e(I::Unreachable);
                self.e(I::End);
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(8, 2)));
                self.e(I::LocalGet(ix));
                self.e(I::I32WrapI64);
                self.e(I::I32Const(el.elem_shift() as i32));
                self.e(I::I32Shl);
                self.e(I::I32Add);
                let addr = self.tmp(ValType::I32);
                self.e(I::LocalTee(addr));
                if let Some(o) = op {
                    self.e(I::LocalGet(addr));
                    self.load(&el, 0);
                    self.arith_rhs(o, &el, rhs, span)?;
                } else {
                    self.expr_as(rhs.unwrap(), &el)?;
                    self.barrier(&el, addr);
                }
                self.store(&el, 0);
                Ok(())
            }
            other => err(other.span(), "cannot assign to this"),
        }
    }

    fn arith_rhs(
        &mut self,
        op: BinaryOperator,
        t: &Ty,
        rhs: Option<&'s Expression<'s>>,
        span: Span,
    ) -> R<()> {
        match rhs {
            Some(r) => self.expr_as(r, t)?,
            None => match t {
                Ty::I64 => self.e(I::I64Const(1)),
                Ty::F64 => self.e(I::F64Const(1.0.into())),
                _ => return err(span, "++/-- needs a number"),
            },
        }
        self.arith(op, t, span)
    }

    fn field(&self, ot: &Ty, name: &str, span: Span) -> R<(u32, Ty)> {
        let fs = match ot {
            Ty::Struct(i) => &self.structs[*i].fields,
            Ty::Variant(u, v) => &self.unions[*u].variants[*v].fields,
            Ty::Union(u) => {
                return err(
                    span,
                    format!(
                        "{} may be any kind: switch on `.kind` before reading `.{name}`",
                        self.unions[*u].name
                    ),
                );
            }
            Ty::Null(_) => {
                return err(
                    span,
                    format!("{} may be null: check `!== null` first", self.ty_name(ot)),
                );
            }
            _ => return err(span, format!("{} has no field `{name}`", self.ty_name(ot))),
        };
        let base = if matches!(ot, Ty::Variant(..)) { 8 } else { 0 };
        match fs.iter().position(|(n, _)| n == name) {
            Some(p) => Ok((base + 8 * p as u32, fs[p].1.clone())),
            None => err(span, format!("{} has no field `{name}`", self.ty_name(ot))),
        }
    }

    fn load(&mut self, t: &Ty, off: u32) {
        match t {
            Ty::I64 => self.e(I::I64Load(ma(off, 3))),
            Ty::F64 => self.e(I::F64Load(ma(off, 3))),
            _ => self.e(I::I32Load(ma(off, 2))),
        }
    }

    fn store(&mut self, t: &Ty, off: u32) {
        match t {
            Ty::I64 => self.e(I::I64Store(ma(off, 3))),
            Ty::F64 => self.e(I::F64Store(ma(off, 3))),
            _ => self.e(I::I32Store(ma(off, 2))),
        }
    }

    fn assignable(&self, from: &Ty, to: &Ty) -> bool {
        if from == to {
            return true;
        }
        match (from, to) {
            (Ty::Variant(u, _), Ty::Union(w)) => u == w,
            (Ty::NullLit, Ty::Null(_)) => true,
            (f, Ty::Null(t)) => self.assignable(f, t),
            _ => false,
        }
    }

    fn coerce(&mut self, from: &Ty, to: &Ty) {
        match (from, to) {
            (Ty::NullLit, Ty::Null(t)) => {
                if !t.is_ptr() {
                    match t.scalar_vt().unwrap() {
                        ValType::I64 => self.e(I::I64Const(0)),
                        ValType::F64 => self.e(I::F64Const(0.0.into())),
                        _ => self.e(I::I32Const(0)),
                    }
                }
                self.e(I::I32Const(0));
            }
            (f, Ty::Null(t)) if !matches!(f, Ty::Null(_)) && !t.is_ptr() => {
                self.e(I::I32Const(1));
            }
            _ => {}
        }
    }

    fn expr_as(&mut self, e: &'s Expression<'s>, want: &Ty) -> R<()> {
        let got = self.expr(e, Some(want))?;
        if !self.assignable(&got, want) {
            let hint = if let (Ty::Null(inner), w) = (&got, want) {
                if self.assignable(inner, w) {
                    " (check `!== null` first, or use `??`)"
                } else {
                    ""
                }
            } else {
                ""
            };
            return err(
                e.span(),
                format!(
                    "expected {}, got {}{hint}",
                    self.ty_name(want),
                    self.ty_name(&got)
                ),
            );
        }
        self.coerce(&got, want);
        Ok(())
    }

    fn checked(&mut self, op: BinaryOperator) {
        let a = self.tmp(ValType::I64);
        let b = self.tmp(ValType::I64);
        let r = self.tmp(ValType::I64);
        self.e(I::LocalSet(b));
        self.e(I::LocalTee(a));
        self.e(I::LocalGet(b));
        match op {
            BinaryOperator::Addition => self.e(I::I64Add),
            BinaryOperator::Subtraction => self.e(I::I64Sub),
            _ => self.e(I::I64Mul),
        }
        self.e(I::LocalSet(r));
        match op {
            BinaryOperator::Addition | BinaryOperator::Subtraction => {
                let (x, y) = if op == BinaryOperator::Addition {
                    (b, r)
                } else {
                    (a, b)
                };
                self.e(I::LocalGet(a));
                self.e(I::LocalGet(r));
                self.e(I::I64Xor);
                self.e(I::LocalGet(x));
                self.e(I::LocalGet(y));
                self.e(I::I64Xor);
                self.e(I::I64And);
                self.e(I::I64Const(0));
                self.e(I::I64LtS);
                self.e(I::If(BlockType::Empty));
                self.e(I::Unreachable);
                self.e(I::End);
            }
            _ => {
                self.e(I::LocalGet(a));
                self.e(I::I64Eqz);
                self.e(I::I32Eqz);
                self.e(I::If(BlockType::Empty));
                self.e(I::LocalGet(r));
                self.e(I::LocalGet(a));
                self.e(I::I64DivS);
                self.e(I::LocalGet(b));
                self.e(I::I64Ne);
                self.e(I::If(BlockType::Empty));
                self.e(I::Unreachable);
                self.e(I::End);
                self.e(I::End);
            }
        }
        self.e(I::LocalGet(r));
    }

    fn arith(&mut self, op: BinaryOperator, t: &Ty, span: Span) -> R<()> {
        use BinaryOperator as B;
        let i = match (op, t) {
            (B::Addition | B::Subtraction | B::Multiplication, Ty::I64) => {
                self.checked(op);
                return Ok(());
            }
            (B::Remainder, Ty::I64) => I::I64RemS,
            (B::BitwiseAnd, Ty::I64) => I::I64And,
            (B::BitwiseOR, Ty::I64) => I::I64Or,
            (B::BitwiseXOR, Ty::I64) => I::I64Xor,
            (B::ShiftLeft, Ty::I64) => I::I64Shl,
            (B::ShiftRight, Ty::I64) => I::I64ShrS,
            (B::Addition, Ty::F64) => I::F64Add,
            (B::Subtraction, Ty::F64) => I::F64Sub,
            (B::Multiplication, Ty::F64) => I::F64Mul,
            (B::Division, Ty::F64) => I::F64Div,
            (B::Division, Ty::I64) => {
                return err(span, "`/` is for f64; for i64 use idiv(a, b)");
            }
            (B::Remainder, Ty::F64) => return err(span, "`%` is for i64 only"),
            (_, t @ Ty::Null(_)) => {
                return err(
                    span,
                    format!(
                        "{} may be null: check `!== null` or use `??`",
                        self.ty_name(t)
                    ),
                );
            }
            (_, t) => {
                return err(
                    span,
                    format!("operator not defined for {}", self.ty_name(t)),
                );
            }
        };
        self.e(i);
        Ok(())
    }

    fn expr(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> R<Ty> {
        match e {
            Expression::ParenthesizedExpression(p) => self.expr(&p.expression, exp),
            Expression::NumericLiteral(n) => {
                let raw = n.raw.as_ref().map(|r| r.as_str()).unwrap_or("");
                let is_float = raw.contains(['.', 'e', 'E']);
                let want_f = matches!(exp, Some(Ty::F64))
                    || matches!(exp, Some(Ty::Null(t)) if **t == Ty::F64);
                if is_float || want_f {
                    if is_float && matches!(exp, Some(Ty::I64)) {
                        return err(n.span, format!("{raw} is not an i64"));
                    }
                    self.e(I::F64Const(n.value.into()));
                    Ok(Ty::F64)
                } else {
                    let v: i64 = raw.replace('_', "").parse().map_err(|_| CompileError {
                        msg: format!("bad integer {raw}"),
                        line: 0,
                        col: n.span.start as usize + 1,
                    })?;
                    self.e(I::I64Const(v));
                    Ok(Ty::I64)
                }
            }
            Expression::BooleanLiteral(b) => {
                self.e(I::I32Const(b.value as i32));
                Ok(Ty::Bool)
            }
            Expression::NullLiteral(_) => match exp {
                Some(t @ Ty::Null(_)) => {
                    let t = t.clone();
                    self.coerce(&Ty::NullLit, &t);
                    Ok(t)
                }
                _ => Ok(Ty::NullLit),
            },
            Expression::StringLiteral(s) => {
                let p = self.intern(s.value.as_str().unwrap_or(""));
                self.e(I::I32Const(p));
                Ok(Ty::Str)
            }
            Expression::TemplateLiteral(t) => err(t.span, "template strings are not supported yet"),
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                if n == "undefined" {
                    return err(id.span, "`undefined` does not exist here: use `null`");
                }
                let Some(l) = self.lookup(n).cloned() else {
                    return err(id.span, format!("unknown `{n}`"));
                };
                for k in 0..l.ty.vals().len() as u32 {
                    self.e(I::LocalGet(l.idx + k));
                }
                Ok(l.ty)
            }
            Expression::UnaryExpression(u) => match u.operator {
                UnaryOperator::UnaryNegation => {
                    if let Expression::NumericLiteral(_) = unparen(&u.argument) {
                        let t = self.expr(&u.argument, exp)?;
                        match self.code.pop().unwrap() {
                            I::I64Const(v) => self.e(I::I64Const(-v)),
                            I::F64Const(v) => self.e(I::F64Const((-f64::from(v)).into())),
                            _ => unreachable!(),
                        }
                        return Ok(t);
                    }
                    let t = self.expr(&u.argument, exp)?;
                    match t {
                        Ty::I64 => {
                            let x = self.tmp(ValType::I64);
                            self.e(I::LocalSet(x));
                            self.e(I::I64Const(0));
                            self.e(I::LocalGet(x));
                            self.checked(BinaryOperator::Subtraction);
                        }
                        Ty::F64 => self.e(I::F64Neg),
                        t => return err(u.span, format!("cannot negate {}", self.ty_name(&t))),
                    }
                    Ok(t)
                }
                UnaryOperator::LogicalNot => {
                    self.cond(&u.argument)?;
                    self.e(I::I32Eqz);
                    Ok(Ty::Bool)
                }
                UnaryOperator::BitwiseNot => {
                    self.expr_as(&u.argument, &Ty::I64)?;
                    self.e(I::I64Const(-1));
                    self.e(I::I64Xor);
                    Ok(Ty::I64)
                }
                UnaryOperator::Typeof => err(
                    u.span,
                    "`typeof` is not allowed: types are known statically; use `=== null` or `.kind`",
                ),
                _ => err(u.span, "this unary operator is not allowed"),
            },
            Expression::BinaryExpression(b) => self.binary(b, exp),
            Expression::LogicalExpression(l) => self.logical(l, exp),
            Expression::ConditionalExpression(c) => {
                self.cond(&c.test)?;
                let t = match exp {
                    Some(w) => w.clone(),
                    None => match self.expr_type_of_code(&c.consequent)? {
                        Ty::Variant(u, _) => Ty::Union(u),
                        Ty::NullLit => return err(c.span, "conditional needs a type annotation"),
                        t => t,
                    },
                };
                let bt = self.block_type(&t);
                self.e(I::If(bt));
                self.labels.push(Label::Other);
                self.expr_as(&c.consequent, &t)?;
                self.e(I::Else);
                self.expr_as(&c.alternate, &t)?;
                self.labels.pop();
                self.e(I::End);
                Ok(t)
            }
            Expression::StaticMemberExpression(m) => {
                if m.optional {
                    return err(m.span, "optional chaining `?.` is not supported");
                }
                if let Some("Math") = ident_of(&m.object) {
                    return err(m.span, "Math constants are not supported");
                }
                let ot = self.expr(&m.object, None)?;
                let name = m.property.name.as_str();
                if name == "length" {
                    if let Ty::Array(_) = ot {
                        self.e(I::I32Load(ma(0, 2)));
                        self.e(I::I64ExtendI32U);
                        return Ok(Ty::I64);
                    }
                }
                if let Some(ci) = self.class_of(&ot) {
                    let st = self.classes[ci].st;
                    if self.classes[ci].methods.iter().any(|x| x.name == name) {
                        return err(
                            m.span,
                            format!(
                                "methods cannot be taken as values: call it, `x.{name}(...)`; there are no detached methods or closures"
                            ),
                        );
                    }
                    if let Some(p) = self.structs[st].fields.iter().position(|(n, _)| n == name) {
                        if self.classes[ci].private[p] && self.cur_class != Some(ci) {
                            return err(
                                m.span,
                                format!("`{name}` is private to {}", self.ty_name(&ot)),
                            );
                        }
                    }
                }
                if name == "kind" {
                    if let Ty::Union(u) | Ty::Variant(u, _) = ot {
                        return err(
                            m.span,
                            format!(
                                "compare `.kind` with a string literal (`x.kind === \"...\"`) or switch on it; {} kinds are not values",
                                self.unions[u].name
                            ),
                        );
                    }
                }
                let (off, ft) = self.field(&ot, name, m.span)?;
                self.load(&ft, off);
                Ok(ft)
            }
            Expression::ComputedMemberExpression(c) => {
                if c.optional {
                    return err(c.span, "optional chaining `?.` is not supported");
                }
                let at = self.expr(&c.object, None)?;
                let Ty::Array(el) = at else {
                    return err(c.span, format!("cannot index {}", self.ty_name(&at)));
                };
                let el = *el;
                let arr = self.tmp(ValType::I32);
                self.e(I::LocalSet(arr));
                self.expr_as(&c.expression, &Ty::I64)?;
                let ix = self.tmp(ValType::I64);
                self.e(I::LocalSet(ix));
                let inb = self.tmp(ValType::I32);
                self.e(I::LocalGet(ix));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I64ExtendI32U);
                self.e(I::I64LtU);
                self.e(I::LocalSet(inb));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(8, 2)));
                self.e(I::LocalGet(ix));
                self.e(I::I32WrapI64);
                self.e(I::I32Const(el.elem_shift() as i32));
                self.e(I::I32Shl);
                self.e(I::I32Add);
                self.e(I::I32Const(ZERO_ADDR));
                self.e(I::LocalGet(inb));
                self.e(I::Select);
                self.load(&el, 0);
                if !el.is_ptr() {
                    self.e(I::LocalGet(inb));
                }
                Ok(Ty::Null(Box::new(el)))
            }
            Expression::CallExpression(c) => self.call(c),
            Expression::ObjectExpression(o) => self.object(o, exp),
            Expression::ArrayExpression(a) => self.array(a, exp),
            Expression::TSAsExpression(x) => err(x.span, "`as` is not allowed"),
            Expression::TSNonNullExpression(x) => {
                err(x.span, "`!` is not allowed: check `!== null` or use `??`")
            }
            Expression::TSTypeAssertion(x) => err(x.span, "type assertions are not allowed"),
            Expression::ArrowFunctionExpression(x) => err(x.span, "closures are not supported yet"),
            Expression::FunctionExpression(x) => err(x.span, "closures are not supported yet"),
            Expression::AssignmentExpression(x) => err(x.span, "assignment is a statement here"),
            Expression::UpdateExpression(x) => err(x.span, "++/-- is a statement here"),
            Expression::NewExpression(x) => self.new_expr(x),
            Expression::ThisExpression(x) => match self.lookup("this").cloned() {
                Some(l) => {
                    self.e(I::LocalGet(l.idx));
                    Ok(l.ty)
                }
                None => err(
                    x.span,
                    "`this` is only allowed inside a class method or constructor",
                ),
            },
            Expression::AwaitExpression(a) => self.await_value(a),
            other => err(other.span(), "expression not supported"),
        }
    }

    fn expr_type_of_code(&mut self, e: &'s Expression<'s>) -> R<Ty> {
        let saved = std::mem::take(&mut self.code);
        let saved_locals = self.locals.len();
        let t = self.expr(e, None);
        self.code = saved;
        self.locals.truncate(saved_locals);
        t
    }

    fn binary(&mut self, b: &'s BinaryExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        use BinaryOperator as B;
        match b.operator {
            B::Equality | B::Inequality => {
                return err(b.span, "`==`/`!=` are not allowed: use `===`/`!==`");
            }
            B::In | B::Instanceof => return err(b.span, "`in`/`instanceof` are not allowed"),
            B::Exponential | B::ShiftRightZeroFill => {
                return err(b.span, "this operator is not supported yet");
            }
            _ => {}
        }
        let is_cmp = matches!(
            b.operator,
            B::LessThan | B::LessEqualThan | B::GreaterThan | B::GreaterEqualThan
        );
        let is_eq = matches!(b.operator, B::StrictEquality | B::StrictInequality);
        if is_eq {
            let pair = match (unparen(&b.left), unparen(&b.right)) {
                (Expression::StaticMemberExpression(m), Expression::StringLiteral(s))
                | (Expression::StringLiteral(s), Expression::StaticMemberExpression(m))
                    if m.property.name.as_str() == "kind" =>
                {
                    Some((m, s))
                }
                _ => None,
            };
            if let Some((m, lit)) = pair {
                let ot = self.expr(&m.object, None)?;
                let u = match ot {
                    Ty::Union(u) | Ty::Variant(u, _) => u,
                    t => return err(m.span, format!("{} has no `kind`", self.ty_name(&t))),
                };
                let k = lit.value.as_str().unwrap_or("");
                let Some(v) = self.unions[u].variants.iter().position(|x| x.kind == k) else {
                    return err(
                        lit.span,
                        format!("\"{k}\" is not a kind of {}", self.unions[u].name),
                    );
                };
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Const(v as i32));
                self.e(if b.operator == B::StrictEquality {
                    I::I32Eq
                } else {
                    I::I32Ne
                });
                return Ok(Ty::Bool);
            }
            let (l_null, r_null) = (
                matches!(unparen(&b.left), Expression::NullLiteral(_)),
                matches!(unparen(&b.right), Expression::NullLiteral(_)),
            );
            if l_null || r_null {
                let side = if l_null { &b.right } else { &b.left };
                let t = self.expr(side, None)?;
                let Ty::Null(inner) = &t else {
                    return err(
                        b.span,
                        format!(
                            "{} is never null; this test is always the same",
                            self.ty_name(&t)
                        ),
                    );
                };
                if !inner.is_ptr() {
                    let tag = self.tmp(ValType::I32);
                    self.e(I::LocalSet(tag));
                    self.e(I::Drop);
                    self.e(I::LocalGet(tag));
                    if b.operator == B::StrictEquality {
                        self.e(I::I32Eqz);
                    }
                } else if b.operator == B::StrictEquality {
                    self.e(I::I32Eqz);
                } else {
                    self.e(I::I32Const(0));
                    self.e(I::I32Ne);
                }
                return Ok(Ty::Bool);
            }
        }
        let left_hint = if is_cmp || is_eq { None } else { exp };
        let t = if num_lit_raw(&b.left) && !num_lit_raw(&b.right) {
            let (rt, rcode) = self.buffered(|s| s.expr(&b.right, None))?;
            self.expr_as(&b.left, &rt)?;
            self.code.extend(rcode);
            rt
        } else {
            let lt = self.expr(&b.left, left_hint)?;
            self.expr_as(&b.right, &lt)?;
            lt
        };
        if is_eq {
            let i = match (&t, b.operator) {
                (Ty::I64, B::StrictEquality) => I::I64Eq,
                (Ty::I64, _) => I::I64Ne,
                (Ty::F64, B::StrictEquality) => I::F64Eq,
                (Ty::F64, _) => I::F64Ne,
                (Ty::Bool, B::StrictEquality) => I::I32Eq,
                (Ty::Bool, _) => I::I32Ne,
                (t, _) => {
                    return err(
                        b.span,
                        format!("cannot compare {} with ===", self.ty_name(t)),
                    );
                }
            };
            self.e(i);
            return Ok(Ty::Bool);
        }
        if is_cmp {
            let i = match (&t, b.operator) {
                (Ty::I64, B::LessThan) => I::I64LtS,
                (Ty::I64, B::LessEqualThan) => I::I64LeS,
                (Ty::I64, B::GreaterThan) => I::I64GtS,
                (Ty::I64, B::GreaterEqualThan) => I::I64GeS,
                (Ty::F64, B::LessThan) => I::F64Lt,
                (Ty::F64, B::LessEqualThan) => I::F64Le,
                (Ty::F64, B::GreaterThan) => I::F64Gt,
                (Ty::F64, B::GreaterEqualThan) => I::F64Ge,
                (t, _) => return err(b.span, format!("cannot order {}", self.ty_name(t))),
            };
            self.e(i);
            return Ok(Ty::Bool);
        }
        self.arith(b.operator, &t, b.span)?;
        Ok(t)
    }

    fn logical(&mut self, l: &'s LogicalExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        match l.operator {
            LogicalOperator::And | LogicalOperator::Or => {
                self.cond(&l.left)?;
                let is_and = l.operator == LogicalOperator::And;
                self.e(I::If(BlockType::Result(ValType::I32)));
                self.labels.push(Label::Other);
                self.scopes.push(HashMap::new());
                if is_and {
                    let mut nn = vec![];
                    and_nonnull(&l.left, &mut nn);
                    self.narrow_null(&nn);
                    if let Some((n, k, eq)) = kind_test(&l.left) {
                        self.narrow_kind(n, &k, eq);
                    }
                    self.cond(&l.right)?;
                    self.e(I::Else);
                    self.e(I::I32Const(0));
                } else {
                    self.e(I::I32Const(1));
                    self.e(I::Else);
                    let mut isn = vec![];
                    if or_isnull(&l.left, &mut isn) {
                        self.narrow_null(&isn);
                    }
                    self.cond(&l.right)?;
                }
                self.scopes.pop();
                self.labels.pop();
                self.e(I::End);
                Ok(Ty::Bool)
            }
            LogicalOperator::Coalesce => {
                let hint = exp.map(|t| Ty::Null(Box::new(t.clone())));
                let lt = self.expr(&l.left, hint.as_ref())?;
                let Ty::Null(inner) = lt else {
                    return err(
                        l.span,
                        format!("{} is never null; `??` does nothing", self.ty_name(&lt)),
                    );
                };
                let inner = *inner;
                let bt = self.block_type(&inner);
                if inner.is_ptr() {
                    let p = self.tmp(ValType::I32);
                    self.e(I::LocalTee(p));
                    self.e(I::If(bt));
                    self.e(I::LocalGet(p));
                } else {
                    let tag = self.tmp(ValType::I32);
                    let val = self.tmp(inner.scalar_vt().unwrap());
                    self.e(I::LocalSet(tag));
                    self.e(I::LocalSet(val));
                    self.e(I::LocalGet(tag));
                    self.e(I::If(bt));
                    self.e(I::LocalGet(val));
                }
                self.labels.push(Label::Other);
                self.e(I::Else);
                self.expr_as(&l.right, &inner)?;
                self.labels.pop();
                self.e(I::End);
                Ok(inner)
            }
        }
    }

    fn call(&mut self, c: &'s CallExpression<'s>) -> R<Ty> {
        if c.optional {
            return err(c.span, "optional call is not supported");
        }
        if c.type_arguments.is_some() {
            return err(c.span, "type arguments are not supported");
        }
        let mut args = vec![];
        for a in &c.arguments {
            match a.as_expression() {
                Some(e) => args.push(e),
                None => return err(c.span, "spread is not supported"),
            }
        }
        let callee = unparen(&c.callee);
        if let Expression::StaticMemberExpression(m) = callee {
            let method = m.property.name.as_str();
            if ident_of(&m.object) == Some("Math") {
                let (n, i) = match method {
                    "sqrt" => (1, I::F64Sqrt),
                    "floor" => (1, I::F64Floor),
                    "ceil" => (1, I::F64Ceil),
                    "abs" => (1, I::F64Abs),
                    "trunc" => (1, I::F64Trunc),
                    "min" => (2, I::F64Min),
                    "max" => (2, I::F64Max),
                    _ => return err(m.span, format!("Math.{method} is not supported")),
                };
                if args.len() != n {
                    return err(c.span, format!("Math.{method} takes {n} argument(s)"));
                }
                for a in args {
                    self.expr_as(a, &Ty::F64)?;
                }
                self.e(i);
                return Ok(Ty::F64);
            }
            if method == "push"
                && let Ty::Array(_) = self.expr_type_of_code(&m.object)?
            {
                let Ty::Array(el) = self.expr(&m.object, None)? else {
                    unreachable!()
                };
                let el = *el;
                if args.len() != 1 {
                    return err(c.span, "push takes one value");
                }
                let arr = self.tmp(ValType::I32);
                self.e(I::LocalTee(arr));
                self.e(I::I32Const(1 << el.elem_shift()));
                self.e(I::Call(self.fb + F_RESERVE));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(8, 2)));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Const(el.elem_shift() as i32));
                self.e(I::I32Shl);
                self.e(I::I32Add);
                let slot = self.tmp(ValType::I32);
                self.e(I::LocalTee(slot));
                self.expr_as(args[0], &el)?;
                self.barrier(&el, slot);
                self.store(&el, 0);
                self.e(I::LocalGet(arr));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Const(1));
                self.e(I::I32Add);
                self.e(I::I32Store(ma(0, 2)));
                return Ok(Ty::Void);
            }
            let ot = self.expr_type_of_code(&m.object)?;
            if let Some(ci) = self.class_of(&ot) {
                let Some(md) = self.classes[ci].methods.iter().find(|x| x.name == method) else {
                    return err(
                        m.span,
                        format!("{} has no method `{method}`", self.ty_name(&ot)),
                    );
                };
                if md.private && self.cur_class != Some(ci) {
                    return err(
                        m.span,
                        format!("`{method}` is private to {}", self.ty_name(&ot)),
                    );
                }
                let sig = md.sig.clone();
                if sig.asy.is_some() {
                    return err(
                        c.span,
                        format!(
                            "`{method}` is async: write `await x.{method}(...)` as its own statement"
                        ),
                    );
                }
                self.expr(&m.object, None)?;
                if args.len() != sig.params.len() {
                    return err(
                        c.span,
                        format!("`{method}` takes {} argument(s)", sig.params.len()),
                    );
                }
                for (a, p) in args.iter().zip(&sig.params) {
                    self.expr_as(a, p)?;
                }
                self.e(I::Call(sig.idx));
                return Ok(sig.ret);
            }
            if let Ty::Res(ri) = ot {
                let Some((_, idx, ps, r)) = self.resources[ri]
                    .methods
                    .iter()
                    .find(|x| x.0 == method)
                    .cloned()
                else {
                    return err(
                        m.span,
                        format!("{} has no method `{method}`", self.resources[ri].name),
                    );
                };
                self.expr(&m.object, None)?;
                if args.len() != ps.len() {
                    return err(c.span, format!("`{method}` takes {} argument(s)", ps.len()));
                }
                for (a, p) in args.iter().zip(&ps) {
                    self.expr_as(a, p)?;
                }
                self.e(I::Call(idx));
                return Ok(r);
            }
            return err(m.span, format!("method `{method}` is not supported"));
        }
        let Some(name) = ident_of(callee) else {
            return err(c.span, "only named functions can be called");
        };
        let simple = |s: &mut Self, ps: &[Ty], r: Ty, ins: Vec<I<'static>>| -> R<Ty> {
            if args.len() != ps.len() {
                return err(c.span, format!("`{name}` takes {} argument(s)", ps.len()));
            }
            for (a, p) in args.iter().zip(ps) {
                s.expr_as(a, p)?;
            }
            for i in ins {
                s.e(i);
            }
            Ok(r)
        };
        match name {
            "toF64" => return simple(self, &[Ty::I64], Ty::F64, vec![I::F64ConvertI64S]),
            "toI64" => return simple(self, &[Ty::F64], Ty::I64, vec![I::I64TruncSatF64S]),
            "idiv" => return simple(self, &[Ty::I64, Ty::I64], Ty::I64, vec![I::I64DivS]),
            "assert" => {
                return simple(
                    self,
                    &[Ty::Bool],
                    Ty::Void,
                    vec![I::I32Eqz, I::If(BlockType::Empty), I::Unreachable, I::End],
                );
            }
            "drop" => {
                if args.len() != 1 {
                    return err(c.span, "drop takes one resource");
                }
                let t = self.expr(args[0], None)?;
                let Ty::Res(ri) = t else {
                    return err(
                        c.span,
                        format!("drop takes a resource, got {}", self.ty_name(&t)),
                    );
                };
                self.e(I::Call(self.resources[ri].drop_idx));
                return Ok(Ty::Void);
            }
            "open" => {
                self.e(I::I32Const(1));
                return simple(
                    self,
                    &[Ty::Str],
                    Ty::Void,
                    vec![I::F64Const(0.0.into()), I::Call(self.fb + F_VPUSH)],
                );
            }
            "text" => {
                self.e(I::I32Const(3));
                return simple(
                    self,
                    &[Ty::Str],
                    Ty::Void,
                    vec![I::F64Const(0.0.into()), I::Call(self.fb + F_VPUSH)],
                );
            }
            "close" => {
                self.e(I::I32Const(2));
                self.e(I::I32Const(0));
                return simple(
                    self,
                    &[],
                    Ty::Void,
                    vec![I::F64Const(0.0.into()), I::Call(self.fb + F_VPUSH)],
                );
            }
            "number" => {
                self.e(I::I32Const(4));
                self.e(I::I32Const(0));
                return simple(self, &[Ty::F64], Ty::Void, vec![I::Call(self.fb + F_VPUSH)]);
            }
            _ => {}
        }
        if let Some(sig) = self
            .host_fns
            .get(name)
            .cloned()
            .or_else(|| self.fns.get(name).cloned())
        {
            if sig.asy.is_some() {
                return err(
                    c.span,
                    format!(
                        "`{name}` is async: write `await {name}(...)` as its own statement (promises cannot be stored or passed yet)"
                    ),
                );
            }
        }
        if let Some(sig) = self.host_fns.get(name).cloned() {
            return simple(self, &sig.params, sig.ret.clone(), vec![I::Call(sig.idx)]);
        }
        let Some(sig) = self.fns.get(name).cloned() else {
            return err(c.span, format!("unknown function `{name}`"));
        };
        simple(self, &sig.params, sig.ret.clone(), vec![I::Call(sig.idx)])
    }

    fn object(&mut self, o: &'s ObjectExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        let cls_t = match exp {
            Some(Ty::Struct(i)) => self.structs[*i].cls.map(|_| *i),
            Some(Ty::Null(t)) => match **t {
                Ty::Struct(i) => self.structs[i].cls.map(|_| i),
                _ => None,
            },
            _ => None,
        };
        if let Some(i) = cls_t {
            let n = self.structs[i].name.clone();
            return err(
                o.span,
                format!("{n} is a class: make it with `new {n}(...)`, not an object literal"),
            );
        }
        let (fields, base, rty, tag) = match exp {
            Some(Ty::Struct(i)) => (self.structs[*i].fields.clone(), 0u32, Ty::Struct(*i), None),
            Some(Ty::Null(t)) if matches!(**t, Ty::Struct(_)) => {
                let Ty::Struct(i) = **t else { unreachable!() };
                (self.structs[i].fields.clone(), 0u32, Ty::Struct(i), None)
            }
            Some(Ty::Union(u)) | Some(Ty::Variant(u, _)) => {
                let u = *u;
                let kind = o.properties.iter().find_map(|p| match p {
                    ObjectPropertyKind::ObjectProperty(p) => match (&p.key, &p.value) {
                        (PropertyKey::StaticIdentifier(k), Expression::StringLiteral(s))
                            if k.name.as_str() == "kind" =>
                        {
                            Some(s.value.as_str().unwrap_or("").to_string())
                        }
                        _ => None,
                    },
                    _ => None,
                });
                let Some(kind) = kind else {
                    return err(
                        o.span,
                        format!("{} literal needs `kind: \"...\"`", self.unions[u].name),
                    );
                };
                let Some(v) = self.unions[u].variants.iter().position(|x| x.kind == kind) else {
                    return err(
                        o.span,
                        format!("\"{kind}\" is not a kind of {}", self.unions[u].name),
                    );
                };
                (
                    self.unions[u].variants[v].fields.clone(),
                    8u32,
                    Ty::Variant(u, v),
                    Some(v),
                )
            }
            _ => {
                return err(
                    o.span,
                    "object literal needs a known type: annotate the variable or parameter",
                );
            }
        };
        let size = base + 8 * fields.len() as u32;
        let tid = self.tid_of(&rty);
        self.e(I::I32Const(size.max(8) as i32));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        let p = self.tmp(ValType::I32);
        self.e(I::LocalSet(p));
        if let Some(v) = tag {
            self.e(I::LocalGet(p));
            self.e(I::I32Const(v as i32));
            self.e(I::I32Store(ma(0, 2)));
        }
        let mut seen = vec![false; fields.len()];
        for prop in &o.properties {
            let prop = match prop {
                ObjectPropertyKind::ObjectProperty(prop) => prop,
                ObjectPropertyKind::MethodProperty(m) => {
                    return err(m.span, "only `name: value` properties");
                }
                ObjectPropertyKind::SpreadProperty(_) => {
                    return err(o.span, "spread in object literals is not supported");
                }
            };
            if prop.key.is_computed() {
                return err(prop.span, "only `name: value` properties");
            }
            let PropertyKey::StaticIdentifier(k) = &prop.key else {
                return err(prop.span, "property names must be identifiers");
            };
            let n = k.name.as_str();
            if n == "kind" && tag.is_some() {
                continue;
            }
            let Some(fi) = fields.iter().position(|(f, _)| f == n) else {
                return err(
                    prop.span,
                    format!("{} has no field `{n}`", self.ty_name(&rty)),
                );
            };
            if seen[fi] {
                return err(prop.span, format!("`{n}` given twice"));
            }
            seen[fi] = true;
            self.e(I::LocalGet(p));
            let ft = fields[fi].1.clone();
            self.expr_as(&prop.value, &ft)?;
            self.store(&ft, base + 8 * fi as u32);
        }
        if let Some(fi) = seen.iter().position(|s| !s) {
            return err(o.span, format!("missing field `{}`", fields[fi].0));
        }
        self.e(I::LocalGet(p));
        Ok(rty)
    }

    fn array(&mut self, a: &'s ArrayExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        let mut elems = vec![];
        for el in &a.elements {
            match el.as_expression() {
                Some(e) => elems.push(e),
                None => return err(a.span, "spread and holes are not supported"),
            }
        }
        let el_ty = match exp {
            Some(Ty::Array(t)) => (**t).clone(),
            _ => {
                if elems.is_empty() {
                    return err(a.span, "empty array needs a type: `const a: f64[] = []`");
                }
                let t = self.expr_type_of_code(elems[0])?;
                match t {
                    Ty::Variant(u, _) => Ty::Union(u),
                    t => t,
                }
            }
        };
        let n = elems.len() as i32;
        let sh = el_ty.elem_shift() as i32;
        let atid = self.tid_of(&Ty::Array(Box::new(el_ty.clone())));
        self.e(I::I32Const(12));
        self.e(I::I32Const(atid));
        self.e(I::Call(self.fb + F_ALLOC));
        let h = self.tmp(ValType::I32);
        self.e(I::LocalTee(h));
        self.e(I::I32Const(n));
        self.e(I::I32Store(ma(0, 2)));
        self.e(I::LocalGet(h));
        self.e(I::I32Const(n));
        self.e(I::I32Store(ma(4, 2)));
        self.e(I::LocalGet(h));
        self.e(I::I32Const(n << sh));
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        let d = self.tmp(ValType::I32);
        self.e(I::LocalTee(d));
        self.e(I::I32Store(ma(8, 2)));
        for (k, e) in elems.iter().enumerate() {
            self.e(I::LocalGet(d));
            self.expr_as(e, &el_ty)?;
            self.store(&el_ty, (k as u32) << sh);
        }
        self.e(I::LocalGet(h));
        Ok(Ty::Array(Box::new(el_ty)))
    }

    fn finish(
        &mut self,
        types: Vec<(Vec<ValType>, Vec<ValType>)>,
        bodies: Vec<WFunction>,
        exports: Vec<(String, u32)>,
    ) -> R<Vec<u8>> {
        let ht = [
            (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
            (vec![ValType::I32, ValType::I32], vec![]),
            (vec![], vec![]),
            (vec![], vec![]),
            (vec![ValType::I32, ValType::I32, ValType::F64], vec![]),
            (vec![ValType::I32, ValType::I32], vec![]),
            (vec![ValType::I32], vec![ValType::I32]),
            (vec![ValType::I32, ValType::I32], vec![]),
            (vec![ValType::I32], vec![ValType::I32]),
            (vec![ValType::I32, ValType::I32, ValType::I32], vec![]),
            (vec![ValType::I32], vec![ValType::I32]),
            (vec![ValType::I32, ValType::I32], vec![]),
            (vec![ValType::I32], vec![ValType::I32]),
            (vec![ValType::I32], vec![ValType::I32]),
            (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        ];
        let mut imps = vec![];
        for i in 0..self.imports.len() {
            let (p, r) = (
                self.imports[i].params.clone(),
                self.imports[i].results.clone(),
            );
            imps.push((self.imports[i].name.clone(), self.type_idx(p, r)));
        }
        let mut fsec = FunctionSection::new();
        for (p, r) in ht {
            let ti = self.type_idx(p, r);
            fsec.function(ti);
        }
        for (p, r) in types {
            let ti = self.type_idx(p, r);
            fsec.function(ti);
        }
        let mut tsec = TypeSection::new();
        for (p, r) in &self.types {
            tsec.ty().function(p.iter().copied(), r.iter().copied());
        }
        let mut module = Module::new();
        module.section(&tsec);
        if !imps.is_empty() {
            let mut isec = ImportSection::new();
            for (n, ti) in &imps {
                isec.import("host", n, EntityType::Function(*ti));
            }
            module.section(&isec);
        }
        module.section(&fsec);
        let mut mem = MemorySection::new();
        mem.memory(MemoryType {
            minimum: 1,
            maximum: None,
            memory64: false,
            shared: false,
            page_size_log2: None,
        });
        module.section(&mem);
        let heap_base = ((self.data.len() + 15) & !15) as i32;
        let mut g = GlobalSection::new();
        let gt = |m| GlobalType {
            val_type: ValType::I32,
            mutable: m,
            shared: false,
        };
        g.global(gt(true), &ConstExpr::i32_const(heap_base));
        g.global(gt(false), &ConstExpr::i32_const(heap_base));
        g.global(gt(true), &ConstExpr::i32_const(0));
        g.global(gt(true), &ConstExpr::i32_const(0));
        g.global(gt(true), &ConstExpr::i32_const(0));
        g.global(gt(true), &ConstExpr::i32_const(0));
        g.global(gt(true), &ConstExpr::i32_const(0));
        g.global(gt(true), &ConstExpr::i32_const(heap_base));
        g.global(gt(true), &ConstExpr::i32_const(heap_base));
        for _ in 0..4 {
            g.global(gt(true), &ConstExpr::i32_const(0));
        }
        module.section(&g);
        let fb = self.fb;
        let mut ex = ExportSection::new();
        ex.export("memory", ExportKind::Memory, 0);
        ex.export("__reset", ExportKind::Func, fb + F_RESET);
        ex.export("__view_begin", ExportKind::Func, fb + F_VIEW_BEGIN);
        ex.export("__gc", ExportKind::Func, fb + F_GC);
        ex.export("__ensure", ExportKind::Func, fb + F_ENSURE);
        ex.export("__pack", ExportKind::Func, fb + F_PACK);
        ex.export("__blob", ExportKind::Func, fb + F_BLOB);
        ex.export("__unpack", ExportKind::Func, fb + F_UNPACK);
        ex.export("__vbuf", ExportKind::Global, G_VBUF);
        ex.export("__heap", ExportKind::Global, G_HEAP);
        ex.export("__heap_base", ExportKind::Global, G_HEAP_BASE);
        ex.export("__live_lo", ExportKind::Global, G_LIVE_LO);
        ex.export("__live_hi", ExportKind::Global, G_LIVE_HI);
        for (n, i) in &exports {
            ex.export(n, ExportKind::Func, *i);
        }
        module.section(&ex);
        let scan = self.scan_fn(false);
        let rscan = self.scan_fn(true);
        let mut code = CodeSection::new();
        let hs = helpers(fb, scan, rscan);
        for f in &hs {
            code.function(f);
        }
        for b in &bodies {
            code.function(b);
        }
        module.section(&code);
        let mut data = DataSection::new();
        data.active(0, &ConstExpr::i32_const(0), self.data.iter().copied());
        module.section(&data);
        let _ = self.src;
        Ok(module.finish())
    }

    fn scan_field(&self, out: &mut Vec<I<'static>>, t: &Ty, off: u32, reloc: bool) {
        let fwd = self.fb + if reloc { F_RELF } else { F_FWD };
        match t {
            Ty::Str => {}
            Ty::Null(x) if **x == Ty::Str => {}
            Ty::Res(_) if reloc => {}
            Ty::Null(x) if reloc && matches!(**x, Ty::Res(_)) => {}
            Ty::Res(_) => {
                out.extend([
                    I::LocalGet(0),
                    I::I32Load(ma(off, 2)),
                    I::Call(self.keep_idx.unwrap()),
                ]);
            }
            t if t.is_ptr() || matches!(t, Ty::Null(x) if x.is_ptr()) => {
                out.extend([
                    I::LocalGet(0),
                    I::LocalGet(0),
                    I::I32Load(ma(off, 2)),
                    I::Call(fwd),
                    I::I32Store(ma(off, 2)),
                ]);
            }
            _ => {}
        }
    }

    fn scan_fn(&self, reloc: bool) -> WFunction {
        let ns = self.structs.len();
        let nu = self.unions.len();
        let total = 1 + ns + nu + self.arr_tids.len();
        let mut cases: Vec<Vec<I<'static>>> = vec![vec![]];
        for st in &self.structs {
            let mut c = vec![];
            for (k, (_, t)) in st.fields.iter().enumerate() {
                self.scan_field(&mut c, t, 8 * k as u32, reloc);
            }
            cases.push(c);
        }
        for u in &self.unions {
            let mut c = vec![I::LocalGet(0), I::I32Load(ma(0, 2)), I::LocalSet(2)];
            for (vi, v) in u.variants.iter().enumerate() {
                let mut inner = vec![];
                for (k, (_, t)) in v.fields.iter().enumerate() {
                    self.scan_field(&mut inner, t, 8 + 8 * k as u32, reloc);
                }
                if inner.is_empty() {
                    continue;
                }
                c.extend([
                    I::LocalGet(2),
                    I::I32Const(vi as i32),
                    I::I32Eq,
                    I::If(BlockType::Empty),
                ]);
                c.extend(inner);
                c.push(I::End);
            }
            cases.push(c);
        }
        let fwd = self.fb + if reloc { F_RELF } else { F_FWD };
        for at in &self.arr_tids {
            let Ty::Array(el) = at else { unreachable!() };
            let sh = el.elem_shift() as i32;
            let mut c = if reloc {
                vec![
                    I::LocalGet(0),
                    I::I32Load(ma(8, 2)),
                    I::LocalSet(3),
                    I::LocalGet(0),
                    I::LocalGet(3),
                    I::Call(fwd),
                    I::LocalTee(4),
                    I::I32Store(ma(8, 2)),
                    I::LocalGet(4),
                    I::LocalGet(3),
                    I::GlobalGet(G_RMODE),
                    I::Select,
                    I::LocalSet(3),
                    I::LocalGet(0),
                    I::I32Load(ma(0, 2)),
                    I::LocalSet(2),
                ]
            } else {
                vec![
                    I::LocalGet(0),
                    I::I32Load(ma(0, 2)),
                    I::LocalTee(2),
                    I::I32Eqz,
                    I::If(BlockType::Empty),
                    I::LocalGet(0),
                    I::I32Const(0),
                    I::I32Store(ma(8, 2)),
                    I::LocalGet(0),
                    I::I32Const(0),
                    I::I32Store(ma(4, 2)),
                    I::Else,
                    I::LocalGet(2),
                    I::I32Const(sh),
                    I::I32Shl,
                    I::LocalSet(4),
                    I::GlobalGet(G_TO),
                    I::I32Const(TID_RAW),
                    I::I32Store(ma(0, 2)),
                    I::GlobalGet(G_TO),
                    I::LocalGet(4),
                    I::I32Store(ma(4, 2)),
                    I::GlobalGet(G_TO),
                    I::I32Const(8),
                    I::I32Add,
                    I::LocalTee(3),
                    I::LocalGet(0),
                    I::I32Load(ma(8, 2)),
                    I::LocalGet(4),
                    I::MemoryCopy {
                        src_mem: 0,
                        dst_mem: 0,
                    },
                    I::LocalGet(3),
                    I::LocalGet(4),
                    I::I32Const(7),
                    I::I32Add,
                    I::I32Const(-8),
                    I::I32And,
                    I::I32Add,
                    I::GlobalSet(G_TO),
                    I::LocalGet(0),
                    I::LocalGet(3),
                    I::I32Store(ma(8, 2)),
                    I::LocalGet(0),
                    I::LocalGet(2),
                    I::I32Store(ma(4, 2)),
                ]
            };
            let per: Vec<I<'static>> = match &**el {
                Ty::Str => vec![],
                Ty::Res(_) if reloc => vec![],
                Ty::Res(_) => vec![
                    I::LocalGet(6),
                    I::I32Load(ma(0, 2)),
                    I::Call(self.keep_idx.unwrap()),
                ],
                t if t.is_ptr() => vec![
                    I::LocalGet(6),
                    I::LocalGet(6),
                    I::I32Load(ma(0, 2)),
                    I::Call(fwd),
                    I::I32Store(ma(0, 2)),
                ],
                _ => vec![],
            };
            if !per.is_empty() {
                c.extend([
                    I::I32Const(0),
                    I::LocalSet(5),
                    I::Block(BlockType::Empty),
                    I::Loop(BlockType::Empty),
                    I::LocalGet(5),
                    I::LocalGet(2),
                    I::I32GeU,
                    I::BrIf(1),
                    I::LocalGet(3),
                    I::LocalGet(5),
                    I::I32Const(2),
                    I::I32Shl,
                    I::I32Add,
                    I::LocalSet(6),
                ]);
                c.extend(per);
                c.extend([
                    I::LocalGet(5),
                    I::I32Const(1),
                    I::I32Add,
                    I::LocalSet(5),
                    I::Br(0),
                    I::End,
                    I::End,
                ]);
            }
            if !reloc {
                c.push(I::End);
            }
            cases.push(c);
        }
        assert_eq!(cases.len(), total);
        let mut f = WFunction::new([(5u32, ValType::I32)]);
        let t = total as u32;
        f.instruction(&I::Block(BlockType::Empty));
        for _ in 0..t {
            f.instruction(&I::Block(BlockType::Empty));
        }
        f.instruction(&I::LocalGet(1));
        let targets: Vec<u32> = (0..t).collect();
        f.instruction(&I::BrTable(targets.into(), t));
        for (k, c) in cases.iter().enumerate() {
            f.instruction(&I::End);
            for i in c {
                f.instruction(i);
            }
            f.instruction(&I::Br(t - 1 - k as u32));
        }
        f.instruction(&I::End);
        f.instruction(&I::End);
        f
    }
}

fn builtin(n: &str) -> bool {
    matches!(
        n,
        "toF64" | "toI64" | "idiv" | "drop" | "open" | "close" | "text" | "number" | "assert"
    )
}

fn is_await_stmt(s: &Statement) -> bool {
    match s {
        Statement::VariableDeclaration(v) => v
            .declarations
            .iter()
            .any(|d| matches!(d.init, Some(Expression::AwaitExpression(_)))),
        Statement::ExpressionStatement(e) => match &e.expression {
            Expression::AwaitExpression(_) => true,
            Expression::AssignmentExpression(a) => {
                matches!(a.right, Expression::AwaitExpression(_))
            }
            _ => false,
        },
        Statement::ReturnStatement(r) => matches!(r.argument, Some(Expression::AwaitExpression(_))),
        _ => false,
    }
}

fn count_awaits(s: &Statement) -> i64 {
    match s {
        Statement::VariableDeclaration(v) => v
            .declarations
            .iter()
            .filter(|d| matches!(d.init, Some(Expression::AwaitExpression(_))))
            .count() as i64,
        Statement::ExpressionStatement(_) | Statement::ReturnStatement(_) => {
            is_await_stmt(s) as i64
        }
        Statement::BlockStatement(b) => b.body.iter().map(count_awaits).sum(),
        Statement::IfStatement(i) => {
            count_awaits(&i.consequent) + i.alternate.as_ref().map(count_awaits).unwrap_or(0)
        }
        Statement::WhileStatement(w) => count_awaits(&w.body),
        Statement::ForStatement(f) => count_awaits(&f.body),
        Statement::SwitchStatement(sw) => count_awaits_switch(sw),
        Statement::LabeledStatement(l) => count_awaits(&l.body),
        _ => 0,
    }
}

fn count_awaits_switch(sw: &SwitchStatement) -> i64 {
    sw.cases
        .iter()
        .flat_map(|c| c.consequent.iter())
        .map(count_awaits)
        .sum()
}

fn kind_test<'a>(e: &Expression<'a>) -> Option<(&'a str, String, bool)> {
    let Expression::BinaryExpression(b) = unparen(e) else {
        return None;
    };
    let eq = match b.operator {
        BinaryOperator::StrictEquality => true,
        BinaryOperator::StrictInequality => false,
        _ => return None,
    };
    let (m, s) = match (unparen(&b.left), unparen(&b.right)) {
        (Expression::StaticMemberExpression(m), Expression::StringLiteral(s))
        | (Expression::StringLiteral(s), Expression::StaticMemberExpression(m)) => (m, s),
        _ => return None,
    };
    if m.property.name.as_str() != "kind" {
        return None;
    }
    let n = ident_of(&m.object)?;
    Some((n, s.value.as_str().unwrap_or("").to_string(), eq))
}

fn grow_to(local: u32) -> Vec<I<'static>> {
    vec![
        I::LocalGet(local),
        I::MemorySize(0),
        I::I32Const(16),
        I::I32Shl,
        I::I32GtU,
        I::If(BlockType::Empty),
        I::LocalGet(local),
        I::MemorySize(0),
        I::I32Const(16),
        I::I32Shl,
        I::I32Sub,
        I::I32Const(16),
        I::I32ShrU,
        I::I32Const(1),
        I::I32Add,
        I::MemoryGrow(0),
        I::I32Const(-1),
        I::I32Eq,
        I::If(BlockType::Empty),
        I::Unreachable,
        I::End,
        I::End,
    ]
}

fn stage_check(arr: u32) -> Vec<I<'static>> {
    vec![
        I::LocalGet(arr),
        I::GlobalGet(G_STAGE),
        I::I32LtU,
        I::If(BlockType::Empty),
        I::Unreachable,
        I::End,
    ]
}

fn build(locals: u32, body: Vec<I<'static>>) -> WFunction {
    let mut f = WFunction::new(if locals > 0 {
        vec![(locals, ValType::I32)]
    } else {
        vec![]
    });
    for i in &body {
        f.instruction(i);
    }
    f
}

fn walk(lo: u32, hi: u32, p: u32, tid: u32, fb: u32) -> Vec<I<'static>> {
    vec![
        I::LocalGet(lo),
        I::LocalSet(p),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(p),
        I::LocalGet(hi),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(p),
        I::I32Load(ma(0, 2)),
        I::LocalTee(tid),
        I::If(BlockType::Empty),
        I::LocalGet(p),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(tid),
        I::Call(fb + F_RSCAN),
        I::End,
        I::LocalGet(p),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(p),
        I::I32Load(ma(4, 2)),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::I32Add,
        I::LocalSet(p),
        I::Br(0),
        I::End,
        I::End,
    ]
}

fn reloc_helpers(fb: u32, rscan: WFunction) -> Vec<WFunction> {
    let mut out = vec![];
    out.push(build(
        0,
        vec![
            I::GlobalGet(G_RMODE),
            I::If(BlockType::Result(ValType::I32)),
            I::LocalGet(0),
            I::I32Const(PACK_BIT),
            I::I32And,
            I::If(BlockType::Result(ValType::I32)),
            I::LocalGet(0),
            I::I32Const(i32::MAX),
            I::I32And,
            I::GlobalGet(G_RBASE),
            I::I32Add,
            I::Else,
            I::LocalGet(0),
            I::End,
            I::Else,
            I::LocalGet(0),
            I::GlobalGet(G_RLO),
            I::I32GeU,
            I::LocalGet(0),
            I::GlobalGet(G_RHI),
            I::I32LtU,
            I::I32And,
            I::If(BlockType::Result(ValType::I32)),
            I::LocalGet(0),
            I::GlobalGet(G_RLO),
            I::I32Sub,
            I::I32Const(PACK_BIT),
            I::I32Or,
            I::Else,
            I::LocalGet(0),
            I::End,
            I::End,
            I::End,
        ],
    ));
    out.push(rscan);
    let mut b = vec![
        I::LocalGet(0),
        I::Call(fb + F_GC),
        I::LocalSet(1),
        I::I32Const(0),
        I::GlobalSet(G_RMODE),
        I::GlobalGet(G_LIVE_LO),
        I::LocalTee(2),
        I::GlobalSet(G_RLO),
        I::GlobalGet(G_LIVE_HI),
        I::LocalTee(3),
        I::GlobalSet(G_RHI),
    ];
    b.extend(walk(2, 3, 4, 5, fb));
    b.extend([I::LocalGet(1), I::LocalGet(2), I::I32Sub, I::End]);
    out.push(build(5, b));
    let mut b = vec![
        I::GlobalGet(G_HEAP_BASE),
        I::LocalTee(1),
        I::LocalGet(0),
        I::I32Add,
        I::LocalSet(2),
    ];
    b.extend(grow_to(2));
    b.extend([
        I::LocalGet(2),
        I::GlobalSet(G_HEAP),
        I::LocalGet(1),
        I::GlobalSet(G_LIVE_LO),
        I::LocalGet(2),
        I::GlobalSet(G_LIVE_HI),
        I::I32Const(0),
        I::GlobalSet(G_VBUF),
        I::I32Const(0),
        I::GlobalSet(G_STAGE),
        I::LocalGet(1),
        I::End,
    ]);
    out.push(build(2, b));
    let mut b = vec![
        I::I32Const(1),
        I::GlobalSet(G_RMODE),
        I::GlobalGet(G_HEAP_BASE),
        I::LocalTee(2),
        I::GlobalSet(G_RBASE),
        I::LocalGet(2),
        I::LocalGet(0),
        I::I32Add,
        I::LocalSet(3),
    ];
    b.extend(walk(2, 3, 4, 5, fb));
    b.extend([
        I::I32Const(0),
        I::GlobalSet(G_RMODE),
        I::GlobalGet(G_RBASE),
        I::LocalGet(1),
        I::I32Add,
        I::End,
    ]);
    out.push(build(4, b));
    out
}

fn helpers(fb: u32, scan: WFunction, rscan: WFunction) -> Vec<WFunction> {
    let mut out = vec![];
    let mut b = vec![
        I::GlobalGet(G_HEAP),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::LocalTee(2),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(0),
        I::I32Add,
        I::LocalSet(3),
    ];
    b.extend(grow_to(3));
    b.extend([
        I::LocalGet(2),
        I::LocalGet(1),
        I::I32Store(ma(0, 2)),
        I::LocalGet(2),
        I::LocalGet(0),
        I::I32Store(ma(4, 2)),
        I::LocalGet(3),
        I::GlobalSet(G_HEAP),
        I::LocalGet(2),
        I::I32Const(8),
        I::I32Add,
        I::End,
    ]);
    out.push(build(2, b));
    let mut b = vec![
        I::LocalGet(0),
        I::I32Load(ma(0, 2)),
        I::LocalGet(0),
        I::I32Load(ma(4, 2)),
        I::I32GeU,
        I::If(BlockType::Empty),
    ];
    b.extend(stage_check(0));
    b.extend([
        I::LocalGet(0),
        I::I32Load(ma(4, 2)),
        I::I32Const(1),
        I::I32Shl,
        I::LocalSet(2),
        I::LocalGet(2),
        I::I32Const(4),
        I::LocalGet(2),
        I::I32Const(4),
        I::I32GtU,
        I::Select,
        I::LocalSet(2),
        I::LocalGet(2),
        I::LocalGet(1),
        I::I32Mul,
        I::I32Const(TID_RAW),
        I::Call(fb + F_ALLOC),
        I::LocalSet(3),
        I::LocalGet(3),
        I::LocalGet(0),
        I::I32Load(ma(8, 2)),
        I::LocalGet(0),
        I::I32Load(ma(0, 2)),
        I::LocalGet(1),
        I::I32Mul,
        I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        },
        I::LocalGet(0),
        I::LocalGet(3),
        I::I32Store(ma(8, 2)),
        I::LocalGet(0),
        I::LocalGet(2),
        I::I32Store(ma(4, 2)),
        I::End,
        I::End,
    ]);
    out.push(build(2, b));
    out.push(build(
        0,
        vec![
            I::GlobalGet(G_HEAP_BASE),
            I::GlobalSet(G_HEAP),
            I::GlobalGet(G_HEAP_BASE),
            I::GlobalSet(G_LIVE_LO),
            I::GlobalGet(G_HEAP_BASE),
            I::GlobalSet(G_LIVE_HI),
            I::I32Const(0),
            I::GlobalSet(G_VBUF),
            I::I32Const(0),
            I::GlobalSet(G_STAGE),
            I::End,
        ],
    ));
    out.push(build(
        1,
        vec![
            I::I32Const(12),
            I::I32Const(TID_RAW),
            I::Call(fb + F_ALLOC),
            I::LocalTee(0),
            I::I32Const(0),
            I::I32Store(ma(0, 2)),
            I::LocalGet(0),
            I::I32Const(0),
            I::I32Store(ma(4, 2)),
            I::LocalGet(0),
            I::I32Const(0),
            I::I32Store(ma(8, 2)),
            I::LocalGet(0),
            I::GlobalSet(G_VBUF),
            I::End,
        ],
    ));
    let mut f = WFunction::new([(2u32, ValType::I32)]);
    for i in [
        I::GlobalGet(G_VBUF),
        I::LocalSet(3),
        I::LocalGet(3),
        I::I32Eqz,
        I::If(BlockType::Empty),
        I::Unreachable,
        I::End,
        I::LocalGet(3),
        I::I32Const(16),
        I::Call(fb + F_RESERVE),
        I::LocalGet(3),
        I::I32Load(ma(8, 2)),
        I::LocalGet(3),
        I::I32Load(ma(0, 2)),
        I::I32Const(4),
        I::I32Shl,
        I::I32Add,
        I::LocalTee(4),
        I::LocalGet(0),
        I::I32Store(ma(0, 2)),
        I::LocalGet(4),
        I::LocalGet(1),
        I::I32Store(ma(4, 2)),
        I::LocalGet(4),
        I::LocalGet(2),
        I::F64Store(ma(8, 3)),
        I::LocalGet(3),
        I::LocalGet(3),
        I::I32Load(ma(0, 2)),
        I::I32Const(1),
        I::I32Add,
        I::I32Store(ma(0, 2)),
        I::End,
    ] {
        f.instruction(&i);
    }
    out.push(f);
    out.push(build(
        0,
        vec![
            I::LocalGet(0),
            I::GlobalGet(G_STAGE),
            I::I32LtU,
            I::LocalGet(1),
            I::GlobalGet(G_STAGE),
            I::I32GeU,
            I::I32And,
            I::If(BlockType::Empty),
            I::Unreachable,
            I::End,
            I::End,
        ],
    ));
    out.push(build(
        3,
        vec![
            I::LocalGet(0),
            I::GlobalGet(G_FROM_LO),
            I::I32LtU,
            I::LocalGet(0),
            I::GlobalGet(G_FROM_HI),
            I::I32GeU,
            I::I32Or,
            I::If(BlockType::Empty),
            I::LocalGet(0),
            I::Return,
            I::End,
            I::LocalGet(0),
            I::I32Const(8),
            I::I32Sub,
            I::LocalTee(1),
            I::I32Load(ma(0, 2)),
            I::I32Const(TID_FWD),
            I::I32Eq,
            I::If(BlockType::Empty),
            I::LocalGet(1),
            I::I32Load(ma(4, 2)),
            I::Return,
            I::End,
            I::LocalGet(1),
            I::I32Load(ma(4, 2)),
            I::LocalSet(2),
            I::GlobalGet(G_TO),
            I::LocalTee(3),
            I::LocalGet(1),
            I::LocalGet(2),
            I::I32Const(8),
            I::I32Add,
            I::MemoryCopy {
                src_mem: 0,
                dst_mem: 0,
            },
            I::LocalGet(3),
            I::I32Const(8),
            I::I32Add,
            I::LocalGet(2),
            I::I32Const(7),
            I::I32Add,
            I::I32Const(-8),
            I::I32And,
            I::I32Add,
            I::GlobalSet(G_TO),
            I::LocalGet(1),
            I::I32Const(TID_FWD),
            I::I32Store(ma(0, 2)),
            I::LocalGet(1),
            I::LocalGet(3),
            I::I32Const(8),
            I::I32Add,
            I::I32Store(ma(4, 2)),
            I::LocalGet(3),
            I::I32Const(8),
            I::I32Add,
            I::End,
        ],
    ));
    out.push(scan);
    let mut b = vec![
        I::GlobalGet(G_LIVE_LO),
        I::LocalSet(1),
        I::GlobalGet(G_HEAP),
        I::LocalTee(2),
        I::LocalGet(1),
        I::I32Sub,
        I::LocalSet(3),
        I::GlobalGet(G_HEAP_BASE),
        I::LocalGet(3),
        I::I32Add,
        I::LocalGet(1),
        I::I32LeU,
        I::If(BlockType::Result(ValType::I32)),
        I::GlobalGet(G_HEAP_BASE),
        I::Else,
        I::LocalGet(2),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::End,
        I::LocalTee(4),
        I::LocalGet(3),
        I::I32Add,
        I::I32Const(16),
        I::I32Add,
        I::LocalSet(5),
    ];
    b.extend(grow_to(5));
    b.extend([
        I::LocalGet(1),
        I::GlobalSet(G_FROM_LO),
        I::LocalGet(2),
        I::GlobalSet(G_FROM_HI),
        I::LocalGet(4),
        I::GlobalSet(G_TO),
        I::LocalGet(0),
        I::Call(fb + F_FWD),
        I::LocalSet(6),
        I::LocalGet(4),
        I::LocalSet(5),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(5),
        I::GlobalGet(G_TO),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(5),
        I::I32Load(ma(0, 2)),
        I::LocalTee(7),
        I::If(BlockType::Empty),
        I::LocalGet(5),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(7),
        I::Call(fb + F_SCAN),
        I::End,
        I::LocalGet(5),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(5),
        I::I32Load(ma(4, 2)),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::I32Add,
        I::LocalSet(5),
        I::Br(0),
        I::End,
        I::End,
        I::LocalGet(4),
        I::GlobalSet(G_LIVE_LO),
        I::GlobalGet(G_TO),
        I::GlobalSet(G_LIVE_HI),
        I::GlobalGet(G_TO),
        I::GlobalSet(G_HEAP),
        I::I32Const(0),
        I::GlobalSet(G_FROM_LO),
        I::I32Const(0),
        I::GlobalSet(G_FROM_HI),
        I::LocalGet(6),
        I::End,
    ]);
    out.push(build(7, b));
    let mut b = vec![
        I::LocalGet(0),
        I::I32Load(ma(4, 2)),
        I::LocalGet(1),
        I::I32LtU,
        I::If(BlockType::Empty),
    ];
    b.extend(stage_check(0));
    b.extend([
        I::LocalGet(1),
        I::LocalGet(2),
        I::I32Shl,
        I::I32Const(TID_RAW),
        I::Call(fb + F_ALLOC),
        I::LocalTee(3),
        I::LocalGet(0),
        I::I32Load(ma(8, 2)),
        I::LocalGet(0),
        I::I32Load(ma(0, 2)),
        I::LocalGet(2),
        I::I32Shl,
        I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        },
        I::LocalGet(0),
        I::LocalGet(3),
        I::I32Store(ma(8, 2)),
        I::LocalGet(0),
        I::LocalGet(1),
        I::I32Store(ma(4, 2)),
        I::End,
        I::End,
    ]);
    out.push(build(1, b));
    out.extend(reloc_helpers(fb, rscan));
    out
}
