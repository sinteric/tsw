use std::rc::Rc;

use oxc_ast::ast::{ArrowFunctionExpression, BindingPattern, Expression};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::asyncs::frame_head;
use crate::cx::{Cx, Job};
use crate::fncalls::{HOST_FN, host_result};
use crate::handlers::{FnTy, Lift, LiftBody, ValueAsync, kept_in_env, name_span};
use crate::layout::{ENV_TID, F_ALLOC, F_THAW, N_HELPERS, ma};
use crate::syntax::unparen;
use crate::types::{AsyncSig, FnSig, Label, Local, Ro, StructDef, Ty};
use crate::{CompileError, R, err, err_rule, err_rule_fix};

type Sig = (Vec<ValType>, Vec<ValType>);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Way {
    Leaves,
    Shares,
}

#[derive(Clone, Debug)]
pub(crate) struct Cap {
    pub(crate) name: String,
    pub(crate) ty: Ty,
    pub(crate) cell: bool,
}

#[derive(Clone)]
pub(crate) enum Src {
    Local(u32),
    Lam(usize, usize),
}

#[derive(Clone)]
pub(crate) struct Found {
    pub(crate) cap: Cap,
    pub(crate) src: Src,
}

impl Cap {
    pub(crate) fn vals(&self) -> Vec<ValType> {
        if self.cell {
            vec![ValType::I32]
        } else {
            self.ty.vals()
        }
    }
}

impl<'s> Cx<'s> {
    pub(crate) fn cell_struct(&mut self, t: &Ty) -> usize {
        let name = format!("$cell<{}>", self.ty_name(t));
        if let Some(i) = self.structs.iter().position(|s| s.name == name) {
            return i;
        }
        self.structs.push(Rc::new(StructDef {
            name,
            fields: vec![("value".into(), t.clone())],
            cls: None,
            ro: vec![false],
        }));
        self.structs.len() - 1
    }

    pub(crate) fn cell_ty(&mut self, t: &Ty) -> Ty {
        Ty::Struct(self.cell_struct(t), Ro::Mut)
    }

    pub(crate) fn bind_cell(&mut self, name: &str, ty: Ty) -> u32 {
        let n = ty.vals().len() as u32;
        let vals = self.tmps_of(&ty);
        for k in (0..n).rev() {
            self.e(I::LocalSet(vals + k));
        }
        let ct = self.cell_ty(&ty);
        let tid = self.tid_of(&ct);
        self.e(I::I32Const(8 * n.max(1) as i32));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        let p = self.tmp(ValType::I32);
        self.e(I::LocalTee(p));
        for k in 0..n {
            self.e(I::LocalGet(vals + k));
        }
        self.store(&ty, 0);
        self.var_types.insert(p, ct);
        self.scopes.last_mut().unwrap().insert(
            name.to_owned(),
            Local {
                ty,
                idx: p,
                mutable: true,
                lam: None,
                cell: true,
                lit: None,
            },
        );
        p
    }

    fn tmps_of(&mut self, t: &Ty) -> u32 {
        let vs = t.vals();
        let first = self.n_params + self.locals.len() as u32;
        self.locals.extend(vs);
        first
    }

    pub(crate) fn cell_get(&mut self, l: &Local) {
        self.e(I::LocalGet(l.idx));
        self.load(&l.ty, 0);
    }

    pub(crate) fn cell_set(&mut self, l: &Local) {
        let n = l.ty.vals().len() as u32;
        let vals = self.tmps_of(&l.ty);
        for k in (0..n).rev() {
            self.e(I::LocalSet(vals + k));
        }
        self.e(I::LocalGet(l.idx));
        for k in 0..n {
            self.e(I::LocalGet(vals + k));
        }
        self.store(&l.ty, 0);
    }

    pub(crate) fn lam_fn_ty(&mut self, j: usize, want: Option<usize>, at: Span) -> R<usize> {
        let d = self.lam_defs[j].clone();
        let name = &self.src[at.start as usize..at.end as usize];
        match want {
            Some(k) => {
                let ft = self.fn_types[k].clone();
                if ft.asy || d.params != ft.params || d.ret.as_ref().is_some_and(|r| *r != ft.ret) {
                    return err(at, format!("`{name}` is not {}", self.ty_name(&Ty::Fn(k))));
                }
                Ok(k)
            }
            None => match d.ret {
                Some(ret) => Ok(self.fn_index(FnTy {
                    params: d.params,
                    ret,
                    asy: false,
                })),
                None => err_rule(
                    at,
                    "function-value-type",
                    format!(
                        "`{name}` is used as a value here, so its type must be known: give it a return type, `const {name} = (...): T => ...`"
                    ),
                ),
            },
        }
    }

    pub(crate) fn fn_value(&mut self, e: &'s Expression<'s>, k: usize) -> R<Option<Ty>> {
        match unparen(e) {
            Expression::ArrowFunctionExpression(f) => {
                self.value_arrow(f, k)?;
                Ok(Some(Ty::Fn(k)))
            }
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                if let Some(l) = self.lookup(n).cloned() {
                    let Some(j) = l.lam else {
                        return Ok(None);
                    };
                    let k = self.lam_fn_ty(j, Some(k), id.span)?;
                    let way = if self.sharing.shared_refs.contains(&id.span.start) {
                        Way::Shares
                    } else {
                        Way::Leaves
                    };
                    self.lam_value(j, k, way, id.span)?;
                    return Ok(Some(Ty::Fn(k)));
                }
                if self.const_names.contains_key(n) {
                    return Ok(None);
                }
                self.named_value(n, id.span, k)?;
                Ok(Some(Ty::Fn(k)))
            }
            Expression::FunctionExpression(f) => err(
                f.span,
                "write a function value as an arrow function: `(x) => ...`",
            ),
            _ => Ok(None),
        }
    }

    pub(crate) fn untyped_arrow(&mut self, f: &'s ArrowFunctionExpression<'s>) -> R<Ty> {
        let mut params = vec![];
        for p in &f.params.items {
            let Some(ta) = &p.type_annotation else {
                return err_rule(
                    f.span,
                    "function-value-type",
                    "a function used as a value needs a known type: put it where a function type is written, or type its parameters and its result, `(x: i64): i64 => ...`",
                );
            };
            params.push(self.resolve(&ta.type_annotation)?);
        }
        let ret = match &f.return_type {
            Some(rt) if f.r#async => match self.promise_of(&rt.type_annotation)? {
                Some(t) => t,
                None => return self.needs_promise(rt.type_annotation.span()),
            },
            Some(rt) => self.resolve(&rt.type_annotation)?,
            None => {
                return err_rule(
                    f.span,
                    "function-value-type",
                    "a function used as a value needs a known type: put it where a function type is written, or give it a result type, `(x: i64): i64 => ...`",
                );
            }
        };
        let k = self.fn_index(FnTy {
            params,
            ret,
            asy: f.r#async,
        });
        self.value_arrow(f, k)?;
        Ok(Ty::Fn(k))
    }

    fn named_value(&mut self, n: &'s str, at: Span, k: usize) -> R<()> {
        let ft = self.fn_types[k].clone();
        let (body, sig) = if let Some(sig) = self.fns.get(n).cloned() {
            (LiftBody::Top(n), sig)
        } else if let Some(sig) = self.host_fns.get(n).cloned() {
            (LiftBody::Host(n), sig)
        } else if self.gfns.contains_key(n) {
            return err(
                at,
                format!("`{n}` is generic: make a function value that calls it, `(x) => {n}(x)`"),
            );
        } else {
            return err(at, format!("unknown `{n}`"));
        };
        let want = self.ty_name(&Ty::Fn(k));
        if sig.params != ft.params || sig.ret != ft.ret {
            return err(at, format!("`{n}` is not {want}"));
        }
        if sig.asy.is_some() != ft.asy {
            return err_rule(
                at,
                "async-matches-type",
                if ft.asy {
                    format!(
                        "`{n}` is not async, but this place wants {want}: declare it `async function {n}(...): Promise<...>`, or give `async () => {n}(...)` here"
                    )
                } else {
                    format!(
                        "`{n}` is async, but this place wants {want}: give the place a type returning `Promise`, or give a function that does not wait"
                    )
                },
            );
        }
        if matches!(body, LiftBody::Host(_)) && ft.asy {
            return err(
                at,
                format!(
                    "`{n}` is an async host function: make a function value that awaits it, `async (x) => await {n}(x)`"
                ),
            );
        }
        if matches!(body, LiftBody::Host(_)) && sig.params.iter().any(|p| matches!(p, Ty::Fn(_))) {
            return err(
                at,
                format!(
                    "`{n}` takes a function, so it is called by name: make a function value that calls it, `(f) => {n}(f)`"
                ),
            );
        }
        self.make_value(body, k, vec![], Way::Leaves)?;
        Ok(())
    }

    fn value_arrow(&mut self, f: &'s ArrowFunctionExpression<'s>, k: usize) -> R<()> {
        let ft = self.fn_types[k].clone();
        if f.r#async != ft.asy {
            let want = self.ty_name(&Ty::Fn(k));
            if ft.asy {
                return err_rule_fix(
                    f.span,
                    "async-matches-type",
                    format!("this place wants {want}: write `async` before the arrow"),
                    Some((Span::new(f.span.start, f.span.start), "async ".to_owned())),
                );
            }
            return err_rule(
                f.span,
                "async-matches-type",
                format!(
                    "this function is async, but this place wants {want}: drop `async` and `await`, or give the place a type returning `Promise`"
                ),
            );
        }
        self.arrow_form(f)?;
        self.arrow_fits(f, &ft.params, &ft.ret)?;
        let way = if self.sharing.shared.contains(&f.span.start) {
            Way::Shares
        } else {
            Way::Leaves
        };
        let found = self
            .capture(f, None, way)
            .map_err(|e| self.leaves_note(e, f.span.start))?;
        self.make_value(LiftBody::Arrow(f), k, found, way)?;
        Ok(())
    }

    pub(crate) fn lam_value(&mut self, j: usize, k: usize, way: Way, at: Span) -> R<()> {
        let (f, scope) = (self.lam_defs[j].f, self.lam_defs[j].scope);
        let found = match self.capture(f, Some(scope), way) {
            Ok(found) => found,
            Err(e) if way == Way::Leaves => {
                let name = &self.src[at.start as usize..at.end as usize];
                let what = match e.rule {
                    Some("no-capture-this") => "`this`".to_owned(),
                    _ => {
                        let var = e.msg.split('`').nth(1).unwrap_or("a variable");
                        format!("`{var}`, a `let` variable")
                    }
                };
                let e = err_rule::<()>(
                    at,
                    "local-function-stays",
                    format!(
                        "`{name}` uses {what}, so it can only stay in its call, and here it leaves it: copy what `{name}` needs into a `const` first"
                    ),
                )
                .unwrap_err();
                return Err(self.leaves_note(e, at.start));
            }
            Err(e) => return Err(e),
        };
        self.make_value(LiftBody::Local(f), k, found, way)?;
        Ok(())
    }

    fn leaves_note(&self, mut e: CompileError, at: u32) -> CompileError {
        if !matches!(
            e.rule,
            Some("capture-const" | "no-capture-this" | "local-function-stays")
        ) {
            return e;
        }
        if let Some(s) = self.sharing.why.get(&at) {
            let (line, _) = crate::line_col(self.src, *s);
            e.msg = format!("{} (the function leaves its call on line {line})", e.msg);
        }
        e
    }

    pub(crate) fn capture(
        &self,
        f: &'s ArrowFunctionExpression<'s>,
        scope: Option<usize>,
        way: Way,
    ) -> R<Vec<Found>> {
        let free = &self.free[&f.span.start];
        let mut out = vec![];
        if let Some(t) = free.this {
            if way != Way::Shares {
                return err_rule(
                    t,
                    "no-capture-this",
                    "a function value that leaves its call does not use `this`: copy what it needs first, `const s = this.step;`",
                );
            }
            if let Some(l) = self.lookup("this") {
                out.push(Found {
                    cap: Cap {
                        name: "this".into(),
                        ty: l.ty.clone(),
                        cell: false,
                    },
                    src: Src::Local(l.idx),
                });
            }
        }
        let top = scope.map_or(self.scopes.len(), |s| s + 1);
        for n in &free.names {
            let Some(l) = self.scopes[..top].iter().rev().find_map(|s| s.get(n)) else {
                continue;
            };
            let at = name_span(self.src, f.span, n);
            if let Some(j) = l.lam {
                out.push(Found {
                    cap: Cap {
                        name: n.clone(),
                        ty: Ty::Void,
                        cell: false,
                    },
                    src: Src::Lam(j, at.start as usize),
                });
                continue;
            }
            if l.mutable {
                if way == Way::Shares && l.cell {
                    out.push(Found {
                        cap: Cap {
                            name: n.clone(),
                            ty: l.ty.clone(),
                            cell: true,
                        },
                        src: Src::Local(l.idx),
                    });
                    continue;
                }
                return err_rule(
                    at,
                    "capture-const",
                    format!(
                        "`{n}` is a `let` variable: a function value that leaves its call sees a copy, so copy it into a `const` first, `const now = {n};`"
                    ),
                );
            }
            let ty = if way == Way::Shares {
                l.ty.clone()
            } else {
                l.ty.deep()
            };
            out.push(Found {
                cap: Cap {
                    name: n.clone(),
                    ty,
                    cell: false,
                },
                src: Src::Local(l.idx),
            });
        }
        Ok(out)
    }

    pub(crate) fn make_value(
        &mut self,
        body: LiftBody<'s>,
        k: usize,
        found: Vec<Found>,
        way: Way,
    ) -> R<u32> {
        let mut ready = vec![];
        for mut f in found {
            if let Src::Lam(j, at) = f.src {
                let at = Span::new(at as u32, (at + f.cap.name.len()) as u32);
                let fk = self.lam_fn_ty(j, None, at)?;
                let inner = if way == Way::Shares {
                    Way::Shares
                } else {
                    Way::Leaves
                };
                self.lam_value(j, fk, inner, at)?;
                let t = self.tmp(ValType::I32);
                self.e(I::LocalSet(t));
                f.cap.ty = Ty::Fn(fk);
                f.src = Src::Local(t);
            }
            ready.push(f);
        }
        let li = self.lifts.len();
        let mut ptrs = vec![];
        let mut slots = vec![];
        let mut s = 1u32;
        for f in &ready {
            let Src::Local(idx) = f.src else {
                unreachable!()
            };
            if f.cap.cell {
                let ct = self.cell_ty(&f.cap.ty);
                ptrs.push((8 * s, ct));
            } else if kept_in_env(&f.cap.ty) {
                ptrs.push((8 * s, f.cap.ty.clone()));
            }
            for (j, v) in f.cap.vals().into_iter().enumerate() {
                slots.push((idx + j as u32, v, 8 * s));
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
        let value_asy = self.fn_types[k].asy;
        if value_asy {
            self.e(I::LocalGet(env));
            self.e(I::I32Const(li as i32 + 1));
            self.e(I::I32Store(ma(4, 2)));
        }
        for (idx, v, off) in slots {
            self.e(I::LocalGet(env));
            self.e(I::LocalGet(idx));
            self.store_vt(v, off);
        }
        self.e(I::LocalGet(env));
        self.env_ptrs.push(ptrs);
        let caps: Vec<Cap> = ready.into_iter().map(|f| f.cap).collect();
        let class = caps
            .iter()
            .any(|c| c.name == "this")
            .then_some(self.cur_class)
            .flatten();
        let parts = value_asy.then(|| self.value_async(body, k, &caps, way, class));
        self.lifts.push(Rc::new(Lift {
            gcx: self.gcx.clone(),
            body,
            ty: k,
            caps,
            value_asy: parts,
            way,
            class,
        }));
        if let Some(p) = parts {
            self.env_ptrs.push(vec![]);
            self.lifts.push(Rc::new(Lift {
                gcx: self.gcx.clone(),
                body: LiftBody::Resume(p.body),
                ty: k,
                caps: vec![],
                value_asy: None,
                way,
                class: None,
            }));
        }
        Ok(env)
    }

    fn value_async(
        &mut self,
        body: LiftBody<'s>,
        k: usize,
        caps: &[Cap],
        way: Way,
        class: Option<usize>,
    ) -> ValueAsync {
        let ft = self.fn_types[k].clone();
        match body {
            LiftBody::Top(name) => {
                let sig = self.fns[name].clone();
                let Some(AsyncSig::App { body, .. }) = sig.asy else {
                    unreachable!()
                };
                ValueAsync {
                    start: sig.idx,
                    body,
                }
            }
            LiftBody::Arrow(f) | LiftBody::Local(f) => {
                let li = self.lifts.len();
                self.structs.push(Rc::new(StructDef {
                    name: format!("$value{li}$frame"),
                    fields: frame_head(&ft.ret),
                    cls: None,
                    ro: vec![],
                }));
                let frame = self.structs.len() - 1;
                let body = self.fb + N_HELPERS + self.jobs.len() as u32;
                let mut params: Vec<Ty> = caps
                    .iter()
                    .map(|c| {
                        if c.cell {
                            self.cell_ty(&c.ty)
                        } else {
                            c.ty.clone()
                        }
                    })
                    .collect();
                params.extend(ft.params.iter().cloned());
                let sig = FnSig {
                    idx: body + 1,
                    params,
                    ret: ft.ret.clone(),
                    asy: Some(AsyncSig::App { body, frame }),
                };
                self.jobs.push(Rc::new(Job::ValueBody {
                    f,
                    sig: sig.clone(),
                    caps: caps.to_vec(),
                    frame,
                    gcx: self.gcx.clone(),
                    way,
                    class,
                }));
                self.jobs.push(Rc::new(Job::AStart {
                    sig,
                    frame,
                    this: None,
                }));
                ValueAsync {
                    start: body + 1,
                    body,
                }
            }
            LiftBody::Host(_) | LiftBody::Resume(_) => unreachable!(),
        }
    }

    pub(crate) fn bind_caps(&mut self, caps: &[Cap], way: Way, env: u32) {
        let mut off = 8u32;
        for c in caps {
            if c.cell {
                let p = self.tmp(ValType::I32);
                self.e(I::LocalGet(env));
                self.e(I::I32Load(ma(off, 2)));
                self.e(I::LocalSet(p));
                off += 8;
                let ct = self.cell_ty(&c.ty);
                self.var_types.insert(p, ct);
                self.scopes.last_mut().unwrap().insert(
                    c.name.clone(),
                    Local {
                        ty: c.ty.clone(),
                        idx: p,
                        mutable: true,
                        lam: None,
                        cell: true,
                        lit: None,
                    },
                );
                continue;
            }
            let idx = self.new_local(&c.ty);
            for (j, v) in c.ty.vals().into_iter().enumerate() {
                self.e(I::LocalGet(env));
                self.load_vt(v, off);
                self.e(I::LocalSet(idx + j as u32));
                off += 8;
            }
            match way {
                Way::Shares => self.bind(&c.name, c.ty.clone(), idx, false),
                _ => {
                    self.bind(&c.name, c.ty.deep(), idx, false);
                    self.frozen.push(idx);
                }
            }
        }
    }

    fn value_start(&mut self, l: &Lift<'s>, parts: ValueAsync) -> (Sig, WFunction) {
        let ft = self.fn_types[l.ty].clone();
        self.begin_fn(&Ty::Void, None);
        let mut pv = vec![ValType::I32];
        pv.extend(ft.params.iter().flat_map(Ty::vals));
        self.n_params = pv.len() as u32;
        if l.caps.iter().any(|c| kept_in_env(&c.ty)) {
            self.e(I::LocalGet(0));
            self.e(I::Call(self.fb + F_THAW));
            self.e(I::LocalSet(0));
        }
        let mut off = 8u32;
        for c in &l.caps {
            for v in c.vals() {
                self.e(I::LocalGet(0));
                self.load_vt(v, off);
                off += 8;
            }
        }
        for j in 1..self.n_params {
            self.e(I::LocalGet(j));
        }
        self.e(I::Call(parts.start));
        ((pv, vec![ValType::I32]), self.end_fn())
    }

    pub(crate) fn value_lift_fn(&mut self, li: usize) -> R<(Sig, WFunction)> {
        let l = Rc::clone(&self.lifts[li]);
        if let LiftBody::Resume(body) = l.body {
            let mut f = WFunction::new([]);
            f.instruction(&I::LocalGet(0));
            f.instruction(&I::Call(body));
            f.instruction(&I::End);
            return Ok(((vec![ValType::I32], vec![]), f));
        }
        if let Some(parts) = l.value_asy {
            return Ok(self.value_start(&l, parts));
        }
        let ft = self.fn_types[l.ty].clone();
        self.begin_fn(&ft.ret, l.class);
        let mut pv = vec![ValType::I32];
        pv.extend(ft.params.iter().flat_map(Ty::vals));
        self.n_params = pv.len() as u32;
        self.bind_caps(&l.caps, l.way, 0);
        let mut given = vec![];
        let mut at = 1u32;
        for t in &ft.params {
            given.push((at, t.clone()));
            at += t.vals().len() as u32;
        }
        let push_given = |s: &mut Self| {
            for (idx, t) in &given {
                for j in 0..t.vals().len() as u32 {
                    s.e(I::LocalGet(idx + j));
                }
            }
        };
        match l.body {
            LiftBody::Top(name) => {
                push_given(self);
                let sig = self.fns[name].clone();
                self.e(I::Call(sig.idx));
            }
            LiftBody::Host(name) => {
                push_given(self);
                let sig = self.host_fns[name].clone();
                self.call_import(sig.idx, &sig.params, &sig.ret);
            }
            LiftBody::Resume(_) => unreachable!(),
            LiftBody::Arrow(f) | LiftBody::Local(f) => {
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

    pub(crate) fn value_type_of(&mut self, e: &'s Expression<'s>) -> Option<R<usize>> {
        match self.expr_type_of_code(e) {
            Ok(Ty::Fn(k)) => Some(Ok(k)),
            Ok(t @ Ty::Null(_)) if matches!(&t, Ty::Null(x) if matches!(**x, Ty::Fn(_))) => {
                let shown = &self.src[e.span().start as usize..e.span().end as usize];
                let check = if matches!(unparen(e), Expression::Identifier(_)) {
                    format!("if ({shown} !== null) {{ {shown}(...); }}")
                } else {
                    format!("const f = {shown}; if (f !== null) {{ f(...); }}")
                };
                Some(err(
                    e.span(),
                    format!(
                        "`{shown}` is {}: check it first, `{check}`",
                        self.ty_name(&t)
                    ),
                ))
            }
            _ => None,
        }
    }

    pub(crate) fn call_value(
        &mut self,
        callee: &'s Expression<'s>,
        k: usize,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        let ft = self.fn_types[k].clone();
        if ft.asy {
            let shown = &self.src[callee.span().start as usize..callee.span().end as usize];
            return self.unawaited(span, shown, false);
        }
        if args.len() != ft.params.len() {
            return err(
                span,
                format!(
                    "{} takes {} argument(s)",
                    self.ty_name(&Ty::Fn(k)),
                    ft.params.len()
                ),
            );
        }
        self.expr_as(callee, &Ty::Fn(k))?;
        let env = self.tmp(ValType::I32);
        self.e(I::LocalTee(env));
        for (a, p) in args.iter().zip(&ft.params) {
            self.expr_as(a, p)?;
        }
        self.indirect(env, k);
        Ok(ft.ret)
    }

    pub(crate) fn awaited_value(&mut self, callee: &'s Expression<'s>) -> R<Option<usize>> {
        match callee {
            Expression::Identifier(id) => match self.lookup(id.name.as_str()) {
                Some(l) if l.lam.is_none() && matches!(l.ty, Ty::Fn(_) | Ty::Null(_)) => {
                    self.value_type_of(callee).transpose()
                }
                _ => Ok(None),
            },
            Expression::StaticMemberExpression(m) => {
                if self.space_fn(callee).is_some() {
                    return Ok(None);
                }
                let ot = self.expr_type_of_code(&m.object)?;
                let method = m.property.name.as_str();
                if !matches!(ot, Ty::Struct(..) | Ty::Variant(..))
                    || self
                        .class_of(&ot)
                        .is_some_and(|ci| self.classes[ci].methods.iter().any(|x| x.name == method))
                {
                    return Ok(None);
                }
                self.value_type_of(callee).transpose()
            }
            _ => self.value_type_of(callee).transpose(),
        }
    }

    fn awaitable(&self, callee: &'s Expression<'s>, k: usize, count: usize, span: Span) -> R<FnTy> {
        let ft = self.fn_types[k].clone();
        if !ft.asy {
            let shown = &self.src[callee.span().start as usize..callee.span().end as usize];
            return err_rule(
                span,
                "await-async-only",
                format!(
                    "`{shown}` is {}, not async: call it without `await`",
                    self.ty_name(&Ty::Fn(k))
                ),
            );
        }
        if count != ft.params.len() {
            return err(
                span,
                format!(
                    "{} takes {} argument(s)",
                    self.ty_name(&Ty::Fn(k)),
                    ft.params.len()
                ),
            );
        }
        Ok(ft)
    }

    fn await_slots(&mut self, k: usize, kk: i64) -> (u32, u32) {
        let ret = self.fn_types[k].ret.clone();
        let vframe = self.value_frame(&ret);
        let fr = self.asy.as_ref().unwrap().frame;
        let fi = self.structs[fr].fields.len() as u32;
        Rc::make_mut(&mut self.structs[fr]).fields.push((
            format!("$sub{kk}"),
            Ty::Null(Box::new(Ty::Struct(vframe, Ro::Mut))),
        ));
        Rc::make_mut(&mut self.structs[fr])
            .fields
            .push((format!("$fn{kk}"), Ty::Fn(k)));
        (8 * fi, 8 * (fi + 1))
    }

    pub(crate) fn await_fn_value(
        &mut self,
        callee: &'s Expression<'s>,
        k: usize,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        let ft = self.awaitable(callee, k, args.len(), span)?;
        let (fp, rs, kk) = {
            let x = self.asy.as_mut().unwrap();
            let kk = x.next;
            x.next += 1;
            (x.fp, x.rs, kk)
        };
        let slots = self.await_slots(k, kk);
        let host = self.host_value(k);
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
        self.labels.push(Label::Other);
        self.expr_as(callee, &Ty::Fn(k))?;
        let env = self.tmp(ValType::I32);
        self.e(I::LocalSet(env));
        self.e(I::LocalGet(fp));
        self.e(I::LocalGet(env));
        self.e(I::I32Store(ma(slots.1, 2)));
        let mut held = vec![];
        for (a, p) in args.iter().zip(&ft.params) {
            self.expr_as(a, p)?;
            let vs = p.vals();
            let ls: Vec<u32> = vs.iter().map(|v| self.tmp(*v)).collect();
            for l in ls.iter().rev() {
                self.e(I::LocalSet(*l));
            }
            held.extend(ls);
        }
        let push = |s: &mut Self| {
            s.e(I::LocalGet(env));
            for l in &held {
                s.e(I::LocalGet(*l));
            }
        };
        if let Some(sig) = &host {
            self.e(I::LocalGet(env));
            self.e(I::I32Const(HOST_FN));
            self.e(I::I32And);
            self.e(I::If(BlockType::Empty));
            push(self);
            self.lower_args(&sig.params);
            self.e(I::Call(sig.idx));
            self.e(I::I32Eqz);
            self.suspend_if(kk);
            self.e(I::Else);
        }
        push(self);
        self.start_value(k, slots.0, env, kk);
        if host.is_some() {
            self.e(I::End);
        }
        self.e(I::Else);
        self.spill(true);
        self.e(I::I64Const(0));
        self.e(I::LocalSet(rs));
        self.resume_value(host.is_some(), slots, kk);
        self.labels.pop();
        self.e(I::End);
        self.value_result(&ft.ret, host.as_ref(), slots);
        Ok(ft.ret)
    }

    fn suspend_if(&mut self, kk: i64) {
        self.e(I::If(BlockType::Empty));
        self.spill(false);
        self.set_state(kk);
        self.e(I::Return);
        self.e(I::End);
    }

    fn start_value(&mut self, k: usize, sub_off: u32, env: u32, kk: i64) {
        let fp = self.asy.as_ref().unwrap().fp;
        let mut pv = vec![ValType::I32];
        pv.extend(self.fn_types[k].params.iter().flat_map(Ty::vals));
        let ti = self.type_idx(pv, vec![ValType::I32]);
        self.e(I::LocalGet(env));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::CallIndirect {
            type_index: ti,
            table_index: 0,
        });
        let sub = self.tmp(ValType::I32);
        self.e(I::LocalSet(sub));
        self.e(I::LocalGet(fp));
        self.e(I::LocalGet(sub));
        self.e(I::I32Store(ma(sub_off, 2)));
        self.e(I::LocalGet(sub));
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::I64Const(-1));
        self.e(I::I64Ne);
        self.suspend_if(kk);
    }

    fn resume_value(&mut self, host: bool, (sub_off, fn_off): (u32, u32), kk: i64) {
        let fp = self.asy.as_ref().unwrap().fp;
        if host {
            self.e(I::LocalGet(fp));
            self.e(I::I32Load(ma(fn_off, 2)));
            self.e(I::I32Const(HOST_FN));
            self.e(I::I32And);
            self.e(I::I32Eqz);
            self.e(I::If(BlockType::Empty));
        }
        let ti = self.type_idx(vec![ValType::I32], vec![]);
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(sub_off, 2)));
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(fn_off, 2)));
        self.e(I::I32Load(ma(4, 2)));
        self.e(I::CallIndirect {
            type_index: ti,
            table_index: 0,
        });
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(sub_off, 2)));
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::I64Const(-1));
        self.e(I::I64Ne);
        self.e(I::If(BlockType::Empty));
        self.set_state(kk);
        self.e(I::Return);
        self.e(I::End);
        if host {
            self.e(I::End);
        }
    }

    fn value_result(&mut self, ret: &Ty, host: Option<&FnSig>, (sub_off, fn_off): (u32, u32)) {
        if *ret == Ty::Void && host.is_none() {
            return;
        }
        let fp = self.asy.as_ref().unwrap().fp;
        let app = |s: &mut Self| {
            if *ret != Ty::Void {
                s.e(I::LocalGet(fp));
                s.e(I::I32Load(ma(sub_off, 2)));
                s.load(ret, 8);
            }
        };
        let Some(sig) = host else {
            app(self);
            return;
        };
        let Some(result) = host_result(sig) else {
            unreachable!()
        };
        let rv = ret.vals();
        let bt = match rv.as_slice() {
            [] => BlockType::Empty,
            [v] => BlockType::Result(*v),
            _ => BlockType::FunctionType(self.type_idx(vec![], rv.clone())),
        };
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(fn_off, 2)));
        self.e(I::I32Const(HOST_FN));
        self.e(I::I32And);
        self.e(I::If(bt));
        self.call_import(result, &[], ret);
        self.e(I::Else);
        app(self);
        self.e(I::End);
    }

    pub(crate) fn value_frame(&mut self, ret: &Ty) -> usize {
        let name = format!("$frame<{}>", self.ty_name(ret));
        if let Some(i) = self.structs.iter().position(|s| s.name == name) {
            return i;
        }
        self.structs.push(Rc::new(StructDef {
            name,
            fields: frame_head(ret),
            cls: None,
            ro: vec![],
        }));
        self.structs.len() - 1
    }
}
