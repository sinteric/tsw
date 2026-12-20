use std::collections::HashMap;
use std::rc::Rc;

use oxc_ast::AstKind;
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, Expression, IdentifierReference, TSFunctionType,
};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::cx::Cx;
use crate::generics::GenCx;
use crate::kept::ASYNC_RULE;
use crate::layout::{ENV_TID, F_ALLOC, F_FPUSH, F_RESERVE, G_FNS, ma};
use crate::syntax::unparen;
use crate::types::Ty;
use crate::{R, err, err_rule};

type Sig = (Vec<ValType>, Vec<ValType>);

#[derive(Clone, PartialEq)]
pub(crate) struct FnTy {
    pub(crate) params: Vec<Ty>,
    pub(crate) ret: Ty,
    pub(crate) asy: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum LiftBody<'s> {
    Arrow(&'s ArrowFunctionExpression<'s>),
    Top(&'s str),
}

#[derive(Clone, Copy)]
pub(crate) struct KeptAsync {
    pub(crate) start: u32,
    pub(crate) body: u32,
    pub(crate) wrap: usize,
}

#[derive(Clone)]
pub(crate) struct Lift<'s> {
    pub(crate) gcx: GenCx<'s>,
    pub(crate) body: LiftBody<'s>,
    pub(crate) ty: usize,
    pub(crate) caps: Vec<(String, Ty)>,
    pub(crate) asy: Option<KeptAsync>,
}

#[derive(Clone)]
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

impl<'s> Cx<'s> {
    pub(crate) fn fn_type(&mut self, f: &'s TSFunctionType<'s>) -> R<Ty> {
        if !self.fn_ok {
            return err_rule(
                f.span,
                "function-type-for-host",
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
            if p.optional || p.initializer.is_some() {
                return err(p.span, "a host function type is `(a: T, b: U) => R`");
            }
            let Some(ta) = &p.type_annotation else {
                return err(p.span, "parameter needs a type");
            };
            let t = self.resolve(&ta.type_annotation)?;
            self.crossing_ok(&t, p.span)?;
            params.push(t);
        }
        let (ret, asy) = match self.promise_of(&f.return_type.type_annotation)? {
            Some(t) => (t, true),
            None => (self.resolve(&f.return_type.type_annotation)?, false),
        };
        self.crossing_ok(&ret, f.return_type.span)?;
        Ok(Ty::Fn(self.fn_index(FnTy { params, ret, asy })))
    }

    pub(crate) fn escape(&mut self, e: &'s Expression<'s>, k: usize) -> R<Ty> {
        if let Some(a) = &self.asy
            && let Some(w) = a.waits.follows(e.span())
        {
            let (line, _) = crate::line_col(self.src, w);
            return err_rule(
                e.span(),
                "no-handler-in-async",
                format!(
                    "a function handed to the host here is lost at the `await` on line {line}, because the list of handed functions does not survive a wait: hand it over after the last `await`"
                ),
            );
        }
        let ft = self.fn_types[k].clone();
        let (body, caps) = match unparen(e) {
            Expression::ArrowFunctionExpression(f) => {
                self.kept_arrow_async(f, k)?;
                self.arrow_form(f)?;
                self.arrow_fits(f, &ft.params, &ft.ret)?;
                let caps = self.captures(f, None)?;
                (LiftBody::Arrow(f), caps)
            }
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                match self.lookup(n).map(|l| l.lam) {
                    Some(Some(j)) => {
                        let (f, scope) = (self.lam_defs[j].f, self.lam_defs[j].scope);
                        if ft.asy {
                            return err_rule(id.span, ASYNC_RULE, self.wrong_kind(n, k, false));
                        }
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
                        return err_rule(
                            id.span,
                            "callback-not-a-value",
                            format!("`{n}` is a value: pass a function, like `() => ...`"),
                        );
                    }
                    None => match self.fns.get(n) {
                        Some(sig) if sig.asy.is_some() != ft.asy => {
                            return err_rule(
                                id.span,
                                ASYNC_RULE,
                                self.wrong_kind(n, k, sig.asy.is_some()),
                            );
                        }
                        Some(sig) if sig.params == ft.params && sig.ret == ft.ret => {
                            (LiftBody::Top(id.name.as_str()), vec![])
                        }
                        Some(_) => return err(id.span, self.wrong_fn(n, k)),
                        None if self.gfns.contains_key(n) => {
                            let call = if ft.asy {
                                format!("async () => {{ await {n}(...); }}")
                            } else {
                                format!("() => {n}(...)")
                            };
                            return err(
                                id.span,
                                format!(
                                    "`{n}` is generic: hand over an arrow function that calls it, `{call}`"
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
                let shape = if ft.asy {
                    "an async arrow function like `async () => { ... }`"
                } else {
                    "an arrow function like `() => ...`"
                };
                return err(
                    other.span(),
                    format!("pass a function here: {shape}, or the name of one"),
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
            let got = if f.r#async {
                match self.promise_of(&rt.type_annotation)? {
                    Some(t) => t,
                    None => return self.needs_promise(rt.type_annotation.span()),
                }
            } else {
                self.resolve(&rt.type_annotation)?
            };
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

    pub(crate) fn captures(
        &self,
        f: &'s ArrowFunctionExpression<'s>,
        scope: Option<usize>,
    ) -> R<Vec<(String, Ty, u32)>> {
        let free = &self.free[&f.span.start];
        if let Some(t) = free.this {
            return err_rule(
                t,
                "no-capture-this",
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
                return err_rule(
                    at,
                    "capture-const",
                    format!(
                        "`{n}` is a `let` variable: a function the host keeps sees a copy, so copy it into a `const` first, `const now = {n};`"
                    ),
                );
            }
            caps.push((n.clone(), l.ty.clone(), l.idx));
        }
        Ok(caps)
    }

    fn hand_over(&mut self, body: LiftBody<'s>, k: usize, found: Vec<(String, Ty, u32)>) {
        let li = self.lifts.len();
        let fns_ty = Ty::arr(Ty::Fn(0));
        self.tid_of(&fns_ty);
        let mut slots = vec![];
        let mut ptrs = vec![];
        let mut s = 1u32;
        for (_, t, idx) in &found {
            if kept_in_env(t) {
                ptrs.push((8 * s, t.clone()));
            }
            for (j, v) in t.vals().into_iter().enumerate() {
                slots.push((idx + j as u32, v, 8 * s));
                s += 1;
            }
        }
        let caps: Vec<(String, Ty)> = found.into_iter().map(|(n, t, _)| (n, t)).collect();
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
                ValType::F32 => I::F32Store(ma(off, 2)),
                _ => I::I32Store(ma(off, 2)),
            });
        }
        self.e(I::LocalGet(env));
        self.e(I::Call(self.fb + F_FPUSH));
        self.env_ptrs.push(ptrs);
        let asy = self.fn_types[k]
            .asy
            .then(|| self.kept_async(li, body, k, &caps));
        self.lifts.push(Rc::new(Lift {
            gcx: self.gcx.clone(),
            body,
            ty: k,
            caps,
            asy,
        }));
    }

    pub(crate) fn lift_fn(&mut self, li: usize) -> R<(Sig, WFunction)> {
        if self.lifts[li].asy.is_some() {
            return Ok(self.kept_start(li));
        }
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
                    ValType::F32 => I::F32Load(ma(off, 2)),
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
                self.body_span = Some(f.span);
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
        let ret = if ft.asy { Ty::Bool } else { ft.ret.clone() };
        let mut inner = vec![ValType::I32];
        inner.extend(ft.params.iter().flat_map(Ty::vals));
        let ti = self.type_idx(inner, ret.vals());
        let env = std::cell::Cell::new(0);
        let pre = |cx: &mut Self| {
            let l = cx.tmp(ValType::I32);
            env.set(l);
            for i in [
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
                I::LocalTee(l),
            ] {
                cx.e(i);
            }
        };
        let post = |cx: &mut Self| {
            cx.e(I::LocalGet(env.get()));
            cx.e(I::I32Load(ma(0, 2)));
            cx.e(I::CallIndirect {
                type_index: ti,
                table_index: 0,
            });
        };
        self.entry(
            &[ValType::I32, ValType::I32],
            &ft.params,
            &ret,
            &[],
            (&pre, &post),
        )
    }

    pub(crate) fn export_wrapper(
        &mut self,
        inner: u32,
        params: &[Ty],
        ret: &Ty,
        (inner_params, inner_results): Sig,
    ) -> (Sig, WFunction) {
        let taken: usize = params.iter().map(|t| t.vals().len()).sum();
        let extra: Vec<ValType> = inner_params.into_iter().skip(taken).collect();
        let post = |cx: &mut Self| cx.e(I::Call(inner));
        let ((p, r), body) = self.entry(&[], params, ret, &extra, (&|_| {}, &post));
        if *ret == Ty::Void {
            return ((p, inner_results), body);
        }
        ((p, r), body)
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
            I::LocalSet(1),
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
            Some(l) if self.frozen.contains(&l.idx) => err_rule(
                span,
                "no-change-captured",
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
            Some(l) if self.frozen.contains(&l.idx) => err_rule(
                id.span,
                "no-drop-captured",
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

pub(crate) fn kept_in_env(t: &Ty) -> bool {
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
