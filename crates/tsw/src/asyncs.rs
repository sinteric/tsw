use std::collections::HashMap;
use std::rc::Rc;

use oxc_ast::ast::{
    AwaitExpression, BindingPattern, CallExpression, Expression, Function, StaticMemberExpression,
};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::cx::Cx;
use crate::layout::{F_ALLOC, G_FNS, ma};
use crate::syntax::{Waits, always_returns, plain_args, unparen};
use crate::types::{AsyncCx, AsyncSig, FnSig, Label, Ro, Ty};
use crate::{R, err, err_rule, err_rule_fix};

type Target<'s> = (FnSig, Option<(&'s Expression<'s>, Ty)>, String);

pub(crate) fn frame_head(ret: &Ty) -> Vec<(String, Ty)> {
    let mut head = vec![("$state".into(), Ty::I64)];
    match ret {
        Ty::Void => head.push(("$ret".into(), Ty::I64)),
        Ty::Null(x) if !x.is_ptr() => {
            head.push(("$ret".into(), (**x).clone()));
            head.push(("$rett".into(), Ty::Bool));
        }
        t => head.push(("$ret".into(), t.clone())),
    }
    head
}

pub(crate) const AWAIT_IN_ASYNC: &str = "await-in-async";
const PROMISE_RULE: &str = "async-returns-promise";

impl<'s> Cx<'s> {
    pub(crate) fn needs_promise<T>(&self, t: Span) -> R<T> {
        let text = &self.src[t.start as usize..t.end as usize];
        err_rule_fix(
            t,
            PROMISE_RULE,
            format!("an async function returns `Promise<T>`: write `Promise<{text}>`"),
            Some((t, format!("Promise<{text}>"))),
        )
    }

    pub(crate) fn needs_async<T>(&self, rt: Span, start: u32) -> R<T> {
        let fix = self.src[start as usize..]
            .starts_with("function")
            .then(|| (Span::new(start, start), "async ".to_owned()));
        err_rule_fix(
            rt,
            PROMISE_RULE,
            "only an async function returns `Promise<T>`: add `async`, or return the value itself",
            fix,
        )
    }

    pub(crate) fn unawaited<T>(&self, span: Span, shown: &str, method: bool) -> R<T> {
        if self.asy.is_none() || !self.lam_stack.is_empty() {
            return err_rule(
                span,
                AWAIT_IN_ASYNC,
                format!(
                    "`{shown}` is async, and only an async function can wait for it: make this function `async` with a `Promise<...>` result, or hand an `async` arrow that awaits it to a host function that takes a function returning `Promise`"
                ),
            );
        }
        match self.await_slot {
            Some((at, alone)) if at == span => {
                let rule = match (method, alone) {
                    (true, _) => "await-async-methods",
                    (false, true) => "no-floating-promise",
                    (false, false) => "no-stored-promise",
                };
                err_rule_fix(
                    span,
                    rule,
                    format!("`{shown}` is async: wait for it with `await {shown}(...)`"),
                    Some((Span::new(span.start, span.start), "await ".to_owned())),
                )
            }
            _ => err_rule(
                span,
                if method {
                    "await-async-methods"
                } else {
                    "no-stored-promise"
                },
                format!(
                    "`{shown}` is async, and a promise cannot be stored or passed: write `const v = await {shown}(...);` as its own statement, then use `v`"
                ),
            ),
        }
    }

    pub(crate) fn slot_for(&mut self, idx: u32, ty: &Ty) -> u32 {
        let a = self.asy.as_ref().unwrap();
        if let Some(f) = a.slots.get(&idx) {
            return *f;
        }
        let frame = a.frame;
        let fi = self.structs[frame].fields.len() as u32;
        match ty {
            Ty::Null(t) if !t.is_ptr() => {
                let fields = &mut Rc::make_mut(&mut self.structs[frame]).fields;
                fields.push((format!("$v{idx}"), (**t).clone()));
                fields.push((format!("$v{idx}t"), Ty::Bool));
            }
            t => Rc::make_mut(&mut self.structs[frame])
                .fields
                .push((format!("$v{idx}"), t.clone())),
        }
        self.asy.as_mut().unwrap().slots.insert(idx, fi);
        fi
    }

    pub(crate) fn store_vt(&mut self, v: ValType, off: u32) {
        match v {
            ValType::I64 => self.e(I::I64Store(ma(off, 3))),
            ValType::F64 => self.e(I::F64Store(ma(off, 3))),
            ValType::F32 => self.e(I::F32Store(ma(off, 2))),
            _ => self.e(I::I32Store(ma(off, 2))),
        }
    }

    pub(crate) fn load_vt(&mut self, v: ValType, off: u32) {
        match v {
            ValType::I64 => self.e(I::I64Load(ma(off, 3))),
            ValType::F64 => self.e(I::F64Load(ma(off, 3))),
            ValType::F32 => self.e(I::F32Load(ma(off, 2))),
            _ => self.e(I::I32Load(ma(off, 2))),
        }
    }

    pub(crate) fn visible(&self) -> Vec<(u32, Ty)> {
        let mut out: Vec<(u32, Ty)> = vec![];
        for sc in &self.scopes {
            for l in sc.values() {
                if out.iter().any(|(i, _)| *i == l.idx) {
                    continue;
                }
                if let Some(t) = self.var_types.get(&l.idx)
                    && !t.vals().is_empty()
                {
                    out.push((l.idx, t.clone()));
                }
            }
        }
        out.sort_by_key(|x| x.0);
        out
    }

    pub(crate) fn spill(&mut self, restore: bool) {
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

    pub(crate) fn set_state(&mut self, k: i64) {
        let fp = self.asy.as_ref().unwrap().fp;
        self.e(I::LocalGet(fp));
        self.e(I::I64Const(k));
        self.e(I::I64Store(ma(0, 3)));
    }

    pub(crate) fn rs_zero(&mut self) {
        let rs = self.asy.as_ref().unwrap().rs;
        self.e(I::LocalGet(rs));
        self.e(I::I64Eqz);
    }

    pub(crate) fn in_range(&mut self, lo: i64, n: i64) {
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

    pub(crate) fn next_state(&self) -> i64 {
        self.asy.as_ref().map_or(0, |a| a.next)
    }

    pub(crate) fn rewind_cond(
        &mut self,
        lo: i64,
        n: i64,
        normal: impl FnOnce(&mut Self) -> R<()>,
    ) -> R<()> {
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

    pub(crate) fn guard_open(&mut self) {
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
        self.labels.push(Label::Other);
        self.guarded = true;
    }

    pub(crate) fn guard_close(&mut self) {
        self.guarded = false;
        self.labels.pop();
        self.e(I::End);
    }

    pub(crate) fn async_body(
        &mut self,
        f: &'s Function<'s>,
        sig: &FnSig,
        this: Option<usize>,
        frame: usize,
    ) -> R<WFunction> {
        self.begin_fn(&sig.ret, this);
        self.body_span = Some(f.span);
        self.n_params = 1;
        let rs = self.tmp(ValType::I64);
        self.asy = Some(AsyncCx {
            frame,
            fp: 0,
            rs,
            next: 1,
            slots: HashMap::new(),
            waits: Rc::new(Waits::of(
                f.body.as_ref().map_or(&[][..], |b| &b.statements[..]),
            )),
        });
        let mut plist = vec![];
        if let Some(ci) = this {
            let t = Ty::Struct(self.classes[ci].st, Ro::Mut);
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

    pub(crate) fn async_start(
        &mut self,
        sig: &FnSig,
        frame: usize,
        this: Option<usize>,
    ) -> WFunction {
        self.begin_fn(&Ty::Void, None);
        let mut ps: Vec<Ty> = vec![];
        if let Some(ci) = this {
            ps.push(Ty::Struct(self.classes[ci].st, Ro::Mut));
        }
        ps.extend(sig.params.iter().cloned());
        self.n_params = ps.iter().map(|t| t.vals().len() as u32).sum();
        let fp = self.tmp(ValType::I32);
        let size = 8 * self.structs[frame].fields.len() as i32;
        let tid = self.tid_of(&Ty::Struct(frame, Ro::Mut));
        self.e(I::I32Const(size));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalTee(fp));
        self.e(I::I32Const(0));
        self.e(I::I32Const(size));
        self.e(I::MemoryFill(0));
        let mut fi = 1 + sig.ret.slots();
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

    fn await_target(
        &mut self,
        c: &'s CallExpression<'s>,
        callee: &'s Expression<'s>,
        args: &[&'s Expression<'s>],
    ) -> R<Target<'s>> {
        let named = match callee {
            Expression::Identifier(id) => Some(id.name.as_str()),
            _ => self.space_fn(callee),
        };
        if let Some(n) = named {
            if let Some(l) = self.lookup(n) {
                let what = match l.lam {
                    Some(_) => "local function".to_owned(),
                    None => format!("value of type {}", self.ty_name(&l.ty.clone())),
                };
                return err(
                    callee.span(),
                    format!(
                        "`{n}` here is a {what}, not an async function: rename it to await the function `{n}`"
                    ),
                );
            }
            if self.gfns.contains_key(n) {
                let sig = self.generic_call(n, c.type_arguments.as_deref(), args, c.span)?;
                return Ok((sig, None, n.to_owned()));
            }
            if c.type_arguments.is_some() {
                return err(c.span, format!("`{n}` takes no type arguments"));
            }
            return match self.host_fns.get(n).or_else(|| self.fns.get(n)) {
                Some(s) => Ok((s.clone(), None, n.to_owned())),
                None => err(callee.span(), format!("unknown function `{n}`")),
            };
        }
        match callee {
            Expression::StaticMemberExpression(m) => {
                if c.type_arguments.is_some() {
                    return err(
                        c.span,
                        format!(
                            "`{}` takes no type arguments: methods are not generic",
                            m.property.name
                        ),
                    );
                }
                self.await_method(m)
            }
            _ => err(
                c.span,
                "await takes a direct call of an async function: `await f(...)`",
            ),
        }
    }

    fn await_method(&mut self, m: &'s StaticMemberExpression<'s>) -> R<Target<'s>> {
        let ot = self.expr_type_of_code(&m.object)?;
        if let Ty::Res(ri) = ot {
            let mname = m.property.name.as_str();
            let Some((_, sig)) = self.resources[ri]
                .asy_methods
                .iter()
                .find(|x| x.0 == mname)
                .cloned()
            else {
                let Some((_, idx, params, ret)) = self.resources[ri]
                    .methods
                    .iter()
                    .find(|x| x.0 == mname)
                    .cloned()
                else {
                    return err_rule(
                        m.span,
                        "known-method",
                        format!("{} has no method `{mname}`", self.resources[ri].name),
                    );
                };
                let sig = FnSig {
                    idx,
                    params,
                    ret,
                    asy: None,
                };
                return Ok((sig, Some((&m.object, ot)), mname.to_owned()));
            };
            return Ok((sig, Some((&m.object, ot)), mname.to_owned()));
        }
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
            return err_rule(
                m.span,
                "known-method",
                format!("{} has no method `{mname}`", self.ty_name(&ot)),
            );
        };
        if md.private && self.cur_class != Some(ci) {
            return err_rule(
                m.span,
                "private-stays-inside",
                format!("`{mname}` is private to {}", self.ty_name(&ot)),
            );
        }
        if ot.readonly() {
            return err(
                m.span,
                format!(
                    "{} is readonly, and a method may change it: call methods on a value that is not readonly",
                    self.ty_name(&ot)
                ),
            );
        }
        Ok((md.sig.clone(), Some((&m.object, ot)), mname.to_owned()))
    }

    fn await_slot(&mut self, asig: &AsyncSig, k: i64) -> u32 {
        match asig {
            AsyncSig::App { frame, .. } => {
                let fr = self.asy.as_ref().unwrap().frame;
                let fi = self.structs[fr].fields.len() as u32;
                Rc::make_mut(&mut self.structs[fr]).fields.push((
                    format!("$sub{k}"),
                    Ty::Null(Box::new(Ty::Struct(*frame, Ro::Mut))),
                ));
                8 * fi
            }
            AsyncSig::Host { .. } => 0,
        }
    }

    fn await_result(&mut self, asig: &AsyncSig, ret: &Ty, fp: u32, sub_off: u32) {
        match asig {
            AsyncSig::Host { result } => self.call_import(*result, &[], ret),
            AsyncSig::App { .. } => {
                if *ret != Ty::Void {
                    self.e(I::LocalGet(fp));
                    self.e(I::I32Load(ma(sub_off, 2)));
                    self.load(ret, 8);
                }
            }
        }
    }

    fn await_call(&mut self, a: &'s AwaitExpression<'s>) -> R<&'s CallExpression<'s>> {
        if self.asy.is_none() {
            return err_rule(
                a.span,
                AWAIT_IN_ASYNC,
                "await is only allowed inside an async function: make this function `async` with a `Promise<...>` result",
            );
        }
        if self.await_span != Some(a.span) {
            return err_rule(
                a.span,
                "await-alone",
                "await must be the whole value of a statement: `const x = await f(...)`, `x = await f(...)`, `await f(...);` or `return await f(...);`; put the value in a `const` first, then use it",
            );
        }
        self.await_span = None;
        match unparen(&a.argument) {
            Expression::CallExpression(c) => Ok(c),
            _ => err(
                a.span,
                "await takes a direct call of an async function: `await f(...)`",
            ),
        }
    }

    pub(crate) fn await_value(&mut self, a: &'s AwaitExpression<'s>) -> R<Ty> {
        let c = self.await_call(a)?;
        let args = plain_args(c)?;
        let callee = unparen(&c.callee);
        if let Some(k) = self.awaited_value(callee)? {
            return self.await_fn_value(callee, k, &args, c.span);
        }
        let (sig, this_obj, name) = self.await_target(c, callee, &args)?;
        let Some(asig) = sig.asy.clone() else {
            return err_rule_fix(
                c.span,
                "await-async-only",
                format!("`{name}` is not async: call it without `await`"),
                Some((Span::new(a.span.start, c.span.start), String::new())),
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
        let sub_off = self.await_slot(&asig, k);
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
        self.labels.push(Label::Other);
        if let Some((o, t)) = &this_obj {
            self.expr_as(o, &t.clone())?;
        }
        for (x, p) in args.iter().zip(&sig.params) {
            self.expr_as(x, p)?;
        }
        if let AsyncSig::Host { .. } = asig {
            let mut all: Vec<Ty> = this_obj.iter().map(|(_, t)| t.clone()).collect();
            all.extend(sig.params.iter().cloned());
            self.lower_args(&all);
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
        self.e(I::GlobalGet(G_FNS));
        self.e(I::If(BlockType::Empty));
        self.e(I::Unreachable);
        self.e(I::End);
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
        self.await_result(&asig, &sig.ret, fp, sub_off);
        Ok(sig.ret)
    }
}
