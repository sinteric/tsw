use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Expression, ReturnStatement,
};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::cx::Cx;
use crate::fnvals::Way;
use crate::layout::{F_ALLOC, F_SIZE, TID_RAW, ma};
use crate::syntax::{always_returns, flexible, unparen};
use crate::types::{Label, Local, Num, Ty};
use crate::{R, err, err_rule};

#[derive(Clone)]
pub(crate) struct LamDef<'s> {
    pub(crate) f: &'s ArrowFunctionExpression<'s>,
    pub(crate) scope: usize,
    pub(crate) params: Vec<Ty>,
    pub(crate) ret: Option<Ty>,
}

#[derive(Clone)]
pub(crate) struct LamCx {
    want: Option<Ty>,
    discard: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum Callback<'s> {
    Arrow(&'s ArrowFunctionExpression<'s>),
    Local(usize),
    Top(&'s str),
    Value(&'s Expression<'s>, usize),
    Held(u32, usize),
}

const METHODS: [&str; 10] = [
    "map",
    "filter",
    "forEach",
    "some",
    "every",
    "find",
    "findIndex",
    "reduce",
    "sort",
    "toSorted",
];

pub(crate) fn is_array_method(name: &str) -> bool {
    METHODS.contains(&name)
}

fn value_ty(t: Ty) -> Ty {
    t.value()
}

impl<'s> Cx<'s> {
    pub(crate) fn define_lambda(
        &mut self,
        name: &str,
        f: &'s ArrowFunctionExpression<'s>,
        mutable: bool,
        typed: Option<usize>,
        span: Span,
    ) -> R<()> {
        if mutable {
            return err_rule(
                span,
                "local-function-const",
                format!(
                    "a `let` that holds a function needs its type, `let {name}: (x: i64) => i64 = ...`; a local function that does not change is a const, `const {name} = (...) => ...`"
                ),
            );
        }
        let ft = typed.map(|k| self.fn_types[k].clone());
        if let Some(ft) = &ft {
            self.arrow_form(f)?;
            self.arrow_fits(f, &ft.params, &ft.ret)?;
        } else {
            self.lambda_shape(f)?;
        }
        let mut params = vec![];
        for (i, p) in f.params.items.iter().enumerate() {
            let t = match (&p.type_annotation, &ft) {
                (Some(ta), _) => self.resolve(&ta.type_annotation)?,
                (None, Some(ft)) => ft.params[i].clone(),
                (None, None) => {
                    return err_rule(
                        p.span,
                        "local-function-types",
                        "a local function needs parameter types: `(x: i64) => ...`",
                    );
                }
            };
            params.push(t);
        }
        if let Some(ft) = &ft {
            params.extend(ft.params[params.len()..].iter().cloned());
        }
        let ret = match (&f.return_type, &ft) {
            (Some(rt), _) => Some(self.resolve(&rt.type_annotation)?),
            (None, Some(ft)) => Some(ft.ret.clone()),
            (None, None) => None,
        };
        let k = self.lam_defs.len();
        self.lam_defs.push(LamDef {
            f,
            scope: self.scopes.len() - 1,
            params,
            ret,
        });
        self.scopes.last_mut().unwrap().insert(
            name.to_owned(),
            Local {
                ty: Ty::Void,
                idx: 0,
                mutable: false,
                lam: Some(k),
                cell: false,
                lit: None,
            },
        );
        Ok(())
    }

    pub(crate) fn lambda_shape(&self, f: &'s ArrowFunctionExpression<'s>) -> R<()> {
        if f.r#async {
            return err_rule(
                f.span,
                "no-async-arrow",
                "an async arrow function needs a function type returning `Promise` where it stands, like `const f: (x: i64) => Promise<i64> = async (x) => ...`, or write a top-level `async function`",
            );
        }
        self.arrow_form(f)
    }

    pub(crate) fn arrow_form(&self, f: &'s ArrowFunctionExpression<'s>) -> R<()> {
        if f.type_parameters.is_some() {
            return err_rule(
                f.span,
                "no-generic-arrow",
                "generic arrow functions are not supported: write a top-level generic function, `function f<T>(x: T): T { ... }`",
            );
        }
        if f.params.rest.is_some() {
            return err(f.span, "rest parameters are not supported");
        }
        for p in &f.params.items {
            if !matches!(p.pattern, BindingPattern::BindingIdentifier(_)) {
                return err(p.span, "destructuring is not supported");
            }
            if p.optional || p.initializer.is_some() {
                return err(
                    p.span,
                    "optional and default parameters are not supported: pass every argument",
                );
            }
        }
        Ok(())
    }

    pub(crate) fn local_fn_value(&mut self, j: usize, span: Span) -> R<Ty> {
        let k = self.lam_fn_ty(j, None, span)?;
        let way = if self.sharing.shared_refs.contains(&span.start) {
            Way::Shares
        } else {
            Way::Leaves
        };
        self.lam_value(j, k, way, span)?;
        Ok(Ty::Fn(k))
    }

    pub(crate) fn call_local(
        &mut self,
        k: usize,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        let params = self.lam_defs[k].params.clone();
        if args.len() != params.len() {
            return err(span, format!("takes {} argument(s)", params.len()));
        }
        let mut given = vec![];
        for (a, t) in args.iter().zip(&params) {
            self.expr_as(a, t)?;
            let idx = self.new_local(t);
            for j in (0..t.vals().len() as u32).rev() {
                self.e(I::LocalSet(idx + j));
            }
            given.push((idx, t.clone()));
        }
        self.invoke(Callback::Local(k), &given, None, false, span)
    }

    pub(crate) fn callback(&mut self, e: &'s Expression<'s>) -> R<Callback<'s>> {
        match unparen(e) {
            Expression::ArrowFunctionExpression(f) => {
                self.lambda_shape(f)?;
                Ok(Callback::Arrow(f))
            }
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                match self.lookup(n) {
                    Some(l) => match (l.lam, &l.ty) {
                        (Some(k), _) => Ok(Callback::Local(k)),
                        (None, Ty::Fn(k)) => Ok(Callback::Value(e, *k)),
                        (None, _) => err_rule(
                            id.span,
                            "callback-not-a-value",
                            format!("`{n}` is a value: pass a function, like `x => ...`"),
                        ),
                    },
                    None if self.fns.get(n).is_some_and(|s| s.asy.is_none()) => {
                        Ok(Callback::Top(id.name.as_str()))
                    }
                    None if self.fns.contains_key(n) => err_rule(
                        id.span,
                        "no-async-callback",
                        format!(
                            "`{n}` is async: an array callback runs to the end without waiting; loop with `for (const x of xs)` and write `const v = await {n}(x);` inside"
                        ),
                    ),
                    None if self.gfns.contains_key(n) => err(
                        id.span,
                        format!(
                            "`{n}` is generic: call it inside an arrow function, `(x) => {n}(x)`"
                        ),
                    ),
                    None => err(id.span, format!("unknown `{n}`")),
                }
            }
            Expression::FunctionExpression(f) => err(
                f.span,
                "write the callback as an arrow function: `x => ...`",
            ),
            other if let Some(k) = self.value_type_of(other) => Ok(Callback::Value(e, k?)),
            other => err(
                other.span(),
                "pass a function here: an arrow function like `x => ...`, or the name of one",
            ),
        }
    }

    pub(crate) fn invoke(
        &mut self,
        cb: Callback<'s>,
        given: &[(u32, Ty)],
        want: Option<&Ty>,
        discard: bool,
        span: Span,
    ) -> R<Ty> {
        match cb {
            Callback::Top(name) => self.invoke_top(name, given, discard, span),
            Callback::Arrow(f) => {
                let ps = self.check_params(f, given)?;
                let rt = match &f.return_type {
                    Some(rt) => Some(self.resolve(&rt.type_annotation)?),
                    None => want.cloned(),
                };
                self.inline(f, None, &ps, rt, discard)
            }
            Callback::Local(k) => self.invoke_local(k, given, discard, span),
            Callback::Value(e, k) => {
                let Callback::Held(t, k) = self.hold(Callback::Value(e, k))? else {
                    unreachable!()
                };
                self.invoke_held(t, k, given, discard, span)
            }
            Callback::Held(t, k) => self.invoke_held(t, k, given, discard, span),
        }
    }

    pub(crate) fn hold(&mut self, cb: Callback<'s>) -> R<Callback<'s>> {
        let Callback::Value(e, k) = cb else {
            return Ok(cb);
        };
        self.expr_as(e, &Ty::Fn(k))?;
        let t = self.tmp(ValType::I32);
        self.e(I::LocalSet(t));
        Ok(Callback::Held(t, k))
    }

    fn invoke_held(
        &mut self,
        t: u32,
        k: usize,
        given: &[(u32, Ty)],
        discard: bool,
        span: Span,
    ) -> R<Ty> {
        let ft = self.fn_types[k].clone();
        let shown = self.ty_name(&Ty::Fn(k));
        if ft.asy {
            return err_rule(
                span,
                "no-async-callback",
                format!(
                    "this function is {shown}: an array callback runs to the end without waiting; loop with `for (const x of xs)` and await inside"
                ),
            );
        }
        if ft.params.len() > given.len() {
            return err(
                span,
                format!(
                    "{shown} takes {} argument(s), but this method passes {}",
                    ft.params.len(),
                    given.len()
                ),
            );
        }
        for ((_, gt), p) in given.iter().zip(&ft.params) {
            if !self.same_value(gt, p) {
                return err(
                    span,
                    format!(
                        "{shown} takes {}, but this method passes {}{}",
                        self.ty_name(p),
                        self.ty_name(gt),
                        self.ro_hint(gt, p)
                    ),
                );
            }
        }
        self.e(I::LocalGet(t));
        for (idx, gt) in &given[..ft.params.len()] {
            for j in 0..gt.vals().len() as u32 {
                self.e(I::LocalGet(idx + j));
            }
        }
        self.indirect(t, k);
        if discard {
            for _ in ft.ret.vals() {
                self.e(I::Drop);
            }
            return Ok(Ty::Void);
        }
        Ok(ft.ret)
    }

    fn invoke_top(&mut self, name: &str, given: &[(u32, Ty)], discard: bool, span: Span) -> R<Ty> {
        let sig = self.fns[name].clone();
        if sig.params.len() > given.len() {
            return err(
                span,
                format!(
                    "`{name}` takes {} argument(s), but this method passes {}",
                    sig.params.len(),
                    given.len()
                ),
            );
        }
        for ((idx, t), p) in given.iter().zip(&sig.params) {
            if !self.same_value(t, p) {
                return err(
                    span,
                    format!(
                        "`{name}` takes {}, but this method passes {}{}",
                        self.ty_name(p),
                        self.ty_name(t),
                        self.ro_hint(t, p)
                    ),
                );
            }
            for j in 0..t.vals().len() as u32 {
                self.e(I::LocalGet(idx + j));
            }
        }
        self.e(I::Call(sig.idx));
        if discard {
            if let Some(n) = self.must_use(&sig.ret) {
                return err_rule(
                    span,
                    "no-ignored-result",
                    format!(
                        "this {n} may be an error and is ignored: handle it (`switch (r.kind)` or `if (r.kind === \"err\")`)"
                    ),
                );
            }
            for _ in sig.ret.vals() {
                self.e(I::Drop);
            }
            return Ok(Ty::Void);
        }
        Ok(sig.ret)
    }

    fn check_params(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        given: &[(u32, Ty)],
    ) -> R<Vec<(u32, Ty)>> {
        if f.params.items.len() > given.len() {
            return err(
                f.params.span,
                format!("this callback gets {} argument(s)", given.len()),
            );
        }
        let mut out = vec![];
        for (p, (idx, t)) in f.params.items.iter().zip(given) {
            let Some(ta) = &p.type_annotation else {
                out.push((*idx, t.clone()));
                continue;
            };
            let pt = self.resolve(&ta.type_annotation)?;
            if !self.same_value(t, &pt) {
                return err(
                    p.span,
                    format!(
                        "this parameter is {}, written as {}{}",
                        self.ty_name(t),
                        self.ty_name(&pt),
                        self.ro_hint(t, &pt)
                    ),
                );
            }
            out.push((*idx, pt));
        }
        Ok(out)
    }

    pub(crate) fn same_value(&self, from: &Ty, to: &Ty) -> bool {
        from.plain() == to.plain() && self.assignable(from, to)
    }

    fn ro_hint(&self, from: &Ty, to: &Ty) -> String {
        if from.plain() == to.plain() {
            format!(
                ": a readonly value cannot go where it could be changed; write {}",
                self.ty_name(from)
            )
        } else {
            String::new()
        }
    }

    fn invoke_local(&mut self, k: usize, given: &[(u32, Ty)], discard: bool, span: Span) -> R<Ty> {
        if self.lam_active.contains(&k) {
            return err_rule(
                span,
                "no-recursive-local",
                "a local function cannot call itself: make it a top-level function",
            );
        }
        let d = &self.lam_defs[k];
        let (f, scope, params, ret) = (d.f, d.scope, d.params.clone(), d.ret.clone());
        if params.len() > given.len() {
            return err(
                span,
                format!(
                    "this function takes {} argument(s), but gets {}",
                    params.len(),
                    given.len()
                ),
            );
        }
        for ((_, t), p) in given.iter().zip(&params) {
            if !self.same_value(t, p) {
                return err(
                    span,
                    format!(
                        "this function takes {}, but gets {}{}",
                        self.ty_name(p),
                        self.ty_name(t),
                        self.ro_hint(t, p)
                    ),
                );
            }
        }
        let ps: Vec<(u32, Ty)> = given
            .iter()
            .zip(&params)
            .map(|((idx, _), p)| (*idx, p.clone()))
            .collect();
        self.lam_active.push(k);
        let r = self.inline(f, Some(scope), &ps, ret, discard);
        self.lam_active.pop();
        r
    }

    fn inline(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        scope: Option<usize>,
        given: &[(u32, Ty)],
        want: Option<Ty>,
        discard: bool,
    ) -> R<Ty> {
        let hidden = match scope {
            Some(s) => self.scopes.split_off(s + 1),
            None => vec![],
        };
        let labels = std::mem::take(&mut self.labels);
        let in_ctor = std::mem::replace(&mut self.in_ctor, false);
        let guarded = std::mem::replace(&mut self.guarded, true);
        let depth = self.scopes.len();
        self.scopes.push(Default::default());
        for (p, (idx, t)) in f.params.items.iter().zip(given) {
            let BindingPattern::BindingIdentifier(b) = &p.pattern else {
                unreachable!()
            };
            self.scopes.last_mut().unwrap().insert(
                b.name.to_string(),
                Local {
                    ty: t.clone(),
                    idx: *idx,
                    mutable: false,
                    lam: None,
                    cell: false,
                    lit: None,
                },
            );
        }
        let tys: Vec<Ty> = given.iter().map(|(_, t)| t.clone()).collect();
        let at = std::ptr::from_ref(f) as usize;
        let r = self.in_frame(at, &tys, |s| s.inline_body(f, want, discard));
        self.scopes.truncate(depth);
        self.scopes.extend(hidden);
        self.labels = labels;
        self.in_ctor = in_ctor;
        self.guarded = guarded;
        r
    }

    pub(crate) fn inline_body(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        want: Option<Ty>,
        discard: bool,
    ) -> R<Ty> {
        let body = match &f.body {
            ArrowFunctionBody::FunctionBody(b) => b,
            e => {
                let e = e.as_expression().unwrap();
                if discard {
                    self.expr_stmt(e)?;
                    return Ok(Ty::Void);
                }
                return match &want {
                    Some(t) => {
                        self.expr_as(e, t)?;
                        Ok(t.clone())
                    }
                    None => {
                        let t = self.expr(e, None)?;
                        match t {
                            Ty::NullLit => err(
                                e.span(),
                                "this function returns only `null`: give it a return type, `(...): T | null => ...`",
                            ),
                            t => Ok(value_ty(t)),
                        }
                    }
                };
            }
        };
        let at = self.code.len();
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Ret);
        let want = if discard { Some(Ty::Void) } else { want };
        self.lam_stack.push(LamCx { want, discard });
        let r = self.stmts(&body.statements);
        let lc = self.lam_stack.pop().unwrap();
        r?;
        self.labels.pop();
        let ret = lc.want.unwrap_or(Ty::Void);
        if ret != Ty::Void {
            if !body.statements.iter().any(always_returns) {
                return err(f.span, "not every path returns a value");
            }
            self.e(I::Unreachable);
        }
        self.e(I::End);
        self.code[at] = I::Block(self.block_type(&ret));
        Ok(ret)
    }

    pub(crate) fn lambda_return(&mut self, r: &'s ReturnStatement<'s>) -> R<()> {
        let d = self.label_depth(Label::Ret, r.span)?;
        let want = self.lam_stack.last().unwrap().want.clone();
        let discard = self.lam_stack.last().unwrap().discard;
        match (&r.argument, &want) {
            (None, None | Some(Ty::Void)) => {}
            (None, Some(_)) => return err(r.span, "missing return value"),
            (Some(a), Some(Ty::Void)) if discard => {
                return err(
                    a.span(),
                    "a forEach callback returns nothing: write `return;`",
                );
            }
            (Some(a), Some(Ty::Void)) => {
                return err(a.span(), "this function returns nothing");
            }
            (Some(a), Some(t)) => self.expr_as(a, t)?,
            (Some(a), None) => {
                let t = self.expr(a, None)?;
                let t = match t {
                    Ty::NullLit => {
                        return err(
                            a.span(),
                            "this function returns `null` first: give it a return type, `(...): T | null => ...`",
                        );
                    }
                    Ty::Void => return err(a.span(), "void value"),
                    t => value_ty(t),
                };
                self.lam_stack.last_mut().unwrap().want = Some(t);
            }
        }
        if r.argument.is_none() && want.is_none() {
            self.lam_stack.last_mut().unwrap().want = Some(Ty::Void);
        }
        self.e(I::Br(d));
        Ok(())
    }

    pub(crate) fn new_array(&mut self, el: &Ty, len: u32, cap: u32) -> u32 {
        let atid = self.tid_of(&Ty::arr(el.clone()));
        self.e(I::I32Const(12));
        self.e(I::I32Const(atid));
        self.e(I::Call(self.fb + F_ALLOC));
        let h = self.tmp(ValType::I32);
        self.e(I::LocalTee(h));
        self.e(I::LocalGet(len));
        self.e(I::I32Store(ma(0, 2)));
        self.e(I::LocalGet(h));
        self.e(I::LocalGet(cap));
        self.e(I::I32Store(ma(4, 2)));
        self.e(I::LocalGet(h));
        self.e(I::LocalGet(cap));
        self.e(I::I64ExtendI32U);
        self.e(I::I64Const(i64::from(el.elem_shift())));
        self.e(I::I64Shl);
        self.e(I::Call(self.fb + F_SIZE));
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::I32Store(ma(8, 2)));
        h
    }

    fn loop_head(&mut self, arr: u32, el: &Ty) -> (u32, u32, u32, u32) {
        let n = self.tmp(ValType::I32);
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(n));
        let i = self.tmp(ValType::I32);
        let x = self.new_local(el);
        let ii = self.tmp(ValType::I64);
        (n, i, x, ii)
    }

    fn loop_open(&mut self, arr: u32, el: &Ty, (n, i, x, ii): (u32, u32, u32, u32)) {
        self.e(I::I32Const(0));
        self.e(I::LocalSet(i));
        self.e(I::Block(BlockType::Empty));
        self.e(I::Loop(BlockType::Empty));
        self.e(I::LocalGet(i));
        self.e(I::LocalGet(n));
        self.e(I::I32GeU);
        self.e(I::BrIf(1));
        self.slot_addr(arr, i, el);
        self.load(el, 0);
        self.set_vals(x, el);
        self.e(I::LocalGet(i));
        self.e(I::I64ExtendI32U);
        self.e(I::LocalSet(ii));
    }

    fn loop_close(&mut self, i: u32) {
        self.e(I::LocalGet(i));
        self.e(I::I32Const(1));
        self.e(I::I32Add);
        self.e(I::LocalSet(i));
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
    }

    fn slot_addr(&mut self, arr: u32, i: u32, el: &Ty) {
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(i));
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::I32Add);
    }

    fn put(&mut self, arr: u32, i: u32, el: &Ty, value: &[I<'static>]) {
        self.slot_addr(arr, i, el);
        let slot = self.tmp(ValType::I32);
        self.e(I::LocalTee(slot));
        self.splice(value.iter().cloned());
        self.store(el, 0);
    }

    pub(crate) fn array_method(
        &mut self,
        object: &'s Expression<'s>,
        method: &str,
        args: &[&'s Expression<'s>],
        exp: Option<&Ty>,
        span: Span,
    ) -> R<Ty> {
        if matches!(method, "sort" | "toSorted") {
            return self.sort(object, method, args, span);
        }
        let want_args = if method == "reduce" { 2 } else { 1 };
        if args.len() != want_args {
            if method == "reduce" {
                return err_rule(
                    span,
                    "reduce-start",
                    "reduce takes a function and a start value: `xs.reduce((sum, x) => sum + x, 0)`",
                );
            }
            return err(span, format!("{method} takes one function"));
        }
        let cb = self.callback(args[0])?;
        if method == "reduce" {
            return self.reduce(object, cb, args[1], exp, span);
        }
        let Ty::Array(el, _) = self.expr(object, None)? else {
            unreachable!()
        };
        let el = *el;
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        let cb = self.hold(cb)?;
        let lp = self.loop_head(arr, &el);
        let (n, i, x, ii) = lp;
        let given = [(x, el.clone()), (ii, Ty::I64)];
        let (want, discard) = match (method, exp) {
            ("map", Some(Ty::Array(t, _))) => (Some((**t).clone()), false),
            ("map", _) => (None, false),
            ("forEach", _) => (None, true),
            _ => (Some(Ty::Bool), false),
        };
        let (rt, call) = self.buffered(|s| s.invoke(cb, &given, want.as_ref(), discard, span))?;
        let out_ty = match method {
            "map" => {
                if matches!(rt, Ty::Void | Ty::NullLit) {
                    return err(
                        args[0].span(),
                        format!(
                            "map needs a value for each element, got {}",
                            self.ty_name(&rt)
                        ),
                    );
                }
                Ty::arr(rt.clone())
            }
            "filter" => Ty::arr(el.clone()),
            "forEach" => Ty::Void,
            "some" | "every" => Ty::Bool,
            "find" => el.clone().or_null(),
            _ => Ty::I64,
        };
        let acc = self.new_local(&out_ty);
        match method {
            "map" => {
                let h = self.new_array(&rt, n, n);
                self.e(I::LocalGet(h));
            }
            "filter" => {
                let zero = self.tmp(ValType::I32);
                let h = self.new_array(&el, zero, n);
                self.e(I::LocalGet(h));
            }
            "every" => self.e(I::I32Const(1)),
            "findIndex" => self.e(I::I64Const(-1)),
            "some" => self.e(I::I32Const(0)),
            "find" => self.coerce(&Ty::NullLit, &out_ty),
            _ => {}
        }
        self.set_vals(acc, &out_ty);
        self.loop_open(arr, &el, lp);
        self.spend_at(span);
        match method {
            "map" => self.put(acc, i, &rt, &call),
            "filter" => self.keep_if(acc, x, &el, call),
            "forEach" => self.splice(call),
            _ => self.stop_at(method, acc, &out_ty, (x, ii), &el, call),
        }
        self.loop_close(i);
        self.get_vals(acc, &out_ty);
        Ok(out_ty)
    }

    fn keep_if(&mut self, acc: u32, x: u32, el: &Ty, call: Vec<I<'static>>) {
        self.splice(call);
        self.e(I::If(BlockType::Empty));
        let len = self.tmp(ValType::I32);
        self.e(I::LocalGet(acc));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(len));
        let value: Vec<I<'static>> = (0..el.vals().len() as u32)
            .map(|k| I::LocalGet(x + k))
            .collect();
        self.put(acc, len, el, &value);
        self.e(I::LocalGet(acc));
        self.e(I::LocalGet(len));
        self.e(I::I32Const(1));
        self.e(I::I32Add);
        self.e(I::I32Store(ma(0, 2)));
        self.e(I::End);
    }

    fn stop_at(
        &mut self,
        method: &str,
        acc: u32,
        out_ty: &Ty,
        (x, ii): (u32, u32),
        el: &Ty,
        call: Vec<I<'static>>,
    ) {
        self.splice(call);
        if method == "every" {
            self.e(I::I32Eqz);
        }
        self.e(I::If(BlockType::Empty));
        match method {
            "some" => self.e(I::I32Const(1)),
            "every" => self.e(I::I32Const(0)),
            "find" => {
                self.get_vals(x, el);
                self.coerce(el, out_ty);
            }
            _ => self.e(I::LocalGet(ii)),
        }
        self.set_vals(acc, out_ty);
        self.e(I::Br(2));
        self.e(I::End);
    }

    fn reduce(
        &mut self,
        object: &'s Expression<'s>,
        cb: Callback<'s>,
        start: &'s Expression<'s>,
        exp: Option<&Ty>,
        span: Span,
    ) -> R<Ty> {
        let exp = match exp {
            Some(Ty::Null(t)) if !matches!(unparen(start), Expression::NullLiteral(_)) => {
                Some(&**t)
            }
            e => e,
        };
        if let Some(t) = exp {
            return self.reduce_as(object, cb, start, t, span);
        }
        if !flexible(self.src, start) {
            let t = value_ty(self.expr_type_of_code(start)?);
            return self.reduce_as(object, cb, start, &t, span);
        }
        let then = match self.expr_type_of_code(object)? {
            Ty::Array(el, _) if matches!(*el, Ty::Num(n) if n != Num::I64) => *el,
            _ => Ty::F64,
        };
        self.decided(start, &Ty::I64, &then, |s, t| {
            s.reduce_as(object, cb, start, t, span)
        })
    }

    fn reduce_as(
        &mut self,
        object: &'s Expression<'s>,
        cb: Callback<'s>,
        start: &'s Expression<'s>,
        acc_ty: &Ty,
        span: Span,
    ) -> R<Ty> {
        if matches!(acc_ty, Ty::Void | Ty::NullLit) {
            return err(start.span(), "the start value needs a type");
        }
        let Ty::Array(el, _) = self.expr(object, None)? else {
            unreachable!()
        };
        let el = *el;
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        let cb = self.hold(cb)?;
        let acc = self.new_local(acc_ty);
        self.expr_as(start, acc_ty)?;
        self.set_vals(acc, acc_ty);
        let lp = self.loop_head(arr, &el);
        let (_, i, x, ii) = lp;
        let given = [(acc, acc_ty.clone()), (x, el.clone()), (ii, Ty::I64)];
        self.loop_open(arr, &el, lp);
        self.spend_at(span);
        let got = self.invoke(cb, &given, Some(acc_ty), false, span)?;
        self.fit(&got, acc_ty, span)?;
        self.set_vals(acc, acc_ty);
        self.loop_close(i);
        self.get_vals(acc, acc_ty);
        Ok(acc_ty.clone())
    }
}
