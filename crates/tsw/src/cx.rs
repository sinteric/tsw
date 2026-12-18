use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    ArrowFunctionExpression, Class, Expression, Function, PropertyKey, TSLiteral, TSSignature,
    TSType, TSTypeName, TSTypeOperatorOperator, TSTypeReference, TSUnionType,
};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::budget::Made;
use crate::closures::{LamCx, LamDef};
use crate::consts::ConstDef;
use crate::generics::{GenCx, GenDecl, GenFn};
use crate::handlers::{FnTy, Free, Lift};
use crate::layout::{G_DEPTH, G_SITE, STACK_AT, TID_RAW, ma};
use crate::lits::is_lit_union;
use crate::sites::{STACK_SLOTS, TrapKind};
use crate::sitetable::SiteTable;
use crate::typepass::TypePass;
use crate::types::{
    Alias, AsyncCx, ClassDef, FnSig, Import, Label, LitSet, Local, MAX_TYPE_DEPTH, Narrow, Num,
    ResDef, Ro, StructDef, Ty, UnionDef,
};
use crate::{R, err, err_rule};

#[derive(Clone)]
pub(crate) struct Cx<'s> {
    pub(crate) src: &'s str,
    pub(crate) alloc: &'s Allocator,
    pub(crate) spaces: HashSet<&'s str>,
    pub(crate) structs: Vec<Rc<StructDef>>,
    pub(crate) unions: Vec<UnionDef>,
    pub(crate) lits: Vec<LitSet>,
    pub(crate) arms: Vec<Vec<Ty>>,
    pub(crate) aliases: HashMap<&'s str, Alias<'s>>,
    alias_depth: usize,
    pub(crate) fns: Rc<HashMap<&'s str, FnSig>>,
    pub(crate) types: Vec<(Vec<ValType>, Vec<ValType>)>,
    pub(crate) strings: Rc<HashMap<String, i32>>,
    pub(crate) data: Vec<u8>,
    pub(crate) call_stack: bool,
    pub(crate) code: Vec<I<'static>>,
    pub(crate) locals: Vec<ValType>,
    pub(crate) ck: Option<[u32; 3]>,
    pub(crate) uses_dec: bool,
    pub(crate) uses_numparse: bool,
    pub(crate) n_params: u32,
    pub(crate) scopes: Vec<HashMap<String, Local>>,
    pub(crate) labels: Vec<Label>,
    pub(crate) ret: Ty,
    pub(crate) resources: Vec<ResDef>,
    pub(crate) imports: Vec<Import>,
    pub(crate) host_fns: Rc<HashMap<&'s str, FnSig>>,
    pub(crate) fb: u32,
    pub(crate) keep_idx: Option<u32>,
    pub(crate) tids: Vec<Ty>,
    pub(crate) classes: Vec<Rc<ClassDef>>,
    pub(crate) cur_class: Option<usize>,
    pub(crate) in_ctor: bool,
    pub(crate) await_span: Option<Span>,
    pub(crate) await_slot: Option<(Span, bool)>,
    pub(crate) asy: Option<AsyncCx>,
    pub(crate) guarded: bool,
    pub(crate) var_types: HashMap<u32, Ty>,
    pub(crate) uses_ftos: bool,
    pub(crate) uses_case: bool,
    pub(crate) uses_inbox: bool,
    pub(crate) float_lits: Vec<u32>,
    pub(crate) lam_defs: Vec<LamDef<'s>>,
    pub(crate) lam_stack: Vec<LamCx>,
    pub(crate) lam_active: Vec<usize>,
    pub(crate) fn_ok: bool,
    pub(crate) fn_types: Vec<FnTy>,
    pub(crate) lifts: Vec<Rc<Lift<'s>>>,
    pub(crate) env_ptrs: Vec<Vec<(u32, Ty)>>,
    pub(crate) free: Rc<HashMap<u32, Free>>,
    pub(crate) frozen: Vec<u32>,
    pub(crate) fn_exports: Vec<(String, usize)>,
    pub(crate) fn_params: Vec<crate::wit::FnParam>,
    pub(crate) gcx: GenCx<'s>,
    pub(crate) gtypes: Rc<HashMap<&'s str, GenDecl<'s>>>,
    pub(crate) gfns: Rc<HashMap<&'s str, GenFn<'s>>>,
    pub(crate) ty_insts: Rc<HashMap<(&'s str, Vec<Ty>), Ty>>,
    pub(crate) inst_args: Rc<HashMap<Ty, (&'s str, Vec<Ty>)>>,
    pub(crate) fn_insts: Rc<HashMap<(&'s str, Vec<Ty>), FnSig>>,
    pub(crate) defaults: Rc<HashMap<u32, Vec<Option<&'s Expression<'s>>>>>,
    pub(crate) jobs: Vec<Rc<Job<'s>>>,
    pub(crate) fb_ready: bool,
    pub(crate) pending_classes: Vec<(usize, &'s Class<'s>, GenCx<'s>)>,
    pub(crate) reserved: (usize, usize),
    pub(crate) late: Vec<Import>,
    pub(crate) tagged: bool,
    pub(crate) consts: Vec<ConstDef<'s>>,
    pub(crate) const_names: HashMap<&'s str, usize>,
    pub(crate) later_consts: Vec<&'s str>,
    pub(crate) entry_from: u32,
    pub(crate) ro_init: HashMap<u32, Span>,
    pub(crate) unset_until: HashMap<String, u32>,
    pub(crate) in_const: bool,
    pub(crate) tp: TypePass<'s>,
    pub(crate) boundary: Rc<HashMap<String, (Vec<Ty>, Ty)>>,
    pub(crate) wit_imports: Vec<(String, Vec<Ty>, Ty)>,
    pub(crate) narrow: HashMap<String, Narrow>,
    pub(crate) cur_span: Span,
    pub(crate) sites: Rc<RefCell<SiteTable>>,
    pub(crate) body_span: Option<Span>,
    pub(crate) made: Option<Made>,
}

#[derive(Clone)]
pub(crate) enum Job<'s> {
    Plain {
        f: &'s Function<'s>,
        sig: FnSig,
        this: Option<usize>,
        gcx: GenCx<'s>,
    },
    Ctor {
        cls: usize,
        c: &'s Class<'s>,
        gcx: GenCx<'s>,
    },
    ABody {
        f: &'s Function<'s>,
        sig: FnSig,
        this: Option<usize>,
        frame: usize,
        gcx: GenCx<'s>,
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
    KBody {
        f: &'s ArrowFunctionExpression<'s>,
        sig: FnSig,
        caps: Vec<(String, Ty)>,
        frame: usize,
        gcx: GenCx<'s>,
    },
}

impl<'s> Cx<'s> {
    pub(crate) fn new(src: &'s str, alloc: &'s Allocator, free: HashMap<u32, Free>) -> Self {
        Cx {
            src,
            alloc,
            spaces: HashSet::new(),
            structs: vec![],
            unions: vec![],
            lits: vec![],
            arms: vec![],
            aliases: HashMap::new(),
            alias_depth: 0,
            fns: Rc::default(),
            types: vec![],
            strings: Rc::default(),
            data: vec![0u8; STACK_AT as usize],
            call_stack: false,
            code: vec![],
            locals: vec![],
            ck: None,
            uses_dec: false,
            uses_numparse: false,
            n_params: 0,
            scopes: vec![],
            labels: vec![],
            ret: Ty::Void,
            resources: vec![],
            imports: vec![],
            host_fns: Rc::default(),
            fb: 0,
            keep_idx: None,
            tids: vec![],
            classes: vec![],
            cur_class: None,
            in_ctor: false,
            await_span: None,
            await_slot: None,
            asy: None,
            guarded: false,
            var_types: HashMap::new(),
            uses_ftos: false,
            uses_case: false,
            uses_inbox: false,
            float_lits: vec![],
            lam_defs: vec![],
            lam_stack: vec![],
            lam_active: vec![],
            fn_ok: false,
            fn_types: vec![],
            lifts: vec![],
            env_ptrs: vec![],
            free: Rc::new(free),
            frozen: vec![],
            fn_exports: vec![],
            fn_params: vec![],
            gcx: GenCx::default(),
            gtypes: Rc::default(),
            gfns: Rc::default(),
            ty_insts: Rc::default(),
            inst_args: Rc::default(),
            fn_insts: Rc::default(),
            defaults: Rc::default(),
            jobs: vec![],
            fb_ready: false,
            pending_classes: vec![],
            reserved: (0, 0),
            late: vec![],
            tagged: false,
            consts: vec![],
            const_names: HashMap::new(),
            later_consts: vec![],
            entry_from: 0,
            ro_init: HashMap::new(),
            unset_until: HashMap::new(),
            in_const: false,
            tp: TypePass::default(),
            boundary: Rc::default(),
            wit_imports: vec![],
            narrow: HashMap::new(),
            cur_span: Span::default(),
            sites: Rc::default(),
            body_span: None,
            made: None,
        }
    }

    pub(crate) fn ty_name(&self, t: &Ty) -> String {
        match t {
            Ty::I64 => "i64".into(),
            Ty::F64 => "f64".into(),
            Ty::Bool => "boolean".into(),
            Ty::Str => "string".into(),
            Ty::Dec => "decimal".into(),
            Ty::Places => "Places".into(),
            Ty::Void => "void".into(),
            Ty::NullLit => "null".into(),
            Ty::Struct(i, r) => ro_name(&self.structs[*i].name, *r),
            Ty::Union(i, r) => ro_name(&self.unions[*i].name, *r),
            Ty::Variant(u, v, r) => {
                format!(
                    "{} (kind \"{}\")",
                    ro_name(&self.unions[*u].name, *r),
                    self.unions[*u].variants[*v].kind
                )
            }
            Ty::Array(t, ro) => {
                let el = self.ty_name(t);
                let el = if el.contains(' ') {
                    format!("({el})")
                } else {
                    el
                };
                if *ro {
                    format!("readonly {el}[]")
                } else {
                    format!("{el}[]")
                }
            }
            Ty::Null(t) => format!("{} | null", self.ty_name(t)),
            Ty::Res(i) => self.resources[*i].name.clone(),
            Ty::Lits(i) => self.lits_name(*i),
            Ty::Fn(k) => {
                let ps: Vec<String> = self.fn_types[*k]
                    .params
                    .iter()
                    .map(|t| self.ty_name(t))
                    .collect();
                let ret = self.ty_name(&self.fn_types[*k].ret);
                if self.fn_types[*k].asy {
                    format!("({}) => Promise<{ret}>", ps.join(", "))
                } else {
                    format!("({}) => {ret}", ps.join(", "))
                }
            }
            Ty::Arms(k) => self.arms[*k]
                .iter()
                .map(|t| self.ty_name(t))
                .collect::<Vec<_>>()
                .join(" | "),
        }
    }

    pub(crate) fn tid_of(&mut self, t: &Ty) -> i32 {
        let key = match t.plain() {
            Ty::Variant(u, _, _) => Ty::Union(u, Ro::Mut),
            k @ (Ty::Struct(..) | Ty::Union(..) | Ty::Array(..)) => k,
            _ => return TID_RAW,
        };
        let pos = match self.tids.iter().position(|x| *x == key) {
            Some(p) => p,
            None => {
                self.tids.push(key);
                self.tids.len() - 1
            }
        };
        1 + pos as i32
    }

    pub(crate) fn type_idx(&mut self, p: Vec<ValType>, r: Vec<ValType>) -> u32 {
        if let Some(i) = self.types.iter().position(|(a, b)| *a == p && *b == r) {
            return i as u32;
        }
        self.types.push((p, r));
        (self.types.len() - 1) as u32
    }

    pub(crate) fn block_type(&mut self, t: &Ty) -> BlockType {
        let v = t.vals();
        match v.len() {
            0 => BlockType::Empty,
            1 => BlockType::Result(v[0]),
            _ => BlockType::FunctionType(self.type_idx(vec![], v)),
        }
    }

    pub(crate) fn intern(&mut self, s: &str) -> i32 {
        if let Some(p) = self.strings.get(s) {
            return *p;
        }
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        let p = self.data.len() as i32;
        self.data.extend_from_slice(&(s.len() as u32).to_le_bytes());
        self.data
            .extend_from_slice(&(s.encode_utf16().count() as u32).to_le_bytes());
        self.data.extend_from_slice(s.as_bytes());
        Rc::make_mut(&mut self.strings).insert(s.to_owned(), p);
        p
    }

    pub(crate) fn intern_dec(&mut self, bytes: [u8; 16]) -> i32 {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        let p = self.data.len() as i32;
        self.data.extend_from_slice(&bytes);
        p
    }

    pub(crate) fn e(&mut self, i: I<'static>) {
        match i {
            I::Call(_) | I::CallIndirect { .. } => {
                let id = self.mark(TrapKind::Call);
                if self.call_stack {
                    self.code.extend([
                        I::GlobalGet(G_DEPTH),
                        I::I32Const(STACK_SLOTS as i32 - 1),
                        I::I32And,
                        I::I32Const(2),
                        I::I32Shl,
                        I::I32Const(id),
                        I::I32Store(ma(STACK_AT, 2)),
                        I::GlobalGet(G_DEPTH),
                        I::I32Const(1),
                        I::I32Add,
                        I::GlobalSet(G_DEPTH),
                        i,
                        I::GlobalGet(G_DEPTH),
                        I::I32Const(1),
                        I::I32Sub,
                        I::GlobalSet(G_DEPTH),
                    ]);
                    return;
                }
            }
            I::Unreachable => {
                self.mark(TrapKind::Stop);
            }
            _ => {}
        }
        self.code.push(i);
    }

    pub(crate) fn keep_call_stack(&mut self, on: bool) {
        self.call_stack = on;
        if on {
            self.data
                .resize(STACK_AT as usize + STACK_SLOTS as usize * 4, 0);
        }
    }

    pub(crate) fn mark(&mut self, kind: TrapKind) -> i32 {
        let id = if self.cur_span.is_empty() {
            crate::sites::site_value(0, kind)
        } else {
            self.sites.borrow_mut().id(self.cur_span, kind)
        };
        self.code.push(I::I32Const(id));
        self.code.push(I::GlobalSet(G_SITE));
        id
    }

    pub(crate) fn trap(&mut self, kind: TrapKind) {
        self.mark(kind);
        self.code.push(I::Unreachable);
    }

    pub(crate) fn marked(&mut self, kind: TrapKind, i: I<'static>) {
        self.mark(kind);
        self.code.push(i);
    }

    pub(crate) fn new_local(&mut self, t: &Ty) -> u32 {
        let idx = self.n_params + self.locals.len() as u32;
        self.locals.extend(t.vals());
        idx
    }

    pub(crate) fn drop_locals(&mut self, len: usize) {
        self.locals.truncate(len);
        let end = self.n_params + len as u32;
        if self.ck.is_some_and(|c| c.iter().any(|&l| l >= end)) {
            self.ck = None;
        }
    }

    pub(crate) fn zero(&mut self, v: ValType) {
        self.e(match v {
            ValType::I64 => I::I64Const(0),
            ValType::F64 => I::F64Const(0.0.into()),
            _ => I::I32Const(0),
        });
    }

    pub(crate) fn get_vals(&mut self, idx: u32, t: &Ty) {
        for k in 0..t.vals().len() as u32 {
            self.e(I::LocalGet(idx + k));
        }
    }

    pub(crate) fn set_vals(&mut self, idx: u32, t: &Ty) {
        for k in (0..t.vals().len() as u32).rev() {
            self.e(I::LocalSet(idx + k));
        }
    }

    pub(crate) fn tmp(&mut self, v: ValType) -> u32 {
        let idx = self.n_params + self.locals.len() as u32;
        self.locals.push(v);
        idx
    }

    pub(crate) fn lookup(&self, n: &str) -> Option<&Local> {
        self.scopes.iter().rev().find_map(|s| s.get(n))
    }

    pub(crate) fn qualify(&self, space: &str, name: &str) -> &'s str {
        self.alloc.alloc_str(&format!("{space}.{name}"))
    }

    pub(crate) fn space_fn(&self, e: &Expression<'s>) -> Option<&'s str> {
        let Expression::StaticMemberExpression(m) = e else {
            return None;
        };
        let Expression::Identifier(id) = &m.object else {
            return None;
        };
        let space = id.name.as_str();
        if !self.spaces.contains(space) || self.lookup(space).is_some() {
            return None;
        }
        Some(self.qualify(space, m.property.name.as_str()))
    }

    pub(crate) fn narrow_null(&mut self, names: &[&str]) {
        for n in names {
            if let Some(l) = self.lookup(n).cloned()
                && !l.mutable
                && let Ty::Null(inner) = &l.ty
            {
                let nl = Local {
                    ty: (**inner).clone(),
                    ..l
                };
                self.scopes.last_mut().unwrap().insert(n.to_string(), nl);
            }
        }
    }

    pub(crate) fn splice(&mut self, code: impl IntoIterator<Item = I<'static>>) {
        self.code.extend(code);
    }

    pub(crate) fn buffered<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> R<T>,
    ) -> R<(T, Vec<I<'static>>)> {
        let saved = std::mem::take(&mut self.code);
        let r = f(self);
        let got = std::mem::replace(&mut self.code, saved);
        Ok((r?, got))
    }

    fn resolve_union(&mut self, u: &'s TSUnionType<'s>) -> R<Ty> {
        if let Some(t) = self.resolve_lits(u)? {
            return Ok(t);
        }
        let mut has_null = false;
        let mut rest = vec![];
        for m in &u.types {
            match m {
                TSType::TSNullKeyword(_) => has_null = true,
                TSType::TSUndefinedKeyword(k) => {
                    return err_rule(
                        k.span,
                        "no-undefined",
                        "`undefined` does not exist here: use `T | null`",
                    );
                }
                _ => rest.push(m),
            }
        }
        if !has_null && rest.len() > 1 && self.fn_ok {
            return self.arms_of(u.span, &rest);
        }
        if has_null && rest.len() == 1 {
            let inner = self.resolve(rest[0])?;
            if matches!(inner, Ty::Null(_)) && self.is_param(rest[0]) {
                return Ok(inner);
            }
            if matches!(inner, Ty::Null(_)) {
                return err(u.span, "`T | null | null`");
            }
            Ok(Ty::Null(Box::new(inner)))
        } else {
            err(
                u.span,
                "a union of object types must be named with `type X = ...`; other unions are only `T | null`",
            )
        }
    }

    fn arms_of(&mut self, span: Span, rest: &[&'s TSType<'s>]) -> R<Ty> {
        let mut arms: Vec<Ty> = vec![];
        for m in rest {
            let t = self.resolve(m)?;
            if matches!(t, Ty::Fn(_) | Ty::Void | Ty::NullLit | Ty::Arms(_)) {
                return err(
                    m.span(),
                    format!(
                        "{} cannot be one type of a union that goes to the host",
                        self.ty_name(&t)
                    ),
                );
            }
            if arms.iter().any(|a| a.plain() == t.plain()) {
                return err(span, format!("{} is in this union twice", self.ty_name(&t)));
            }
            arms.push(t);
        }
        self.arms.push(arms);
        Ok(Ty::Arms(self.arms.len() - 1))
    }

    fn resolve_ref(&mut self, r: &'s TSTypeReference<'s>) -> R<Ty> {
        let TSTypeName::IdentifierReference(id) = &r.type_name else {
            return err(r.span, "qualified type names are not supported");
        };
        if r.type_arguments.is_some() && id.name.as_str() == "Promise" {
            return err_rule(
                r.span,
                "no-promise-parameter",
                "`Promise<T>` is only allowed as the return type of an async function: await the call where you need the value",
            );
        }
        let n = id.name.as_str();
        if let Some(ta) = &r.type_arguments
            && matches!(n, "Readonly" | "ReadonlyArray")
        {
            return self.readonly_ref(n, &ta.params, r.span);
        }
        if let Some(t) = self.generic_ref(n, r.type_arguments.as_deref(), r.span)? {
            return Ok(t);
        }
        Ok(match n {
            "i64" => Ty::I64,
            "f64" => Ty::F64,
            "decimal" => Ty::Dec,
            "Places" => Ty::Places,
            n if Num::of(n).is_some() && !self.aliases.contains_key(n) => {
                return err_rule(
                    r.span,
                    "narrow-at-host",
                    format!(
                        "`{n}` is only for a parameter or the result of a host function: use `{}` here; it converts when it crosses",
                        if n == "f32" { "f64" } else { "i64" }
                    ),
                );
            }
            n => match self.aliases.get(n) {
                Some(Alias::Struct(i)) => Ty::Struct(*i, Ro::Mut),
                Some(Alias::Union(i)) => Ty::Union(*i, Ro::Mut),
                Some(Alias::Res(i)) => Ty::Res(*i),
                Some(Alias::Plain(t)) => {
                    let t: &'s TSType<'s> = t;
                    let named = is_lit_union(t);
                    if self.alias_depth >= MAX_TYPE_DEPTH {
                        return err(
                            r.span,
                            format!(
                                "type `{n}` names itself, or names other types more than {MAX_TYPE_DEPTH} levels deep: write out the type it stands for"
                            ),
                        );
                    }
                    self.alias_depth += 1;
                    let t = self.resolve(t);
                    self.alias_depth -= 1;
                    let t = t?;
                    if named {
                        self.name_lits(&t, n);
                    }
                    t
                }
                None => return err(r.span, format!("unknown type `{n}`")),
            },
        })
    }

    pub(crate) fn resolve(&mut self, t: &'s TSType<'s>) -> R<Ty> {
        Ok(match t {
            TSType::TSBooleanKeyword(_) => Ty::Bool,
            TSType::TSStringKeyword(_) => Ty::Str,
            TSType::TSVoidKeyword(_) => Ty::Void,
            TSType::TSNumberKeyword(_) => Ty::F64,
            TSType::TSAnyKeyword(k) => return err(k.span, "`any` is not allowed"),
            TSType::TSUnknownKeyword(k) => return err(k.span, "`unknown` is not allowed"),
            TSType::TSUndefinedKeyword(k) => {
                return err_rule(
                    k.span,
                    "no-undefined",
                    "`undefined` does not exist here: use `T | null`",
                );
            }
            TSType::TSNullKeyword(k) => return err(k.span, "write `T | null`, not bare `null`"),
            TSType::TSParenthesizedType(p) => self.resolve(&p.type_annotation)?,
            TSType::TSArrayType(a) => {
                let el = self.resolve(&a.element_type)?;
                self.resolve_array(el, a.span)?
            }
            TSType::TSTypeOperatorType(o) if o.operator == TSTypeOperatorOperator::Readonly => {
                match self.resolve(&o.type_annotation)? {
                    Ty::Array(el, _) => Ty::Array(el, true),
                    _ => {
                        return err(
                            o.span,
                            "`readonly` here is for arrays, `readonly T[]`; for an object type write `Readonly<T>`",
                        );
                    }
                }
            }
            TSType::TSUnionType(u) => self.resolve_union(u)?,
            TSType::TSLiteralType(l) => self.single_lit(l)?,
            TSType::TSTypeReference(r) => self.resolve_ref(r)?,
            TSType::TSFunctionType(f) => self.fn_type(f)?,
            TSType::TSTypeLiteral(l) => {
                return err(l.span, "object types must be named with `type X = { ... }`");
            }
            TSType::TSConditionalType(c) => {
                return err_rule(
                    c.span,
                    "no-conditional-types",
                    "conditional types (`A extends B ? X : Y`) are not supported: name each type you need",
                );
            }
            TSType::TSMappedType(m) => {
                return err_rule(
                    m.span,
                    "no-mapped-types",
                    "mapped types (`{ [K in ...]: ... }`) are not supported: write the object type out",
                );
            }
            other => return err(other.span(), "this type form is not supported"),
        })
    }

    fn is_param(&self, t: &TSType<'_>) -> bool {
        match t {
            TSType::TSTypeReference(r) if r.type_arguments.is_none() => match &r.type_name {
                TSTypeName::IdentifierReference(id) => self.gcx.get(id.name.as_str()).is_some(),
                _ => false,
            },
            _ => false,
        }
    }

    fn resolve_array(&self, el: Ty, span: Span) -> R<Ty> {
        if matches!(el, Ty::NullLit | Ty::Void) {
            return err(span, "an array needs an element type that holds a value");
        }
        let t = Ty::arr(el);
        if t.too_deep() {
            return err(span, too_deep_msg());
        }
        Ok(t)
    }

    fn readonly_ref(&mut self, name: &str, args: &'s [TSType<'s>], span: Span) -> R<Ty> {
        match (name, args) {
            ("Readonly", [t]) => self.readonly_of(t, span),
            ("ReadonlyArray", [t]) => {
                let el = self.resolve(t)?;
                match self.resolve_array(el, span)? {
                    Ty::Array(el, _) => Ok(Ty::Array(el, true)),
                    _ => unreachable!(),
                }
            }
            _ => err(span, format!("`{name}` takes one type argument")),
        }
    }

    fn readonly_of(&mut self, t: &'s TSType<'s>, span: Span) -> R<Ty> {
        let inner = self.resolve(t)?;
        let base = match &inner {
            Ty::Null(x) => &**x,
            x => x,
        };
        match base {
            Ty::Struct(i, _) if self.structs[*i].cls.is_some() => {
                let n = &self.structs[*i].name;
                err(
                    span,
                    format!(
                        "{n} is a class, which changes through its methods, so `Readonly<{n}>` is not supported: use an object type, `type T = {{ ... }}`"
                    ),
                )
            }
            Ty::Struct(..) | Ty::Union(..) | Ty::Array(..) => Ok(inner.deep()),
            _ => err(
                span,
                format!(
                    "`Readonly<T>` is for object and array types; {} never changes, so write it without `Readonly`",
                    self.ty_name(&inner)
                ),
            ),
        }
    }

    pub(crate) fn fields(
        &mut self,
        members: &'s [TSSignature<'s>],
        kind_out: Option<&mut Option<String>>,
    ) -> R<Fields> {
        let mut out = vec![];
        let mut ro = vec![];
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
            if name == "kind"
                && let TSType::TSLiteralType(lt) = &ta.type_annotation
                && let TSLiteral::StringLiteral(s) = &lt.literal
            {
                kind = Some(s.value.as_str().unwrap_or("").to_owned());
                continue;
            }
            let t = self.resolve(&ta.type_annotation)?;
            if out.iter().any(|(n, _)| n == name) {
                return err(p.span, format!("duplicate field `{name}`"));
            }
            out.push((name.to_owned(), t));
            ro.push(p.readonly);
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
        Ok((out, ro))
    }
}

type Fields = (Vec<(String, Ty)>, Vec<bool>);

fn ro_name(name: &str, r: Ro) -> String {
    match r {
        Ro::Mut => name.to_owned(),
        Ro::Parts => format!("{name} (a copy whose parts are readonly)"),
        Ro::Deep => format!("Readonly<{name}>"),
    }
}

pub(crate) fn too_deep_msg() -> String {
    format!(
        "arrays nest more than {MAX_TYPE_DEPTH} levels deep here: keep the inner levels in a class with a field"
    )
}
