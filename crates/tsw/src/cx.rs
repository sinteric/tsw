use std::collections::HashMap;

use oxc_ast::ast::{
    Class, Function, PropertyKey, TSLiteral, TSSignature, TSType, TSTypeName,
    TSTypeOperatorOperator,
};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::closures::{LamCx, LamDef};
use crate::consts::ConstDef;
use crate::generics::{GenCx, GenDecl, GenFn};
use crate::handlers::{FnTy, Free, Lift};
use crate::layout::{F_LIFT_STR, F_WB, RET_AREA, STR_HEAD, TID_RAW, ma};
use crate::types::{
    Alias, AsyncCx, ClassDef, FnSig, Import, Label, Local, MAX_TYPE_DEPTH, ResDef, Ro, StructDef,
    Ty, UnionDef,
};
use crate::{R, err};

pub(crate) struct Cx<'s> {
    pub(crate) src: &'s str,
    pub(crate) structs: Vec<StructDef>,
    pub(crate) unions: Vec<UnionDef>,
    pub(crate) aliases: HashMap<&'s str, Alias<'s>>,
    alias_depth: usize,
    pub(crate) fns: HashMap<&'s str, FnSig>,
    pub(crate) types: Vec<(Vec<ValType>, Vec<ValType>)>,
    pub(crate) strings: HashMap<String, i32>,
    pub(crate) data: Vec<u8>,
    pub(crate) code: Vec<I<'static>>,
    pub(crate) locals: Vec<ValType>,
    pub(crate) ck: Option<[u32; 3]>,
    pub(crate) n_params: u32,
    pub(crate) scopes: Vec<HashMap<String, Local>>,
    pub(crate) labels: Vec<Label>,
    pub(crate) ret: Ty,
    pub(crate) resources: Vec<ResDef>,
    pub(crate) imports: Vec<Import>,
    pub(crate) host_fns: HashMap<&'s str, FnSig>,
    pub(crate) fb: u32,
    pub(crate) keep_idx: Option<u32>,
    pub(crate) tids: Vec<Ty>,
    pub(crate) stage_scope: Vec<usize>,
    pub(crate) classes: Vec<ClassDef>,
    pub(crate) cur_class: Option<usize>,
    pub(crate) in_ctor: bool,
    pub(crate) await_span: Option<Span>,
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
    pub(crate) lifts: Vec<Lift<'s>>,
    pub(crate) env_ptrs: Vec<Vec<(u32, Ty)>>,
    pub(crate) free: HashMap<u32, Free>,
    pub(crate) frozen: Vec<u32>,
    pub(crate) fn_exports: Vec<(String, usize)>,
    pub(crate) gcx: GenCx<'s>,
    pub(crate) gtypes: HashMap<&'s str, GenDecl<'s>>,
    pub(crate) gfns: HashMap<&'s str, GenFn<'s>>,
    pub(crate) ty_insts: HashMap<(&'s str, Vec<Ty>), Ty>,
    pub(crate) inst_args: HashMap<Ty, (&'s str, Vec<Ty>)>,
    pub(crate) fn_insts: HashMap<(&'s str, Vec<Ty>), FnSig>,
    pub(crate) jobs: Vec<Job<'s>>,
    pub(crate) fb_ready: bool,
    pub(crate) pending_classes: Vec<(usize, &'s Class<'s>, GenCx<'s>)>,
    pub(crate) reserved: (usize, usize),
    pub(crate) late: Vec<Import>,
    pub(crate) tagged: bool,
    pub(crate) consts: Vec<ConstDef<'s>>,
    pub(crate) const_names: HashMap<&'s str, usize>,
    pub(crate) later_consts: Vec<&'s str>,
    pub(crate) ro_init: HashMap<u32, Span>,
    pub(crate) in_const: bool,
    pub(crate) typed: Vec<Typed>,
    pub(crate) boundary: HashMap<String, (Vec<Ty>, Ty)>,
}

pub(crate) fn host_vals(params: &[Ty], ret: &Ty) -> (Vec<ValType>, Vec<ValType>) {
    let mut pv = vec![];
    for t in params {
        if *t == Ty::Str {
            pv.extend([ValType::I32, ValType::I32]);
        } else {
            pv.extend(t.vals());
        }
    }
    if *ret == Ty::Str {
        pv.push(ValType::I32);
        return (pv, vec![]);
    }
    (pv, ret.vals())
}

pub(crate) struct Typed {
    pub(crate) node: usize,
    pub(crate) scopes: usize,
    pub(crate) ty: Ty,
    pub(crate) code: Option<Vec<I<'static>>>,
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
}

impl<'s> Cx<'s> {
    pub(crate) fn new(src: &'s str, free: HashMap<u32, Free>) -> Self {
        Cx {
            src,
            structs: vec![],
            unions: vec![],
            aliases: HashMap::new(),
            alias_depth: 0,
            fns: HashMap::new(),
            types: vec![],
            strings: HashMap::new(),
            data: vec![0u8; 24],
            code: vec![],
            locals: vec![],
            ck: None,
            n_params: 0,
            scopes: vec![],
            labels: vec![],
            ret: Ty::Void,
            resources: vec![],
            imports: vec![],
            host_fns: HashMap::new(),
            fb: 0,
            keep_idx: None,
            tids: vec![],
            stage_scope: vec![],
            classes: vec![],
            cur_class: None,
            in_ctor: false,
            await_span: None,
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
            free,
            frozen: vec![],
            fn_exports: vec![],
            gcx: GenCx::default(),
            gtypes: HashMap::new(),
            gfns: HashMap::new(),
            ty_insts: HashMap::new(),
            inst_args: HashMap::new(),
            fn_insts: HashMap::new(),
            jobs: vec![],
            fb_ready: false,
            pending_classes: vec![],
            reserved: (0, 0),
            late: vec![],
            tagged: false,
            consts: vec![],
            const_names: HashMap::new(),
            later_consts: vec![],
            ro_init: HashMap::new(),
            in_const: false,
            typed: vec![],
            boundary: HashMap::new(),
        }
    }

    pub(crate) fn ty_name(&self, t: &Ty) -> String {
        match t {
            Ty::I64 => "i64".into(),
            Ty::F64 => "f64".into(),
            Ty::Bool => "boolean".into(),
            Ty::Str => "string".into(),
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
            Ty::Fn(k) => {
                let ps: Vec<String> = self.fn_types[*k]
                    .params
                    .iter()
                    .map(|t| self.ty_name(t))
                    .collect();
                format!(
                    "({}) => {}",
                    ps.join(", "),
                    self.ty_name(&self.fn_types[*k].ret)
                )
            }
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

    pub(crate) fn barrier(&mut self, t: &Ty, target: u32) {
        if t.is_ptr() || matches!(t, Ty::Null(x) if x.is_ptr()) {
            let v = self.tmp(ValType::I32);
            self.e(I::LocalTee(v));
            self.e(I::LocalGet(target));
            self.e(I::LocalGet(v));
            self.e(I::Call(self.fb + F_WB));
        }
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
        while self.data.len() % 4 != 0 {
            self.data.push(0);
        }
        let p = self.data.len() as i32;
        self.data.extend_from_slice(&(s.len() as u32).to_le_bytes());
        self.data
            .extend_from_slice(&(s.encode_utf16().count() as u32).to_le_bytes());
        self.data.extend_from_slice(s.as_bytes());
        self.strings.insert(s.to_string(), p);
        p
    }

    pub(crate) fn e(&mut self, i: I<'static>) {
        self.code.push(i);
    }

    pub(crate) fn call_import(&mut self, idx: u32, params: &[Ty], ret: &Ty) {
        if idx >= self.fb {
            self.e(I::Call(idx));
            return;
        }
        self.lower_args(params);
        if *ret == Ty::Str {
            self.e(I::I32Const(RET_AREA));
        }
        self.e(I::Call(idx));
        if *ret == Ty::Str {
            self.uses_inbox = true;
            self.e(I::I32Const(RET_AREA));
            self.e(I::I32Load(ma(0, 2)));
            self.e(I::I32Const(RET_AREA));
            self.e(I::I32Load(ma(4, 2)));
            self.e(I::Call(self.fb + F_LIFT_STR));
        }
    }

    pub(crate) fn lower_args(&mut self, params: &[Ty]) {
        if !params.contains(&Ty::Str) {
            return;
        }
        let mut spilled = vec![];
        for t in params.iter().rev() {
            let vals = t.vals();
            let mut ls = vec![];
            for v in vals.iter().rev() {
                let l = self.tmp(*v);
                self.e(I::LocalSet(l));
                ls.push(l);
            }
            ls.reverse();
            spilled.push((t.clone(), ls));
        }
        spilled.reverse();
        for (t, ls) in spilled {
            if t == Ty::Str {
                let p = ls[0];
                self.e(I::LocalGet(p));
                self.e(I::I32Const(STR_HEAD));
                self.e(I::I32Add);
                self.e(I::LocalGet(p));
                self.e(I::I32Load(ma(0, 2)));
            } else {
                for l in ls {
                    self.e(I::LocalGet(l));
                }
            }
        }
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

    pub(crate) fn tmp(&mut self, v: ValType) -> u32 {
        let idx = self.n_params + self.locals.len() as u32;
        self.locals.push(v);
        idx
    }

    pub(crate) fn lookup(&self, n: &str) -> Option<&Local> {
        self.scopes.iter().rev().find_map(|s| s.get(n))
    }

    pub(crate) fn narrow_null(&mut self, names: &[&str]) {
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

    pub(crate) fn buffered<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> R<T>,
    ) -> R<(T, Vec<I<'static>>)> {
        let saved = std::mem::take(&mut self.code);
        let r = f(self);
        let got = std::mem::replace(&mut self.code, saved);
        Ok((r?, got))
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
                return err(k.span, "`undefined` does not exist here: use `T | null`");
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
                    if matches!(inner, Ty::Null(_)) && self.is_param(rest[0]) {
                        return Ok(inner);
                    }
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
                let n = id.name.as_str();
                if let Some(ta) = &r.type_arguments
                    && matches!(n, "Readonly" | "ReadonlyArray")
                {
                    return self.readonly_ref(n, &ta.params, r.span);
                }
                if let Some(t) = self.generic_ref(n, r.type_arguments.as_deref(), r.span)? {
                    return Ok(t);
                }
                match n {
                    "i64" => Ty::I64,
                    "f64" => Ty::F64,
                    n => match self.aliases.get(n) {
                        Some(Alias::Struct(i)) => Ty::Struct(*i, Ro::Mut),
                        Some(Alias::Union(i)) => Ty::Union(*i, Ro::Mut),
                        Some(Alias::Res(i)) => Ty::Res(*i),
                        Some(Alias::Plain(t)) => {
                            let t: &'s TSType<'s> = t;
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
                            t?
                        }
                        None => return err(r.span, format!("unknown type `{n}`")),
                    },
                }
            }
            TSType::TSFunctionType(f) => self.fn_type(f)?,
            TSType::TSTypeLiteral(l) => {
                return err(l.span, "object types must be named with `type X = { ... }`");
            }
            TSType::TSConditionalType(c) => {
                return err(
                    c.span,
                    "conditional types (`A extends B ? X : Y`) are not supported: name each type you need",
                );
            }
            TSType::TSMappedType(m) => {
                return err(
                    m.span,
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
        if matches!(el, Ty::Null(_) | Ty::Void) {
            return err(span, "arrays of nullable values are not supported yet");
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
