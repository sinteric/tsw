use std::collections::HashMap;
use std::rc::Rc;

use oxc_ast::ast::{ArrowFunctionExpression, BindingIdentifier, Expression, IdentifierReference};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};

use crate::ir::{
    Capture, Expr, Func, FuncId, Kind, Local, LocalId, Shape, Src, Stands, Target, Way,
};
use crate::syntax::{builtin, unparen};
use crate::types::{FnSig, Ty};
use crate::typetab::Types;

use super::arrows::Given;
use super::awaits::write_async;
use super::decl::Work;
use super::elsewhere::unknown_name;
use super::expr::{read_early, root_ident};
use super::flow::{Path, Root};
use super::generators::no_function_here;
use super::generic_local::generic_value;
use super::infer::Code;
use super::lends::Runs;
use super::rest::takes_rest;
use super::statics::called_only;
use super::undo::Made;
use super::{C, Check, Closure, Fail, Frame, Goal, Name, Var, fail};

fn asked_early<T>(span: Span) -> C<T> {
    fail(
        span,
        "write-types",
        "a type above asks for the type of this constant before anything says what this function returns: write its return type, `(x: T): R => ...`",
    )
}

pub(crate) fn kept_in_env(t: &Ty) -> bool {
    let res = |t: &Ty| t.is_ptr() || matches!(t, Ty::Res(_));
    match t {
        Ty::Null(x, _) => res(x),
        t => res(t),
    }
}

type Asked = (u32, FnSig, Option<Ty>);

#[derive(Default)]
pub(super) struct Leaving {
    depth: usize,
    changing: Vec<(Asked, u32)>,
    pub(super) changes_at: HashMap<FuncId, u32>,
}

#[derive(Clone)]
pub(crate) struct Lift<'s> {
    pub(crate) code: Code<'s>,
    me: Option<SymbolId>,
    pub(crate) sig: FnSig,
    ret: Option<Ty>,
    way: Way,
    named: Option<Span>,
    at: Span,
    goal: Goal,
    mark: Option<LocalId>,
}

impl<'s> Lift<'s> {
    pub(crate) fn typed(self, sig: FnSig) -> Lift<'s> {
        let ret = Some(sig.ret.clone());
        Lift { sig, ret, ..self }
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
        if at == 0 {
            return Ok(None);
        }
        let way = c.way;
        let found = match self.find(sym, at - 1, span)? {
            None => return Ok(None),
            Some(name @ (Name::Bad | Name::Gen(_))) => {
                self.frames[at].names.insert(sym, name.clone());
                return Ok(Some(name));
            }
            Some(Name::Lam(j)) => {
                let deeper = self.frames.split_off(at);
                let way = match (way, self.way_at(span)) {
                    (Way::ToHost, _) | (_, Way::ToHost) => Way::ToHost,
                    _ => Way::Leaves,
                };
                let made = self
                    .lam_fn_ty(j, None, span)
                    .and_then(|k| self.lam_value(j, k, way, span));
                self.frames.extend(deeper);
                let x = made?;
                Var::constant(self.captured(at, x.ty.clone(), Src::Value(x)))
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
        let unset = v.unset.filter(|_| !parent.flow.is_filled(v.id));
        if v.pending {
            return Ok(Var::constant(self.captured(at, l.ty, Src::Cell(v.id))));
        }
        let start = self.frames[at].closure.as_ref().map_or(0, |c| c.start);
        if v.mutable && v.last >= start {
            if !way.shares() || !l.cell {
                let name = self.text(span);
                return self.stays_out(
                    at,
                    span,
                    &format!("`{name}`, a variable that changes"),
                    "capture-const",
                    format!(
                        "`{name}` changes, and a function that the host gets sees a copy: copy it into a `const` first, `const now = {name};`"
                    ),
                );
            }
            let id = self.captured(at, l.ty, Src::Cell(v.id));
            self.frames[at].lets.push((id, v.last));
            return Ok(Var {
                id,
                unset,
                ..v.clone()
            });
        }
        if let Some(unset) = unset {
            return read_early(self.text(span), span, unset);
        }
        let path = Path {
            root: Root::Local(v.id),
            names: vec![],
        };
        let whole = Expr::new(Kind::Local(v.id), l.ty.clone(), span);
        let fact = parent.flow.get(&path).cloned();
        let known = fact.as_ref().and_then(|f| f.known.clone());
        let is_told = |f: &Ty| self.t.told_list(&l.ty, f).is_some();
        let told = fact.as_ref().map(|f| f.ty.clone()).filter(is_told);
        let told = told.or_else(|| v.told.clone().filter(|_| fact.is_none()));
        let x = match fact.filter(|_| told.is_none()) {
            Some(f) if f.ty != l.ty && !matches!(f.ty, Ty::NullLit | Ty::Never) => {
                let check = l.cell || parent.flow.is_told(path.root);
                Expr::new(Kind::Narrow(Box::new(whole), check), f.ty, span)
            }
            _ => whole,
        };
        let copies = !way.shares();
        let ty = if copies { x.ty.deep() } else { x.ty.clone() };
        let known = known.or_else(|| v.known.clone()).or(x.known.clone());
        Ok(Var {
            id: self.captured(at, ty, Src::Value(x)),
            mutable: false,
            ro_init: None,
            frozen: copies || v.frozen,
            known,
            unset: None,
            told,
            ..v.clone()
        })
    }

    pub(crate) fn find_this(&mut self, at: usize, span: Span) -> C<Option<LocalId>> {
        if self.frames[at].bare {
            return Ok(None);
        }
        if let Some(id) = self.frames[at].this {
            return Ok(Some(id));
        }
        let Some(c) = &self.frames[at].closure else {
            return Ok(None);
        };
        if c.bare || at == 0 {
            return Ok(None);
        }
        let way = c.way;
        let Some(outer) = self.find_this(at - 1, span)? else {
            return Ok(None);
        };
        if !way.shares() {
            return self.stays_out(
                at,
                span,
                "`this`",
                "no-capture-this",
                "a function that the host gets does not use `this`: copy what it needs first, `const s = this.step;`"
                    .to_owned(),
            );
        }
        let start = self.frames[at].closure.as_ref().map(|c| c.start);
        let outer_frame = &mut self.frames[at - 1];
        match outer_frame.value_of {
            Some((own, name)) if start == Some(own) => outer_frame.runs_whole.push(name),
            _ => outer_frame.this_ready(span)?,
        }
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
            format!(
                " (the host gets the function on {})",
                self.line(s, span.start)
            )
        });
        let Some(named) = c.named else {
            return fail(span, rule, format!("{msg}{note}"));
        };
        let name = self.text(named);
        fail(
            named,
            "local-function-stays",
            format!(
                "`{name}` uses {what}, so it stays in the program, and here the host gets it: copy what `{name}` needs into a `const` first{note}"
            ),
        )
    }

    fn lam_fn_ty(&mut self, j: usize, want: Option<usize>, at: Span) -> C<usize> {
        let def = self.fr().fns[j].clone();
        let name = self.text(at);
        let rest = takes_rest(Some(&def.defaults));
        let Some(k) = want else {
            return Ok(self.t.fn_index(FnSig {
                params: def.params,
                rest,
                ret: def.ret.ty.value(),
                asy: false,
            }));
        };
        let ft = Rc::clone(&self.t.fns[k]);
        let own = FnSig {
            params: def.params,
            rest,
            ret: if def.written_ret {
                def.ret.ty
            } else {
                ft.ret.clone()
            },
            asy: false,
        };
        let fills = Some(&def.defaults);
        let not = |s: &Self| {
            let (want, hint) = (s.name(&Ty::Fn(k)), s.read_hint());
            let least = s.may_lack(name, (&own, &ft), fills);
            format!("`{name}` is not {want}{hint}{least}")
        };
        let shown = format!("`{name}`");
        let to = (self.runs_here(j), &shown[..]);
        let sig = self.as_reader(to, &own, &ft.given_to(&own), at, |s| {
            fail(at, "type-mismatch", not(s))
        })?;
        let read = self.t.fn_index(sig.clone());
        if !self.t.read_as(&Ty::Fn(read), &Ty::Fn(k)) && !self.goes_through(&sig, &ft, fills) {
            return fail(at, "type-mismatch", not(self));
        }
        Ok(read)
    }

    fn way_at(&self, span: Span) -> Way {
        let at = &span.start;
        if self.sharing.to_host.contains(at) {
            Way::ToHost
        } else if self.sharing.shared.contains(at) && !self.sharing.left.contains(at) {
            Way::Shares
        } else {
            Way::Leaves
        }
    }

    pub(crate) fn local_fn_value(&mut self, j: usize, span: Span) -> C<Expr> {
        let k = self.lam_fn_ty(j, None, span)?;
        self.lam_value(j, k, self.way_at(span), span)
    }

    fn lam_value(&mut self, j: usize, k: usize, way: Way, at: Span) -> C<Expr> {
        let def = &self.fr().fns[j];
        let (code, flow, mark) = (def.code, def.flow.clone(), def.mark);
        let now = std::mem::replace(&mut self.f().flow, flow);
        let named = (way != Way::Shares).then_some(at);
        let made = self.lift(Lift {
            code,
            me: None,
            sig: (*self.t.fns[k]).clone(),
            ret: Some(self.t.fns[k].ret.clone()),
            way,
            named,
            at,
            goal: Goal::Value,
            mark,
        });
        self.f().flow = now;
        made
    }

    pub(crate) fn fn_value(&mut self, e: &'s Expression<'s>, k: usize) -> C<Option<Expr>> {
        match unparen(e) {
            Expression::ArrowFunctionExpression(f) => self.value_arrow(f, k).map(Some),
            Expression::Identifier(id) if id.name.as_str() != "undefined" => self.name_as_fn(id, k),
            Expression::FunctionExpression(f) => no_function_here(
                f,
                "write a function value as an arrow function: `(x) => ...`",
            ),
            _ => Ok(None),
        }
    }

    fn name_as_fn(&mut self, id: &'s IdentifierReference<'s>, k: usize) -> C<Option<Expr>> {
        let n = id.name.as_str();
        match self.lookup(id)? {
            Some(Name::Lam(j)) => {
                let own = self.lam_fn_ty(j, Some(k), id.span)?;
                let fills = Rc::clone(&self.fr().fns[j].defaults);
                let x = self.lam_value(j, own, self.way_at(id.span), id.span)?;
                self.adapted(x, &Ty::Fn(k), Some(&fills)).map(Some)
            }
            Some(Name::Gen(_)) => generic_value(n, id.span),
            Some(Name::Var(v)) => {
                let x = self.var_value(&v, id.span);
                let params = match x.ty {
                    Ty::Fn(own) => self.t.fns[k].given_to(&self.t.fns[own]),
                    _ => vec![],
                };
                let want = self.name(&Ty::Fn(k));
                let not = |s: &mut Self, shown: &str, _: &FnSig| {
                    let hint = s.read_hint();
                    fail(
                        id.span,
                        "type-mismatch",
                        format!("{shown} is not {want}{hint}"),
                    )
                };
                let x = self.held_as_reader(id, x, &params, not)?;
                let sym = self.symbol(id);
                let fills = sym.and_then(|s| self.fills.local.get(&s).cloned());
                self.adapted(x, &Ty::Fn(k), fills.as_ref()).map(Some)
            }
            Some(_) => Ok(None),
            None if self.const_names.contains_key(n) => Ok(None),
            None => self.named_value(n, id.span, k).map(Some),
        }
    }

    pub(crate) fn untyped_sig(
        &mut self,
        code: Code<'s>,
        me: Option<&'s BindingIdentifier<'s>>,
    ) -> C<FnSig> {
        match me {
            Some(_) => code.plain()?,
            None => self.arrow_form(code, None)?,
        }
        let mut params = vec![];
        for p in &code.params().items {
            if me.is_some() {
                params.push(self.param_type(p)?);
                continue;
            }
            let Some(ta) = &p.type_annotation else {
                return fail(
                    code.span(),
                    "function-value-type",
                    "a function used as a value needs a known type: put it where a function type is written, or type its parameters, `(x: i64) => ...`",
                );
            };
            params.push(self.resolve(&ta.type_annotation)?);
        }
        if let Some(r) = &code.params().rest {
            params.push(self.rest_type(r)?);
        }
        let ret = self.written_result(code)?.unwrap_or(Ty::Void);
        if let Some(s) = me.and_then(|b| b.symbol_id.get()) {
            let rest = code.params().rest.is_some();
            let defaults = self.fn_defaults(code, (&params, rest))?;
            self.fills.local.insert(s, defaults);
        }
        Ok(FnSig {
            params,
            rest: code.params().rest.is_some(),
            ret,
            asy: code.asy(),
        })
    }

    pub(crate) fn untyped_value(
        &mut self,
        code: Code<'s>,
        me: Option<&'s BindingIdentifier<'s>>,
    ) -> C<Expr> {
        let sig = self.untyped_sig(code, me)?;
        let again = self.sharing.recursive.contains(&code.span().start);
        let open = code.ret().is_none() && !(again && code.gives_nothing());
        if let (true, true, Some(b)) = (again, open, me) {
            return Self::needs_result(&b.name, b.span);
        }
        let ret = (!open).then(|| sig.ret.clone());
        self.lift(self.named_lift(code, me, sig, ret))
    }

    pub(crate) fn named_lift(
        &self,
        code: Code<'s>,
        me: Option<&'s BindingIdentifier<'s>>,
        sig: FnSig,
        ret: Option<Ty>,
    ) -> Lift<'s> {
        let again = self.sharing.recursive.contains(&code.span().start);
        Lift {
            code,
            me: me.and_then(|b| b.symbol_id.get()),
            sig,
            ret,
            way: self.way_at(code.span()),
            named: me.filter(|_| again).map(|b| b.span),
            at: code.span(),
            goal: Goal::Value,
            mark: None,
        }
    }

    fn written_result(&mut self, code: Code<'s>) -> C<Option<Ty>> {
        let Some(rt) = code.ret() else {
            return Ok(None);
        };
        if code.generator() {
            return self.generator_type(&rt.type_annotation).map(Some);
        }
        if !code.asy() {
            return self.resolve(&rt.type_annotation).map(Some);
        }
        match self.promise_of(&rt.type_annotation)? {
            Some(t) => Ok(Some(t)),
            None => self.needs_promise(rt.type_annotation.span()),
        }
    }

    pub(crate) fn inferred_value(
        &mut self,
        code: Code<'s>,
        (params, rest): (Vec<Ty>, bool),
        hint: Option<Ty>,
    ) -> C<Expr> {
        let written = self.written_result(code)?;
        let ret = written.clone().or(hint);
        let want = FnSig {
            params,
            rest,
            ret: written.unwrap_or(Ty::Void),
            asy: code.asy(),
        };
        self.arrow_form(code, Some(&want))?;
        let own = self.any_count_of(code, &want)?;
        let sig = self.arrow_fits(code, &own, Types::read_as)?;
        let fills = self.fn_defaults(code, (&sig.params, sig.rest))?;
        let x = self.lift(Lift {
            code,
            me: None,
            sig,
            ret,
            way: self.way_at(code.span()),
            named: None,
            at: code.span(),
            goal: Goal::Value,
            mark: None,
        })?;
        let Ty::Fn(made) = x.ty else {
            unreachable!("an arrow is a function")
        };
        if own.rest == want.rest && own.params.len() == want.params.len() {
            return Ok(x);
        }
        let ret = self.t.fns[made].ret.clone();
        let asked = self.t.fn_index(FnSig { ret, ..want });
        self.adapted(x, &Ty::Fn(asked), Some(&fills))
    }

    pub(crate) fn own_value(&mut self, n: &'s str, at: Span) -> C<Expr> {
        let k = match self.named_target(n) {
            Some(target) => {
                self.settled(target)?;
                let sig = self.target_sig(target);
                self.t.fn_index((*sig).clone())
            }
            None => self.t.fn_index(FnSig {
                params: vec![],
                rest: false,
                ret: Ty::Void,
                asy: false,
            }),
        };
        self.named_value(n, at, k)
    }

    fn named_value(&mut self, n: &'s str, at: Span, k: usize) -> C<Expr> {
        let ft = Rc::clone(&self.t.fns[k]);
        let Some(target) = self.named_target(n) else {
            if self.gfns.contains_key(n) {
                return generic_value(n, at);
            }
            if !self.fns_known && self.fn_from.contains_key(n) {
                return fail(
                    at,
                    "write-types",
                    format!(
                        "a type above asks for the type of this constant before `{n}` is known: write the type of the constant"
                    ),
                );
            }
            if builtin(n) {
                return called_only(n, at);
            }
            return unknown_name(n, at);
        };
        self.settled(target)?;
        let own = self.target_sig(target);
        let fills = self.fills_of(target);
        let want = self.name(&Ty::Fn(k));
        let not = |s: &Self| {
            let hint = s.read_hint();
            let least = s.may_lack(n, (&own, &ft), fills.as_ref());
            format!("`{n}` is not {want}{hint}{least}")
        };
        let shown = format!("`{n}`");
        let to = (Runs::of(target), &shown[..]);
        let sig = self.as_reader(to, &own, &ft.given_to(&own), at, |s| {
            fail(at, "type-mismatch", not(s))
        })?;
        let (host, asy) = (matches!(target, Target::Host(_)), sig.asy);
        let takes_fn = sig.params.iter().any(|p| matches!(p, Ty::Fn(_)));
        let own = self.t.fn_index(FnSig {
            asy: ft.asy,
            ..sig.clone()
        });
        let as_it_is = self.t.read_as(&Ty::Fn(own), &Ty::Fn(k));
        if !as_it_is && !self.goes_through(&sig, &ft, fills.as_ref()) {
            return fail(at, "type-mismatch", not(self));
        }
        if asy != ft.asy {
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
        if host && takes_fn {
            return fail(
                at,
                "function-value-type",
                format!(
                    "`{n}` takes a function, so it is called by name: make a function value that calls it, `(f) => {n}(f)`"
                ),
            );
        }
        let func = self.named_func(n, target, own, at);
        let x = Expr::new(Kind::Closure(func), Ty::Fn(own), at);
        if as_it_is {
            return Ok(x);
        }
        self.passed_through(x, k, fills.as_ref())
    }

    fn named_func(&mut self, n: &str, target: Target, k: usize, span: Span) -> FuncId {
        if let Some(f) = self.named.get(&(target, k)) {
            return *f;
        }
        let sig = Rc::clone(&self.t.fns[k]);
        if let (Target::Host(h), true) = (target, sig.asy) {
            let func = self.asked_as(n, h, k, span);
            self.named.insert((target, k), func);
            self.made.push(Made::Named((target, k)));
            return func;
        }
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
        self.value_of(Code::placed(f, self.t.fns[k].asy), k, None)
    }

    pub(crate) fn value_of(
        &mut self,
        code: Code<'s>,
        k: usize,
        me: Option<&'s BindingIdentifier<'s>>,
    ) -> C<Expr> {
        self.value_for(code, k, me, Goal::Value)
    }

    pub(crate) fn test_value(&mut self, code: Code<'s>, k: usize) -> C<Expr> {
        self.value_for(code, k, None, Goal::Test)
    }

    fn value_for(
        &mut self,
        code: Code<'s>,
        k: usize,
        me: Option<&'s BindingIdentifier<'s>>,
        goal: Goal,
    ) -> C<Expr> {
        let ft = Rc::clone(&self.t.fns[k]);
        self.async_fits(code, k)?;
        self.arrow_form(code, Some(&ft))?;
        let again = self.sharing.recursive.contains(&code.span().start);
        let fits = if again {
            Types::read_as
        } else {
            Types::goes_as
        };
        let own = self.any_count_of(code, &ft)?;
        let sig = self.arrow_fits(code, &own, fits)?;
        let fills = self.fn_defaults(code, (&sig.params, sig.rest))?;
        let x = self.lift(Lift {
            code,
            me: me.and_then(|b| b.symbol_id.get()),
            ret: Some(sig.ret.clone()),
            sig,
            way: self.way_at(code.span()),
            named: None,
            at: code.span(),
            goal,
            mark: None,
        })?;
        self.adapted(x, &Ty::Fn(k), Some(&fills))
    }

    pub(crate) fn async_fits(&self, code: Code<'s>, k: usize) -> C<()> {
        let asy = self.t.fns[k].asy;
        let span = code.span();
        if code.asy() != asy {
            let want = self.name(&Ty::Fn(k));
            if asy {
                return write_async(span, &format!("this place wants {want}"));
            }
            return fail(
                span,
                "async-matches-type",
                format!(
                    "this function is async, but this place wants {want}: drop `async` and `await`, or give the place a type returning `Promise`"
                ),
            );
        }
        Ok(())
    }

    pub(crate) fn arrow_fits(
        &mut self,
        code: Code<'s>,
        want: &FnSig,
        fits: fn(&Types, &Ty, &Ty) -> bool,
    ) -> C<FnSig> {
        let mut own = want.clone();
        let FnSig { rest, ret, .. } = want;
        let ps = if *rest { want.fixed() } else { &want.params };
        let items = &code.params().items;
        if items.len() > ps.len() {
            return fail(
                code.params().span,
                "argument-count",
                format!("this function is given {} argument(s)", ps.len()),
            );
        }
        for ((p, t), own) in items.iter().zip(ps).zip(&mut own.params) {
            let Some(ta) = &p.type_annotation else {
                continue;
            };
            let pt = match p.optional {
                true => self.param_type(p)?,
                false => self.resolve(&ta.type_annotation)?,
            };
            if let Some(read) = self.only_read_as(t, &pt) {
                *own = read;
                continue;
            }
            if !fits(&self.t, t, &pt) {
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
            *own = pt;
        }
        if let (Some(r), Some(list)) = (&code.params().rest, own.params.last_mut())
            && r.type_annotation.is_some()
        {
            *list = self.own_rest(r, list)?;
        }
        let Some(rt) = code.ret() else {
            return Ok(own);
        };
        let got = if code.asy() {
            match self.promise_of(&rt.type_annotation)? {
                Some(t) => t,
                None => return self.needs_promise(rt.type_annotation.span()),
            }
        } else {
            self.resolve(&rt.type_annotation)?
        };
        if !fits(&self.t, &got, ret) {
            return fail(
                rt.span,
                "type-mismatch",
                format!(
                    "this place wants {}, written as {}",
                    self.name(ret),
                    self.name(&got)
                ),
            );
        }
        own.ret = got;
        Ok(own)
    }

    fn lift(&mut self, l: Lift<'s>) -> C<Expr> {
        let Some(sym) = l.me.filter(|_| !self.in_const) else {
            return self.lift_in_place(l);
        };
        let held = l.clone();
        self.note_held(sym, l.clone());
        let x = self.lift_in_place(l)?;
        if held.ret.is_none()
            && let Ty::Fn(k) = x.ty
        {
            let sig = (*self.t.fns[k]).clone();
            self.note_held(sym, held.typed(sig));
        }
        Ok(x)
    }

    pub(crate) fn lift_in_place(&mut self, l: Lift<'s>) -> C<Expr> {
        let at = l.at;
        if self.in_const && l.ret.as_ref().is_some_and(|t| !self.t.open(t)) {
            let func = self.reserve(Rc::new(l.sig.clone()));
            let ty = Ty::Fn(self.t.fn_index(l.sig.clone()));
            self.push_job(func, Work::Value(Box::new(l)));
            return Ok(Expr::new(Kind::Closure(func), ty, at));
        }
        if self.in_const && !self.fns_known {
            return asked_early(at);
        }
        let outer = std::mem::replace(&mut self.in_const, false);
        let made = match l.way {
            Way::Leaves => self.lift_leaving(l),
            _ => self.lift_as(l),
        };
        self.in_const = outer;
        made
    }

    fn lift_leaving(&mut self, l: Lift<'s>) -> C<Expr> {
        let key = (l.code.span().start, l.sig.clone(), l.ret.clone());
        self.leaving.depth += 1;
        let known = self.leaving.changing.iter().find(|(k, _)| *k == key);
        let copies = match known {
            Some((_, at)) => Err(*at),
            None => self.tried_with_copies(&l),
        };
        let made = copies.or_else(|at| {
            self.leaving.changing.push((key, at));
            let made = self.lift_as(Lift {
                way: Way::Changes,
                ..l
            })?;
            if let Kind::Closure(f) = made.kind {
                self.leaving.changes_at.insert(f, at);
            }
            Ok(made)
        });
        self.leaving.depth -= 1;
        if self.leaving.depth == 0 {
            self.leaving.changing.clear();
        }
        made
    }

    fn tried_with_copies(&mut self, l: &Lift<'s>) -> Result<Expr, u32> {
        let mut why = None;
        let told = self.diags.len();
        let made = self.tried(|s| {
            let made = s.lift_as(l.clone());
            let first = match &made {
                Err(Fail::At(e)) => Some(&**e),
                _ => s.diags.get(told),
            };
            why = first.and_then(|e| u32::try_from(e.col).ok()?.checked_sub(1));
            made
        });
        made.ok_or(why.unwrap_or(l.code.span().start))
    }

    fn lift_as(&mut self, l: Lift<'s>) -> C<Expr> {
        let func = self.reserve(Rc::new(l.sig.clone()));
        let at = l.at;
        let made = self.value_code(func, l)?;
        let ty = Ty::Fn(self.t.fn_index((*self.sigs[func]).clone()));
        self.done[func] = Some(made);
        Ok(Expr::new(Kind::Closure(func), ty, at))
    }

    pub(crate) fn value_code(&mut self, func: FuncId, l: Lift<'s>) -> C<Func> {
        let Lift {
            code,
            me,
            sig,
            ret,
            way,
            named,
            at,
            goal,
            mark,
        } = l;
        let mut fr = Frame::new();
        fr.asy = sig.asy;
        if let Some(outer) = self.frames.last() {
            fr.class = outer.class;
            if code.is_arrow() {
                fr.flow = outer.flow.of_constants();
            }
        }
        fr.closure = Some(Closure {
            start: match code {
                Code::Arrow(f, _) | Code::Passed(f, _) => f.span.start,
                Code::Fn(_) => 0,
            },
            bare: matches!(code, Code::Fn(_)),
            way,
            caps: vec![],
            named,
            why: self.sharing.why.get(&at.start).copied(),
        });
        self.frames.push(fr);
        if let Some(id) = mark {
            let outer = self.frames.len() - 1;
            let ty = self.frames[outer - 1].locals[id].ty.clone();
            let x = Expr::new(Kind::Local(id), ty.clone(), at);
            self.captured(outer, ty, Src::Value(x));
            self.stands.insert(func, Stands::Marked);
        }
        let given: Vec<Given<'s>> = sig.params.iter().cloned().map(Given::bare).collect();
        let (params, mut first) = self.bind_given(code.params(), &given);
        if let Some(sym) = me {
            let ty = Ty::Fn(self.t.fn_index(sig.clone()));
            let id = self.captured(self.frames.len() - 1, ty, Src::Me);
            self.f().names.insert(sym, Name::Var(Var::constant(id)));
        }
        let body = self.code_body(code, ret.as_ref(), goal);
        let fr = self.frames.pop().expect("the frame pushed above");
        let caps = fr.closure.map_or(vec![], |c| c.caps);
        let (body, ret, gives) = body?;
        let ret = ret.held_to(gives.known.as_ref());
        let given = first.len();
        first.extend(body);
        let asy = sig.asy;
        let ty = self.t.fn_index(FnSig {
            ret: ret.clone(),
            ..sig
        });
        self.sigs[func] = Rc::clone(&self.t.fns[ty]);
        let made = Func {
            name: "function value".to_owned(),
            span: code.span(),
            shape: Shape::Value {
                ty,
                caps,
                changes: way == Way::Changes,
            },
            locals: fr.locals,
            lams: fr.lams,
            params,
            ret,
            asy,
            body: first,
        };
        if code.passes() {
            self.passes.insert(func);
        }
        Ok(match code.generator() {
            true => self.in_steps(made, given),
            false => made,
        })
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
