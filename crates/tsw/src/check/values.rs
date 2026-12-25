use std::rc::Rc;

use oxc_ast::ast::{ArrowFunctionBody, ArrowFunctionExpression, Expression, IdentifierReference};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};

use crate::ir::{
    Capture, Expr, Func, FuncId, Kind, Local, LocalId, Shape, Src, Stmt, StmtKind, Target, Way,
};
use crate::syntax::unparen;
use crate::types::{FnSig, Ty};

use super::expr::root_ident;
use super::flow::{Fact, Path};
use super::undo::Made;
use super::{C, Check, Closure, Fail, Frame, Name, Var, fail, fail_fix};

pub(crate) fn kept_in_env(t: &Ty) -> bool {
    let res = |t: &Ty| t.is_ptr() || matches!(t, Ty::Res(_));
    match t {
        Ty::Null(x) => res(x),
        t => res(t),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn find(&mut self, sym: SymbolId, at: usize, span: Span) -> C<Option<Name>> {
        if let Some(n) = self.frames[at].names.get(&sym) {
            return Ok(Some(n.clone()));
        }
        let Some(c) = &self.frames[at].closure else {
            return Ok(None);
        };
        let way = c.way;
        let found = match self.find(sym, at - 1, span)? {
            None => return Ok(None),
            Some(Name::Bad) => return Ok(Some(Name::Bad)),
            Some(Name::Lam(j)) => {
                let deeper = self.frames.split_off(at);
                let made = self
                    .lam_fn_ty(j, None, span)
                    .and_then(|k| self.lam_value(j, k, way, span));
                self.frames.extend(deeper);
                let x = made?;
                Var {
                    id: self.captured(at, x.ty.clone(), Src::Value(x)),
                    mutable: false,
                    last: 0,
                    read: None,
                    known: None,
                    fixed: None,
                    ro_init: None,
                    frozen: false,
                }
            }
            Some(Name::Var(v)) => self.capture_var(&v, at, way, span)?,
        };
        let name = Name::Var(found);
        self.frames[at].names.insert(sym, name.clone());
        Ok(Some(name))
    }

    fn captured(&mut self, at: usize, ty: Ty, src: Src) -> LocalId {
        let cell = matches!(src, Src::Cell(_));
        let fr = &mut self.frames[at];
        let inner = fr.locals.len();
        fr.locals.push(Local { ty, cell });
        let c = fr.closure.as_mut().expect("only a closure captures");
        c.caps.push(Capture { src, inner });
        inner
    }

    fn capture_var(&mut self, v: &Var, at: usize, way: Way, span: Span) -> C<Var> {
        let parent = &self.frames[at - 1];
        let l = parent.locals[v.id].clone();
        let start = self.frames[at].closure.as_ref().map_or(0, |c| c.start);
        if v.mutable && v.last >= start {
            if way != Way::Shares || !l.cell {
                let name = self.text(span);
                return self.stays_out(
                    at,
                    span,
                    &format!("`{name}`, a `let` variable"),
                    "capture-const",
                    format!(
                        "`{name}` is a `let` variable: a function value that leaves its call sees a copy, so copy it into a `const` first, `const now = {name};`"
                    ),
                );
            }
            let id = self.captured(at, l.ty, Src::Cell(v.id));
            self.frames[at].lets.push((id, v.last));
            return Ok(Var { id, ..v.clone() });
        }
        let path = Path {
            root: v.id,
            names: vec![],
        };
        let whole = Expr::new(Kind::Local(v.id), l.ty.clone(), span);
        let fact = parent.flow.get(&path).cloned();
        let known = fact.as_ref().and_then(|f| f.known.clone());
        let x = match fact {
            Some(f) if f.ty != l.ty && !matches!(f.ty, Ty::NullLit | Ty::Never) => {
                Expr::new(Kind::Narrow(Box::new(whole), l.cell), f.ty, span)
            }
            _ => whole,
        };
        let leaves = way == Way::Leaves;
        let ty = if leaves { x.ty.deep() } else { x.ty.clone() };
        Ok(Var {
            id: self.captured(at, ty, Src::Value(x)),
            mutable: false,
            ro_init: None,
            frozen: leaves || v.frozen,
            known: known.or_else(|| v.known.clone()),
            ..v.clone()
        })
    }

    pub(crate) fn find_this(&mut self, at: usize, span: Span) -> C<Option<LocalId>> {
        if let Some(id) = self.frames[at].this {
            return Ok(Some(id));
        }
        let Some(c) = &self.frames[at].closure else {
            return Ok(None);
        };
        let way = c.way;
        let Some(outer) = self.find_this(at - 1, span)? else {
            return Ok(None);
        };
        if way != Way::Shares {
            return self.stays_out(
                at,
                span,
                "`this`",
                "no-capture-this",
                "a function value that leaves its call does not use `this`: copy what it needs first, `const s = this.step;`"
                    .to_owned(),
            );
        }
        self.frames[at - 1].this_ready(span)?;
        let ty = self.frames[at - 1].locals[outer].ty.clone();
        let x = Expr::new(Kind::Local(outer), ty.clone(), span);
        let id = self.captured(at, ty, Src::Value(x));
        self.frames[at].this = Some(id);
        Ok(Some(id))
    }

    fn stays_out<T>(
        &self,
        at: usize,
        span: Span,
        what: &str,
        rule: &'static str,
        msg: String,
    ) -> C<T> {
        let c = self.frames[at].closure.as_ref();
        let c = c.expect("only a closure captures");
        let note = c.why.map_or(String::new(), |s| {
            let (line, _) = crate::line_col(self.src, s);
            format!(" (the function leaves its call on line {line})")
        });
        let Some(named) = c.named else {
            return fail(span, rule, format!("{msg}{note}"));
        };
        let name = self.text(named);
        fail(
            named,
            "local-function-stays",
            format!(
                "`{name}` uses {what}, so it can only stay in its call, and here it leaves it: copy what `{name}` needs into a `const` first{note}"
            ),
        )
    }

    fn lam_fn_ty(&mut self, j: usize, want: Option<usize>, at: Span) -> C<usize> {
        let def = self.fr().fns[j].clone();
        let name = self.text(at);
        if def.open {
            return fail(
                at,
                "no-recursive-local",
                "a local function cannot call itself: make it a top-level function",
            );
        }
        let Some(k) = want else {
            if !def.written_ret {
                return fail(
                    at,
                    "function-value-type",
                    format!(
                        "`{name}` is used as a value here, so its type must be known: give it a return type, `const {name} = (...): T => ...`"
                    ),
                );
            }
            return Ok(self.t.fn_index(FnSig {
                params: def.params,
                ret: def.ret.ty,
                asy: false,
            }));
        };
        let ft = &self.t.fns[k];
        if ft.asy || def.params != ft.params || (def.written_ret && def.ret.ty != ft.ret) {
            return fail(
                at,
                "type-mismatch",
                format!("`{name}` is not {}", self.name(&Ty::Fn(k))),
            );
        }
        Ok(k)
    }

    fn ref_way(&self, span: Span) -> Way {
        if self.sharing.shared_refs.contains(&span.start) {
            Way::Shares
        } else {
            Way::Leaves
        }
    }

    pub(crate) fn local_fn_value(&mut self, j: usize, span: Span) -> C<Expr> {
        let k = self.lam_fn_ty(j, None, span)?;
        self.lam_value(j, k, self.ref_way(span), span)
    }

    fn lam_value(&mut self, j: usize, k: usize, way: Way, at: Span) -> C<Expr> {
        let def = &self.fr().fns[j];
        let (arrow, flow) = (def.arrow, def.flow.clone());
        let now = std::mem::replace(&mut self.f().flow, flow);
        let named = (way == Way::Leaves).then_some(at);
        let made = self.lift(arrow, k, way, named, at);
        self.f().flow = now;
        made
    }

    pub(crate) fn fn_value(&mut self, e: &'s Expression<'s>, k: usize) -> C<Option<Expr>> {
        match unparen(e) {
            Expression::ArrowFunctionExpression(f) => self.value_arrow(f, k).map(Some),
            Expression::Identifier(id) if id.name.as_str() != "undefined" => self.name_as_fn(id, k),
            Expression::FunctionExpression(f) => fail(
                f.span,
                "arrow-functions",
                "write a function value as an arrow function: `(x) => ...`",
            ),
            _ => Ok(None),
        }
    }

    fn name_as_fn(&mut self, id: &'s IdentifierReference<'s>, k: usize) -> C<Option<Expr>> {
        let n = id.name.as_str();
        match self.lookup(id)? {
            Some(Name::Lam(j)) => {
                let k = self.lam_fn_ty(j, Some(k), id.span)?;
                self.lam_value(j, k, self.ref_way(id.span), id.span)
                    .map(Some)
            }
            Some(_) => Ok(None),
            None if self.const_names.contains_key(n) => Ok(None),
            None => self.named_value(n, id.span, k).map(Some),
        }
    }

    pub(crate) fn untyped_arrow(&mut self, f: &'s ArrowFunctionExpression<'s>) -> C<Expr> {
        let mut params = vec![];
        for p in &f.params.items {
            let Some(ta) = &p.type_annotation else {
                return fail(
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
                return fail(
                    f.span,
                    "function-value-type",
                    "a function used as a value needs a known type: put it where a function type is written, or give it a result type, `(x: i64): i64 => ...`",
                );
            }
        };
        let k = self.t.fn_index(FnSig {
            params,
            ret,
            asy: f.r#async,
        });
        self.value_arrow(f, k)
    }

    fn named_value(&mut self, n: &'s str, at: Span, k: usize) -> C<Expr> {
        let ft = Rc::clone(&self.t.fns[k]);
        let Some(target) = self.named_target(n) else {
            if self.gfns.contains_key(n) {
                return fail(
                    at,
                    "generic-needs-arguments",
                    format!(
                        "`{n}` is generic: make a function value that calls it, `(x) => {n}(x)`"
                    ),
                );
            }
            return fail(at, "known-name", format!("unknown `{n}`"));
        };
        let sig = self.target_sig(target);
        let want = self.name(&Ty::Fn(k));
        if sig.params != ft.params || sig.ret != ft.ret {
            return fail(at, "type-mismatch", format!("`{n}` is not {want}"));
        }
        if sig.asy != ft.asy {
            return fail(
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
        let host = matches!(target, Target::Host(_));
        if host && ft.asy {
            return fail(
                at,
                "function-value-type",
                format!(
                    "`{n}` is an async host function: make a function value that awaits it, `async (x) => await {n}(x)`"
                ),
            );
        }
        if host && sig.params.iter().any(|p| matches!(p, Ty::Fn(_))) {
            return fail(
                at,
                "function-value-type",
                format!(
                    "`{n}` takes a function, so it is called by name: make a function value that calls it, `(f) => {n}(f)`"
                ),
            );
        }
        let func = self.named_func(n, target, k, at);
        Ok(Expr::new(Kind::Closure(func), Ty::Fn(k), at))
    }

    fn named_func(&mut self, n: &str, target: Target, k: usize, span: Span) -> FuncId {
        if let Some(f) = self.named.get(&(target, k)) {
            return *f;
        }
        let sig = Rc::clone(&self.t.fns[k]);
        let func = self.reserve(Rc::clone(&sig));
        self.done[func] = Some(Func {
            name: n.to_owned(),
            span,
            shape: Shape::Named { ty: k, target },
            locals: vec![],
            lams: vec![],
            params: vec![],
            ret: sig.ret.clone(),
            asy: sig.asy,
            body: vec![],
        });
        self.named.insert((target, k), func);
        self.made.push(Made::Named((target, k)));
        func
    }

    fn value_arrow(&mut self, f: &'s ArrowFunctionExpression<'s>, k: usize) -> C<Expr> {
        let ft = Rc::clone(&self.t.fns[k]);
        if f.r#async != ft.asy {
            let want = self.name(&Ty::Fn(k));
            if ft.asy {
                return fail_fix(
                    f.span,
                    "async-matches-type",
                    format!("this place wants {want}: write `async` before the arrow"),
                    Some((Span::new(f.span.start, f.span.start), "async ".to_owned())),
                );
            }
            return fail(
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
        self.lift(f, k, way, None, f.span)
    }

    pub(crate) fn arrow_fits(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        ps: &[Ty],
        ret: &Ty,
    ) -> C<()> {
        if f.params.items.len() > ps.len() {
            return fail(
                f.params.span,
                "argument-count",
                format!("the host passes {} argument(s)", ps.len()),
            );
        }
        for (p, t) in f.params.items.iter().zip(ps) {
            let Some(ta) = &p.type_annotation else {
                continue;
            };
            let pt = self.resolve(&ta.type_annotation)?;
            if &pt != t {
                return fail(
                    p.span,
                    "type-mismatch",
                    format!(
                        "this parameter is {}, written as {}",
                        self.name(t),
                        self.name(&pt)
                    ),
                );
            }
        }
        let Some(rt) = &f.return_type else {
            return Ok(());
        };
        let got = if f.r#async {
            match self.promise_of(&rt.type_annotation)? {
                Some(t) => t,
                None => return self.needs_promise(rt.type_annotation.span()),
            }
        } else {
            self.resolve(&rt.type_annotation)?
        };
        if &got != ret {
            return fail(
                rt.span,
                "type-mismatch",
                format!(
                    "the host wants {}, written as {}",
                    self.name(ret),
                    self.name(&got)
                ),
            );
        }
        Ok(())
    }

    fn lift(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        k: usize,
        way: Way,
        named: Option<Span>,
        at: Span,
    ) -> C<Expr> {
        let ft = Rc::clone(&self.t.fns[k]);
        let func = self.reserve(Rc::clone(&ft));
        let mut fr = Frame::new();
        fr.class = self.fr().class;
        fr.asy = ft.asy;
        fr.closure = Some(Closure {
            start: f.span.start,
            way,
            caps: vec![],
            named,
            why: self.sharing.why.get(&at.start).copied(),
        });
        self.frames.push(fr);
        let given: Vec<Fact> = ft.params.iter().cloned().map(Fact::bare).collect();
        let params = self.bind_given(f, &given);
        let body = self.lifted_body(f, &ft.ret);
        let fr = self.frames.pop().expect("the frame pushed above");
        let caps = fr.closure.map_or(vec![], |c| c.caps);
        self.done[func] = Some(Func {
            name: "function value".to_owned(),
            span: f.span,
            shape: Shape::Value { ty: k, caps },
            locals: fr.locals,
            lams: fr.lams,
            params,
            ret: ft.ret.clone(),
            asy: ft.asy,
            body: body?,
        });
        Ok(Expr::new(Kind::Closure(func), Ty::Fn(k), at))
    }

    fn lifted_body(&mut self, f: &'s ArrowFunctionExpression<'s>, ret: &Ty) -> C<Vec<Stmt>> {
        let e = match &f.body {
            ArrowFunctionBody::FunctionBody(b) => {
                let told = self.diags.len();
                let body = self.fn_body(&b.statements, ret, f.span);
                return if self.diags.len() > told {
                    Err(Fail::Told)
                } else {
                    Ok(body)
                };
            }
            e => e
                .as_expression()
                .expect("an arrow body is a block or an expression"),
        };
        if *ret == Ty::Void {
            return self.expr_stmt(e);
        }
        let mut out = vec![];
        let x = match e {
            Expression::AwaitExpression(a) => {
                let got = self.await_into(a, &mut out)?;
                self.fit(got, ret, e.span())?
            }
            _ => {
                self.note_slot(e, false);
                self.expr_as(e, ret)?
            }
        };
        out.push(Stmt {
            kind: StmtKind::Return(Some(x)),
            span: e.span(),
        });
        Ok(out)
    }

    fn frozen_name(&mut self, e: &'s Expression<'s>) -> C<Option<&'s IdentifierReference<'s>>> {
        let Some(id) = root_ident(e) else {
            return Ok(None);
        };
        Ok(match self.lookup(id)? {
            Some(Name::Var(v)) if v.frozen => Some(id),
            _ => None,
        })
    }

    pub(crate) fn change_ok(&mut self, e: &'s Expression<'s>) -> C<()> {
        match self.frozen_name(e)? {
            None => Ok(()),
            Some(id) => fail(
                id.span,
                "no-change-captured",
                format!(
                    "`{}` is a copy the host keeps for this function, and a change to it is lost when the run ends: return the result, or pass it to the host",
                    id.name
                ),
            ),
        }
    }

    pub(crate) fn drop_ok(&mut self, e: &'s Expression<'s>) -> C<()> {
        match self.frozen_name(e)? {
            None => Ok(()),
            Some(id) => fail(
                id.span,
                "no-drop-captured",
                format!(
                    "`{}` is a resource the host keeps for this function, and every later run uses it again: do not drop it here; drop it in the code that handed the function over, once no run needs it",
                    id.name
                ),
            ),
        }
    }

    pub(crate) fn alias_frozen(&mut self, init: &'s Expression<'s>, t: &Ty) -> C<bool> {
        Ok(kept_in_env(t) && self.frozen_name(init)?.is_some())
    }
}
