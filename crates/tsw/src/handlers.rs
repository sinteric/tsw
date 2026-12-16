use std::collections::HashMap;

use oxc_ast::AstKind;
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, Expression, IdentifierReference, TSFunctionType,
};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::cx::Cx;
use crate::generics::GenCx;
use crate::layout::{ENV_TID, F_ALLOC, F_FPUSH, F_LIFT_STR, F_RESERVE, F_SRET, F_WB, G_FNS, ma};
use crate::syntax::unparen;
use crate::types::Ty;
use crate::{R, err};

type Sig = (Vec<ValType>, Vec<ValType>);

#[derive(Clone, PartialEq)]
pub(crate) struct FnTy {
    pub(crate) params: Vec<Ty>,
    pub(crate) ret: Ty,
}

#[derive(Clone, Copy)]
pub(crate) enum LiftBody<'s> {
    Arrow(&'s ArrowFunctionExpression<'s>),
    Top(&'s str),
}

pub(crate) struct Lift<'s> {
    pub(crate) gcx: GenCx<'s>,
    pub(crate) body: LiftBody<'s>,
    pub(crate) ty: usize,
    pub(crate) caps: Vec<(String, Ty)>,
}

pub(crate) struct Free {
    pub(crate) names: Vec<String>,
    pub(crate) this: Option<Span>,
}

pub(crate) fn free_names(sem: &Semantic) -> HashMap<u32, Free> {
    let mut arrows: Vec<Span> = vec![];
    let mut refs = vec![];
    let mut thises = vec![];
    for n in sem.nodes().iter() {
        match n.kind() {
            AstKind::ArrowFunctionExpression(a) => arrows.push(a.span),
            AstKind::IdentifierReference(id) => refs.push(id),
            AstKind::ThisExpression(t) => thises.push(t.span),
            _ => {}
        }
    }
    let inside = |outer: Span, s: Span| outer.start <= s.start && s.end <= outer.end;
    let mut out = HashMap::new();
    for a in arrows {
        let mut names: Vec<String> = vec![];
        for id in &refs {
            if !inside(a, id.span) {
                continue;
            }
            let r = sem.scoping().get_reference(id.reference_id());
            let Some(sym) = r.symbol_id() else {
                continue;
            };
            if inside(a, sem.scoping().symbol_span(sym)) {
                continue;
            }
            let name = id.name.to_string();
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let this = thises.iter().copied().find(|t| inside(a, *t));
        out.insert(a.start, Free { names, this });
    }
    out
}

fn host_value(t: &Ty) -> bool {
    matches!(t, Ty::I64 | Ty::F64 | Ty::Bool | Ty::Res(_))
}

impl<'s> Cx<'s> {
    pub(crate) fn fn_type(&mut self, f: &'s TSFunctionType<'s>) -> R<Ty> {
        if !self.fn_ok {
            return err(
                f.span,
                "a function type is only written on a parameter of a declared host function or resource method: inside the program, call a local function or pass it to an array method",
            );
        }
        self.fn_ok = false;
        let r = self.fn_type_inner(f);
        self.fn_ok = true;
        r
    }

    fn fn_type_inner(&mut self, f: &'s TSFunctionType<'s>) -> R<Ty> {
        if f.type_parameters.is_some() || f.params.rest.is_some() || f.this_param.is_some() {
            return err(f.span, "a host function type is `(a: T, b: U) => R`");
        }
        let mut params = vec![];
        for p in &f.params.items {
            let Some(ta) = &p.type_annotation else {
                return err(p.span, "parameter needs a type");
            };
            let t = self.resolve(&ta.type_annotation)?;
            if !host_value(&t) && t != Ty::Str {
                return err(
                    p.span,
                    format!(
                        "a function the host keeps takes i64, f64, boolean, a resource or string, not {}: take a key and look the rest up inside the function",
                        self.ty_name(&t)
                    ),
                );
            }
            params.push(t);
        }
        let ret = self.resolve(&f.return_type.type_annotation)?;
        if !host_value(&ret) && !matches!(ret, Ty::Str | Ty::Void) {
            return err(
                f.return_type.span,
                format!(
                    "a function the host keeps returns i64, f64, boolean, a resource, string or void, not {}",
                    self.ty_name(&ret)
                ),
            );
        }
        let ft = FnTy { params, ret };
        let k = match self.fn_types.iter().position(|x| *x == ft) {
            Some(k) => k,
            None => {
                self.fn_types.push(ft);
                self.fn_types.len() - 1
            }
        };
        Ok(Ty::Fn(k))
    }

    pub(crate) fn escape(&mut self, e: &'s Expression<'s>, k: usize) -> R<Ty> {
        if self.asy.is_some() {
            return err(
                e.span(),
                "an async function does not hand functions to the host yet: hand it over from a function without `await`, like `function keep(n: i64): void { later(() => n); }`",
            );
        }
        let ft = self.fn_types[k].clone();
        let (body, caps) = match unparen(e) {
            Expression::ArrowFunctionExpression(f) => {
                self.lambda_shape(f)?;
                self.arrow_fits(f, &ft.params, &ft.ret)?;
                let caps = self.captures(f, None)?;
                (LiftBody::Arrow(f), caps)
            }
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                match self.lookup(n).map(|l| l.lam) {
                    Some(Some(j)) => {
                        let (f, scope) = (self.lam_defs[j].f, self.lam_defs[j].scope);
                        if self.lam_defs[j].params != ft.params {
                            return err(id.span, self.wrong_fn(n, k));
                        }
                        if let Some(r) = &self.lam_defs[j].ret
                            && *r != ft.ret
                        {
                            return err(id.span, self.wrong_fn(n, k));
                        }
                        let caps = self.captures(f, Some(scope))?;
                        (LiftBody::Arrow(f), caps)
                    }
                    Some(None) => {
                        return err(
                            id.span,
                            format!("`{n}` is a value: pass a function, like `() => ...`"),
                        );
                    }
                    None => match self.fns.get(n) {
                        Some(sig) if sig.asy.is_some() => {
                            return err(
                                id.span,
                                format!("`{n}` is async: the host runs a function to the end"),
                            );
                        }
                        Some(sig) if sig.params == ft.params && sig.ret == ft.ret => {
                            (LiftBody::Top(id.name.as_str()), vec![])
                        }
                        Some(_) => return err(id.span, self.wrong_fn(n, k)),
                        None if self.gfns.contains_key(n) => {
                            return err(
                                id.span,
                                format!(
                                    "`{n}` is generic: hand over an arrow function that calls it, `() => {n}(...)`"
                                ),
                            );
                        }
                        None => {
                            return err(
                                id.span,
                                format!("`{n}` is not a function of this program"),
                            );
                        }
                    },
                }
            }
            other => {
                return err(
                    other.span(),
                    "pass a function here: an arrow function like `() => ...`, or the name of one",
                );
            }
        };
        self.hand_over(body, k, caps);
        Ok(Ty::Fn(k))
    }

    fn wrong_fn(&self, n: &str, k: usize) -> String {
        format!("`{n}` is not {}", self.ty_name(&Ty::Fn(k)))
    }

    fn arrow_fits(&mut self, f: &'s ArrowFunctionExpression<'s>, ps: &[Ty], ret: &Ty) -> R<()> {
        if f.params.items.len() > ps.len() {
            return err(
                f.params.span,
                format!("the host passes {} argument(s)", ps.len()),
            );
        }
        for (p, t) in f.params.items.iter().zip(ps) {
            let Some(ta) = &p.type_annotation else {
                continue;
            };
            let pt = self.resolve(&ta.type_annotation)?;
            if &pt != t {
                return err(
                    p.span,
                    format!(
                        "this parameter is {}, written as {}",
                        self.ty_name(t),
                        self.ty_name(&pt)
                    ),
                );
            }
        }
        if let Some(rt) = &f.return_type {
            let got = self.resolve(&rt.type_annotation)?;
            if &got != ret {
                return err(
                    rt.span,
                    format!(
                        "the host wants {}, written as {}",
                        self.ty_name(ret),
                        self.ty_name(&got)
                    ),
                );
            }
        }
        Ok(())
    }

    fn captures(
        &self,
        f: &'s ArrowFunctionExpression<'s>,
        scope: Option<usize>,
    ) -> R<Vec<(String, Ty)>> {
        let free = &self.free[&f.span.start];
        if let Some(t) = free.this {
            return err(
                t,
                "a function the host keeps does not use `this`: copy what it needs first, `const s = this.step;`",
            );
        }
        let top = scope.map_or(self.scopes.len(), |s| s + 1);
        let mut caps = vec![];
        for n in &free.names {
            let Some(l) = self.scopes[..top].iter().rev().find_map(|s| s.get(n)) else {
                continue;
            };
            let at = name_span(self.src, f.span, n);
            if l.lam.is_some() {
                return err(
                    at,
                    format!(
                        "`{n}` is a local function: a function the host keeps calls only top-level functions"
                    ),
                );
            }
            if l.mutable {
                return err(
                    at,
                    format!(
                        "`{n}` is a `let` variable: a function the host keeps sees a copy, so copy it into a `const` first, `const now = {n};`"
                    ),
                );
            }
            caps.push((n.clone(), l.ty.clone()));
        }
        Ok(caps)
    }

    fn hand_over(&mut self, body: LiftBody<'s>, k: usize, caps: Vec<(String, Ty)>) {
        let li = self.lifts.len();
        let fns_ty = Ty::arr(Ty::Fn(0));
        self.tid_of(&fns_ty);
        let mut slots = vec![];
        let mut ptrs = vec![];
        let mut s = 1u32;
        for (n, t) in &caps {
            let l = self.lookup(n).unwrap().clone();
            if kept_in_env(t) {
                ptrs.push((8 * s, t.clone()));
            }
            for (j, v) in t.vals().into_iter().enumerate() {
                slots.push((l.idx + j as u32, v, 8 * s));
                s += 1;
            }
        }
        self.e(I::I32Const(8 * s as i32));
        self.e(I::I32Const(ENV_TID + li as i32));
        self.e(I::Call(self.fb + F_ALLOC));
        let env = self.tmp(ValType::I32);
        self.e(I::LocalTee(env));
        self.e(I::I32Const(li as i32));
        self.e(I::I32Store(ma(0, 2)));
        for (idx, v, off) in slots {
            self.e(I::LocalGet(env));
            self.e(I::LocalGet(idx));
            self.e(match v {
                ValType::I64 => I::I64Store(ma(off, 3)),
                ValType::F64 => I::F64Store(ma(off, 3)),
                _ => I::I32Store(ma(off, 2)),
            });
        }
        self.e(I::LocalGet(env));
        self.e(I::Call(self.fb + F_FPUSH));
        self.env_ptrs.push(ptrs);
        self.lifts.push(Lift {
            gcx: self.gcx.clone(),
            body,
            ty: k,
            caps,
        });
    }

    pub(crate) fn lift_fn(&mut self, li: usize) -> R<(Sig, WFunction)> {
        let (body, k, caps) = {
            let l = &self.lifts[li];
            (l.body, l.ty, l.caps.clone())
        };
        let ft = self.fn_types[k].clone();
        self.begin_fn(&ft.ret, None);
        let mut pv = vec![ValType::I32];
        pv.extend(ft.params.iter().flat_map(Ty::vals));
        self.n_params = pv.len() as u32;
        let mut off = 8u32;
        for (n, t) in &caps {
            let idx = self.new_local(t);
            for (j, v) in t.vals().into_iter().enumerate() {
                self.e(I::LocalGet(0));
                self.e(match v {
                    ValType::I64 => I::I64Load(ma(off, 3)),
                    ValType::F64 => I::F64Load(ma(off, 3)),
                    _ => I::I32Load(ma(off, 2)),
                });
                self.e(I::LocalSet(idx + j as u32));
                off += 8;
            }
            self.bind(n, t.deep(), idx, false);
            self.frozen.push(idx);
        }
        let mut given = vec![];
        let mut at = 1u32;
        for t in &ft.params {
            given.push((at, t.clone()));
            at += t.vals().len() as u32;
        }
        match body {
            LiftBody::Top(name) => {
                for (idx, t) in &given {
                    for j in 0..t.vals().len() as u32 {
                        self.e(I::LocalGet(idx + j));
                    }
                }
                let sig = self.fns[name].clone();
                self.e(I::Call(sig.idx));
            }
            LiftBody::Arrow(f) => {
                for (p, (idx, t)) in f.params.items.iter().zip(&given) {
                    let BindingPattern::BindingIdentifier(b) = &p.pattern else {
                        unreachable!()
                    };
                    self.bind(b.name.as_str(), t.clone(), *idx, false);
                }
                self.guarded = true;
                let discard = ft.ret == Ty::Void;
                self.inline_body(f, Some(ft.ret.clone()), discard)?;
            }
        }
        Ok(((pv, ft.ret.vals()), self.end_fn()))
    }

    pub(crate) fn call_export(&mut self, k: usize) -> (Sig, WFunction) {
        let ft = self.fn_types[k].clone();
        let mut pv = vec![ValType::I32, ValType::I32];
        let mut pass = vec![];
        for t in &ft.params {
            let at = pv.len() as u32;
            if *t == Ty::Str {
                self.uses_inbox = true;
                pv.extend([ValType::I32, ValType::I32]);
                pass.extend([
                    I::LocalGet(at),
                    I::LocalGet(at + 1),
                    I::Call(self.fb + F_LIFT_STR),
                ]);
            } else {
                for j in 0..t.vals().len() as u32 {
                    pass.push(I::LocalGet(at + j));
                }
                pv.extend(t.vals());
            }
        }
        let args: Vec<ValType> = ft.params.iter().flat_map(Ty::vals).collect();
        let mut inner = vec![ValType::I32];
        inner.extend(args.iter().copied());
        let ti = self.type_idx(inner, ft.ret.vals());
        let mut f = WFunction::new([(1u32, ValType::I32)]);
        let env = pv.len() as u32;
        let mut code = vec![
            I::LocalGet(1),
            I::LocalGet(0),
            I::I32Load(ma(0, 2)),
            I::I32GeU,
            I::If(BlockType::Empty),
            I::Unreachable,
            I::End,
            I::LocalGet(0),
            I::I32Load(ma(8, 2)),
            I::LocalGet(1),
            I::I32Const(2),
            I::I32Shl,
            I::I32Add,
            I::I32Load(ma(0, 2)),
            I::LocalTee(env),
        ];
        code.extend(pass);
        code.extend([
            I::LocalGet(env),
            I::I32Load(ma(0, 2)),
            I::CallIndirect {
                type_index: ti,
                table_index: 0,
            },
        ]);
        if ft.ret == Ty::Str {
            code.push(I::Call(self.fb + F_SRET));
        }
        code.push(I::End);
        for i in &code {
            f.instruction(i);
        }
        ((pv, ft.ret.vals()), f)
    }

    pub(crate) fn export_wrapper(
        &mut self,
        inner: u32,
        params: &[Ty],
        (inner_params, inner_ret): Sig,
        ret_str: bool,
    ) -> (Sig, WFunction) {
        let mut pv = vec![];
        let mut code = vec![];
        let taken: usize = params.iter().map(|t| t.vals().len()).sum();
        for t in params {
            let at = pv.len() as u32;
            if *t == Ty::Str {
                self.uses_inbox = true;
                pv.extend([ValType::I32, ValType::I32]);
                code.extend([
                    I::LocalGet(at),
                    I::LocalGet(at + 1),
                    I::Call(self.fb + F_LIFT_STR),
                ]);
            } else {
                for j in 0..t.vals().len() as u32 {
                    code.push(I::LocalGet(at + j));
                }
                pv.extend(t.vals());
            }
        }
        for v in inner_params.into_iter().skip(taken) {
            code.push(I::LocalGet(pv.len() as u32));
            pv.push(v);
        }
        code.push(I::Call(inner));
        let rv = if ret_str {
            code.push(I::Call(self.fb + F_SRET));
            vec![ValType::I32]
        } else {
            inner_ret
        };
        code.push(I::End);
        let mut f = WFunction::new([]);
        for i in &code {
            f.instruction(i);
        }
        ((pv, rv), f)
    }

    pub(crate) fn fpush_fn(&mut self) -> WFunction {
        let mut f = WFunction::new([(2u32, ValType::I32)]);
        if self.lifts.is_empty() {
            f.instruction(&I::Unreachable);
            f.instruction(&I::End);
            return f;
        }
        let tid = self.tid_of(&Ty::arr(Ty::Fn(0)));
        let code = [
            I::GlobalGet(G_FNS),
            I::I32Eqz,
            I::If(BlockType::Empty),
            I::I32Const(12),
            I::I32Const(tid),
            I::Call(self.fb + F_ALLOC),
            I::LocalTee(1),
            I::I64Const(0),
            I::I64Store(ma(0, 3)),
            I::LocalGet(1),
            I::I32Const(0),
            I::I32Store(ma(8, 2)),
            I::LocalGet(1),
            I::GlobalSet(G_FNS),
            I::End,
            I::GlobalGet(G_FNS),
            I::I32Const(4),
            I::Call(self.fb + F_RESERVE),
            I::GlobalGet(G_FNS),
            I::I32Load(ma(0, 2)),
            I::LocalSet(2),
            I::GlobalGet(G_FNS),
            I::I32Load(ma(8, 2)),
            I::LocalGet(2),
            I::I32Const(2),
            I::I32Shl,
            I::I32Add,
            I::LocalTee(1),
            I::LocalGet(0),
            I::Call(self.fb + F_WB),
            I::LocalGet(1),
            I::LocalGet(0),
            I::I32Store(ma(0, 2)),
            I::GlobalGet(G_FNS),
            I::LocalGet(2),
            I::I32Const(1),
            I::I32Add,
            I::I32Store(ma(0, 2)),
            I::LocalGet(2),
            I::End,
        ];
        for i in &code {
            f.instruction(i);
        }
        f
    }

    pub(crate) fn root_name(e: &'s Expression<'s>) -> Option<(&'s str, Span)> {
        let mut cur = unparen(e);
        loop {
            cur = match cur {
                Expression::StaticMemberExpression(m) => unparen(&m.object),
                Expression::ComputedMemberExpression(m) => unparen(&m.object),
                Expression::Identifier(id) => return Some((id.name.as_str(), id.span)),
                _ => return None,
            };
        }
    }

    pub(crate) fn check_frozen(&self, e: &'s Expression<'s>) -> R<()> {
        let Some((n, span)) = Self::root_name(e) else {
            return Ok(());
        };
        match self.lookup(n) {
            Some(l) if self.frozen.contains(&l.idx) => err(
                span,
                format!(
                    "`{n}` is a copy the host keeps for this function, and a change to it is lost when the run ends: return the result, or pass it to the host"
                ),
            ),
            _ => Ok(()),
        }
    }

    pub(crate) fn check_drop(&self, e: &'s Expression<'s>) -> R<()> {
        let Some(id) = frozen_root(e) else {
            return Ok(());
        };
        let n = id.name.as_str();
        match self.lookup(n) {
            Some(l) if self.frozen.contains(&l.idx) => err(
                id.span,
                format!(
                    "`{n}` is a resource the host keeps for this function, and every later run uses it again: do not drop it here; drop it in the code that handed the function over, once no run needs it"
                ),
            ),
            _ => Ok(()),
        }
    }

    pub(crate) fn freeze_alias(&mut self, init: &'s Expression<'s>, idx: u32, t: &Ty) {
        if !kept_in_env(t) {
            return;
        }
        if self.check_frozen(init).is_err() {
            self.frozen.push(idx);
        }
    }
}

fn kept_in_env(t: &Ty) -> bool {
    let res = |t: &Ty| t.is_ptr() || matches!(t, Ty::Res(_));
    match t {
        Ty::Null(x) => res(x),
        t => res(t),
    }
}

fn frozen_root<'a, 's>(e: &'a Expression<'s>) -> Option<&'a IdentifierReference<'s>> {
    let mut cur = unparen(e);
    loop {
        cur = match cur {
            Expression::StaticMemberExpression(m) => unparen(&m.object),
            Expression::ComputedMemberExpression(m) => unparen(&m.object),
            _ => break,
        };
    }
    match cur {
        Expression::Identifier(id) => Some(id),
        _ => None,
    }
}

fn name_span(src: &str, within: Span, name: &str) -> Span {
    let body = &src[within.start as usize..within.end as usize];
    let bytes = body.as_bytes();
    let mut from = 0;
    while let Some(p) = body[from..].find(name) {
        let at = from + p;
        let end = at + name.len();
        let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$';
        let before = at == 0 || !word(bytes[at - 1]);
        let after = end >= bytes.len() || !word(bytes[end]);
        if before && after && at > 0 {
            let s = within.start + at as u32;
            return Span::new(s, s + name.len() as u32);
        }
        from = end;
    }
    within
}
