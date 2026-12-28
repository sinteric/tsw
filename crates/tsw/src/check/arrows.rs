use std::rc::Rc;

use oxc_ast::ast::{
    ArrowFunctionExpression, BindingIdentifier, Expression, FormalParameters, Statement,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Back, Expr, Kind, Lam, LamBody, LocalId, Stmt, StmtKind, Target};
use crate::leaves::fills_its_own;
use crate::syntax::{builtin, unparen};
use crate::types::{Fields, FnSig, Ro, Ty};

use super::awaits::ALL_OR_EACH;
use super::cond::Test;
use super::elsewhere::unknown_name;
use super::flow::{Fact, Root};
use super::generators::no_function_here;
use super::generic_local::generic_value;
use super::infer::{Body, Code};
use super::lends::{Callee, Runs};
use super::rest::{Args, takes_rest};
use super::statics::called_only;
use super::stmt::NewVar;
use super::targs::{Early, always_throws};
use super::widen::Origin;
use super::{C, Check, Fail, Goal, LocalFn, Name, Returns, Var, fail};

pub(crate) struct Handed {
    pub(crate) back: Back,
    pub(crate) gives: Fact,
    pub(crate) keeps: Option<Fact>,
}

pub(crate) struct Inlined {
    lam: Rc<Lam>,
    gives: Fact,
    keeps: Option<Fact>,
}

struct Answered {
    body: LamBody,
    ret: Ty,
    gives: Fact,
    keeps: Option<Fact>,
}

#[derive(Clone)]
pub(crate) struct Given<'s> {
    pub(crate) fact: Fact,
    pub(crate) from: Option<Origin<'s>>,
}

impl<'s> Given<'s> {
    pub(crate) fn new(fact: Fact, from: Origin<'s>) -> Given<'s> {
        Given {
            fact,
            from: Some(from),
        }
    }

    pub(crate) fn bare(ty: Ty) -> Given<'s> {
        Given {
            fact: Fact::bare(ty),
            from: None,
        }
    }
}

impl<'s> Check<'s> {
    pub(crate) fn arrow_form(&self, code: Code<'s>, want: Option<&FnSig>) -> C<()> {
        self.plain_form(code)?;
        let more = want.filter(|w| w.rest).map(|w| w.fixed().len());
        for (i, p) in code.params().items.iter().enumerate() {
            let left_out = p.optional || p.initializer.is_some();
            if left_out && more.is_none_or(|fixed| i < fixed) {
                return fail(
                    p.span,
                    "plain-parameters",
                    "optional and default parameters are not supported in a function value: pass every argument",
                );
            }
        }
        Ok(())
    }

    pub(crate) fn plain_form(&self, code: Code<'s>) -> C<()> {
        if code.generics().is_some() {
            return fail(
                code.span(),
                "no-generic-arrow",
                "a function used as a value has one type, so it is not generic: give the function a name, `const f = <T,>(x: T): T => ...`, and pass an arrow function that calls it, `(x) => f(x)`",
            );
        }
        code.plain()
    }

    pub(crate) fn bind_given(
        &mut self,
        ps: &'s FormalParameters<'s>,
        given: &[Given<'s>],
    ) -> (Vec<LocalId>, Vec<Stmt>) {
        let named = ps
            .items
            .iter()
            .map(|p| (&p.pattern, p.type_annotation.is_some()));
        let rest = ps.rest.iter().map(|r| (&r.rest.argument, true));
        let named = named.chain(rest).map(Some);
        let mut out = vec![];
        let mut first = vec![];
        for (t, p) in given.iter().zip(named.chain(std::iter::repeat(None))) {
            out.push(match p {
                Some((p, typed)) => self.bind_param(p, typed, t, &mut first),
                None => self.new_local(t.fact.ty.clone()),
            });
        }
        (out, first)
    }

    pub(crate) fn inline(
        &mut self,
        code: Code<'s>,
        given: &[Given<'s>],
        want: Option<Ty>,
        goal: Goal,
    ) -> C<Inlined> {
        let from = self.fr().sets.len();
        let arrow = code.is_arrow();
        let closed = if arrow {
            let flow = self.flow_if_reached();
            flow.closed(&self.fr().lets, code.span().start)
        } else {
            self.fr().flow.clone()
        };
        let fr = self.f();
        let flow = std::mem::replace(&mut fr.flow, closed);
        let loops = std::mem::take(&mut fr.loops);
        let thrown = std::mem::take(&mut fr.thrown);
        let ctor = std::mem::replace(&mut fr.ctor, false);
        let bare = fr.bare;
        fr.bare = bare || !arrow;
        fr.inline += 1;
        let (params, first) = self.bind_given(code.params(), given);
        let on = self.plain_first(code, &params);
        let made = self.inline_body(code, (first, on), want, goal);
        let fr = self.f();
        fr.flow = flow;
        fr.loops = loops;
        fr.thrown = thrown;
        fr.ctor = ctor;
        fr.bare = bare;
        fr.inline -= 1;
        for i in from..self.fr().sets.len() {
            let root = self.fr().sets[i];
            self.forgotten(root);
        }
        let Answered {
            body,
            ret,
            gives,
            keeps,
        } = made?;
        Ok(Inlined {
            lam: Rc::new(Lam { params, ret, body }),
            gives,
            keeps,
        })
    }

    fn inline_body(
        &mut self,
        code: Code<'s>,
        (mut first, on): (Vec<Stmt>, Option<LocalId>),
        want: Option<Ty>,
        goal: Goal,
    ) -> C<Answered> {
        let bare = |body, ret, gives| Answered {
            body,
            ret,
            gives,
            keeps: None,
        };
        let e = match code.body() {
            Body::Block(ss) => {
                let (body, ret, gives) = self.inline_block(code, ss, want, goal)?;
                first.extend(body);
                return Ok(bare(LamBody::Block(first), ret, gives));
            }
            Body::Value(e) => e,
            Body::Passed(..) => unreachable!("an async function is not written in place"),
        };
        if goal == Goal::Nothing {
            first.extend(self.expr_stmt(e)?);
            return Ok(bare(LamBody::Block(first), Ty::Void, Fact::bare(Ty::Void)));
        }
        let mut keeps = None;
        let told = self.told_in(code)?;
        let (x, ret, gives) = match (goal, told) {
            (_, Some(told)) => (self.told_answer(e, &told)?, Ty::Bool, Fact::bare(Ty::Bool)),
            (Goal::Test, None) => {
                let Test { x, yes, no } = self.cond(e)?;
                if code.ret().is_none() && !matches!(x.kind, Kind::Truthy(_)) {
                    keeps = self.keeps_by_test(on, &yes, &no);
                }
                self.f().flow = self.join(yes, no);
                (x, Ty::Bool, Fact::bare(Ty::Bool))
            }
            _ => self.arrow_value(e, want)?,
        };
        let body = if first.is_empty() {
            LamBody::Value(x)
        } else {
            let (kind, span) = (StmtKind::Return(Some(x)), e.span());
            first.push(Stmt { kind, span });
            LamBody::Block(first)
        };
        Ok(Answered {
            body,
            ret,
            gives,
            keeps,
        })
    }

    fn plain_first(&self, code: Code<'s>, params: &[LocalId]) -> Option<LocalId> {
        let first = code.params().items.first()?;
        let b = first.pattern.get_binding_identifier()?;
        params.first().copied().filter(|_| !self.is_set(b))
    }

    fn arrow_value(&mut self, e: &'s Expression<'s>, want: Option<Ty>) -> C<(Expr, Ty, Fact)> {
        let (hint, want) = match want {
            Some(t) if self.t.open(&t) => (Some(t), None),
            want => (None, want),
        };
        if let Some(t) = want {
            let x = self.expr_as(e, &t)?;
            return Ok((x, t.clone(), Fact::bare(t)));
        }
        let x = self.expr(e, hint.as_ref())?;
        if x.ty == Ty::NullLit {
            return fail(
                e.span(),
                "null-with-a-type",
                "this function returns only `null`: give it a return type, `(...): T | null => ...`",
            );
        }
        let ty = x.ty.clone().value();
        let gives = self.exact(&ty, &x).given();
        Ok((self.convert(x, &ty), ty, gives))
    }

    fn inline_block(
        &mut self,
        code: Code<'s>,
        body: &'s [Statement<'s>],
        want: Option<Ty>,
        goal: Goal,
    ) -> C<(Vec<Stmt>, Ty, Fact)> {
        let want = if goal == Goal::Nothing {
            Some(Ty::Void)
        } else {
            want
        };
        let returns = Returns {
            lam: true,
            goal,
            told: self.told_in(code)?,
            ..self.returns(want.as_ref(), code.is_arrow())
        };
        self.body_of(body, returns, code.span())
    }

    fn local_params(&mut self, code: Code<'s>, ft: Option<&FnSig>) -> C<Vec<Ty>> {
        let mut params = vec![];
        for (i, p) in code.params().items.iter().enumerate() {
            params.push(match ft {
                Some(ft) if p.type_annotation.is_none() => ft.params[i].clone(),
                _ => self.param_type(p)?,
            });
        }
        if let Some(r) = &code.params().rest {
            params.push(match ft {
                Some(ft) if r.type_annotation.is_none() => ft.params[params.len()].clone(),
                _ => self.rest_type(r)?,
            });
        }
        if let Some(ft) = ft {
            params.extend(ft.params[params.len()..].iter().cloned());
        }
        Ok(params)
    }

    pub(crate) fn define_local(
        &mut self,
        b: &'s BindingIdentifier<'s>,
        code: Code<'s>,
        typed: Option<usize>,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let sym = b.symbol_id.get().expect("a binding has a symbol");
        self.f().names.insert(sym, Name::Bad);
        if typed.is_none() && code.generics().is_some() {
            return self.define_generic(b, code);
        }
        let again = self.sharing.recursive.contains(&code.span().start);
        let by_type = typed.is_some() && fills_its_own(code.params());
        if again || by_type || code.asy() || code.generator() {
            return self.define_value(b, code, typed, out);
        }
        if let Some(k) = typed {
            self.async_fits(code, k)?;
        }
        let k = self.local_fn(code, typed)?;
        if self.sharing.values.contains(&code.span().start) {
            self.mark_local(k, out);
        }
        let fr = self.f();
        let defaults = Rc::clone(&fr.fns[k].defaults);
        fr.names.insert(sym, Name::Lam(k));
        self.fills.local.insert(sym, defaults);
        Ok(())
    }

    fn mark_local(&mut self, k: usize, out: &mut Vec<Stmt>) {
        let span = self.fr().fns[k].code.span();
        let ty = Ty::Struct(self.inline_struct(Fields::default()), Ro::Mut);
        let id = self.new_local(ty.clone());
        let made = Expr::new(Kind::Object(vec![]), ty, span);
        out.push(Stmt {
            kind: StmtKind::Let(id, made),
            span,
        });
        self.f().fns[k].mark = Some(id);
    }

    pub(crate) fn local_fn(&mut self, code: Code<'s>, typed: Option<usize>) -> C<usize> {
        let ft = match typed {
            Some(k) => {
                let ft = Rc::clone(&self.t.fns[k]);
                self.arrow_form(code, Some(&ft))?;
                let own = self.any_count_of(code, &ft)?;
                self.arrow_fits(code, &own, |_, a, b| a == b)?;
                Some(own)
            }
            None => {
                code.plain()?;
                None
            }
        };
        let params = self.local_params(code, ft.as_ref())?;
        let rest = ft
            .as_ref()
            .map_or(code.params().rest.is_some(), |ft| ft.rest);
        let defaults = self.fn_defaults(code, (&params, rest))?;
        let want = match (code.ret(), &ft) {
            (Some(rt), _) => Some(self.told_type(rt)?),
            (None, Some(ft)) => Some(ft.ret.clone()),
            (None, None) => None,
        };
        let guard = self.guard_of(code, &params)?;
        let from = self.fr().sets.len();
        let fr = self.f();
        let k = fr.fns.len();
        let flow = fr.flow.clone();
        fr.fns.push(LocalFn {
            lam: usize::MAX,
            params: params.clone(),
            defaults,
            ret: Fact::bare(want.clone().unwrap_or(Ty::Void)),
            written_ret: want.is_some(),
            guard,
            code,
            sets: vec![],
            flow,
            mark: None,
        });
        let goal = match want {
            Some(Ty::Void) if code.ret().is_none() => Goal::Nothing,
            _ => Goal::Value,
        };
        let given: Vec<Given<'s>> = params.into_iter().map(Given::bare).collect();
        let Inlined { lam, gives, .. } = self.inline(code, &given, want, goal)?;
        let fr = self.f();
        let sets = fr.sets[from..].to_vec();
        let at = fr.lams.len();
        let def = &mut fr.fns[k];
        def.lam = at;
        def.ret = gives;
        def.sets = sets;
        fr.lams.push(lam);
        Ok(k)
    }

    fn define_value(
        &mut self,
        b: &'s BindingIdentifier<'s>,
        code: Code<'s>,
        typed: Option<usize>,
        out: &mut Vec<Stmt>,
    ) -> C<()> {
        let x = match typed {
            Some(k) => {
                let x = self.value_of(code, k, Some(b))?;
                self.convert(x, &Ty::Fn(k))
            }
            None => self.untyped_value(code, Some(b))?,
        };
        let new = NewVar::constant();
        let ty = x.ty.clone();
        self.let_value(x, &ty, b, &new, b.span, out);
        Ok(())
    }

    fn ready_local(&mut self, k: usize) -> LocalFn<'s> {
        let def = self.fr().fns[k].clone();
        for root in &def.sets {
            self.forgotten(*root);
            self.f().sets.push(*root);
        }
        def
    }

    fn forgotten(&mut self, root: LocalId) {
        self.f().flow.forget_root(root);
        self.changed(Root::Local(root));
    }

    pub(crate) fn call_local(
        &mut self,
        k: usize,
        name: &str,
        args: &Args<'s>,
        early: Early,
        span: Span,
    ) -> C<Expr> {
        let def = &self.fr().fns[k];
        let (params, defaults) = (def.params.clone(), Rc::clone(&def.defaults));
        let shown = format!("`{name}`");
        let to = Callee {
            shown: &shown,
            fills: Some(&defaults),
            ps: &params,
            runs: self.runs_here(k),
            on: None,
        };
        let out = self.arguments(&to, args, early, span)?;
        let def = self.ready_local(k);
        let Fact { ty, known } = def.ret;
        let ty = self.lent_result(&out.gives, ty);
        Ok(Expr::new(Kind::Inline(def.lam, out.values), ty, span).with(known))
    }

    pub(crate) fn back(
        &mut self,
        e: &'s Expression<'s>,
        given: &[Given<'s>],
        want: Option<&Ty>,
        goal: Goal,
        span: Span,
    ) -> C<Handed> {
        if goal != Goal::Nothing
            && let Some(made) = self.by_boolean(e, &given[0].fact)?
        {
            return Ok(made);
        }
        if goal == Goal::Value
            && let Some(made) = self.by_string(e, &given[0].fact)?
        {
            return Ok(made);
        }
        let mut keeps = None;
        let (back, ret) = match unparen(e) {
            Expression::ArrowFunctionExpression(f) => {
                return self.arrow_back(f, given, want, goal);
            }
            Expression::Identifier(id) => match self.no_local_rest(id).and(self.lookup(id))? {
                Some(Name::Bad) => return Err(Fail::Told),
                Some(Name::Gen(_)) => return generic_value(id.name.as_str(), id.span),
                Some(Name::Lam(k)) => {
                    let def = self.ready_local(k);
                    let own = FnSig {
                        params: def.params.clone(),
                        rest: takes_rest(Some(&def.defaults)),
                        ret: def.ret.ty.clone(),
                        asy: false,
                    };
                    let shown = format!("`{}`", id.name);
                    let but = "but gets";
                    let at = (self.runs_here(k), &shown[..]);
                    let read = self.as_reader(at, &own, &holds(given), id.span, |s| {
                        s.passes(&own.params, given, (&shown, but), span)?;
                        Ok(own.clone())
                    })?;
                    self.passes(&read.params, given, (&shown, but), span)?;
                    let lam = Rc::clone(&self.fr().lams[def.lam]);
                    keeps = self.guard_keeps(def.guard.as_ref(), &given[0].fact);
                    let own = (&read.params[..], &read.ret);
                    let back =
                        self.through_types(Back::Inline(lam), own, &gets(given), e.span())?;
                    let known = def.ret.known;
                    (
                        back,
                        Fact {
                            ty: read.ret,
                            known,
                        },
                    )
                }
                Some(Name::Var(v)) => {
                    let x = self.var_value(&v, id.span);
                    if !super::calls::is_fn(&x.ty) {
                        return fail(
                            id.span,
                            "callback-not-a-value",
                            format!("`{}` is a value: pass a function, like `x => ...`", id.name),
                        );
                    }
                    let x = self.held_as_reader(id, x, &holds(given), |s, shown, own| {
                        s.passes(&own.params, given, (shown, "but gets"), span)
                    })?;
                    self.value_back(x, e, given, span)?
                }
                None if self.const_at(&id.name).is_some() => {
                    let x = self.expr(e, None)?;
                    self.value_back(x, e, given, span)?
                }
                None => {
                    let named = self.named_back(id.name.as_str(), id.span, given, span)?;
                    keeps = named.keeps;
                    (named.back, named.gives)
                }
            },
            Expression::FunctionExpression(f) => {
                return no_function_here(f, "write the callback as an arrow function: `x => ...`");
            }
            other => {
                let place = self.t.fn_index(FnSig {
                    params: given.iter().map(|g| g.fact.ty.clone()).collect(),
                    rest: false,
                    ret: want.cloned().unwrap_or(Ty::Open),
                    asy: false,
                });
                let call = matches!(other, Expression::CallExpression(_));
                let x = self.expr(other, call.then_some(&Ty::Fn(place)))?;
                self.value_back(x, e, given, span)?
            }
        };
        if goal == Goal::Nothing {
            self.not_ignored(&ret.ty, span)?;
            return Ok(Handed {
                back,
                gives: Fact::bare(Ty::Void),
                keeps,
            });
        }
        Ok(Handed {
            back,
            gives: ret,
            keeps,
        })
    }

    fn arrow_back(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        given: &[Given<'s>],
        want: Option<&Ty>,
        goal: Goal,
    ) -> C<Handed> {
        let code = Code::Arrow(f, None);
        if f.r#async {
            return no_async_back(f.span);
        }
        if let Some(r) = &f.params.rest {
            let shown = self.text(r.span);
            return match shown.starts_with("...") {
                true => no_rest_back(r.span),
                false => called_only(shown, r.span),
            };
        }
        self.arrow_form(code, None)?;
        let ps = self.given_params(f, given)?;
        let rt = match &f.return_type {
            Some(rt) => Some(self.told_type(rt)?),
            None => want.cloned(),
        };
        let goal = match (&rt, goal) {
            (Some(t), Goal::Test) if *t != Ty::Bool => Goal::Value,
            _ => goal,
        };
        let types: Vec<Ty> = ps.iter().map(|p| p.fact.ty.clone()).collect();
        let guard = self.guard_of(code, &types)?;
        let made = self.inline(code, &ps, rt, goal)?;
        if made.gives.ty == Ty::Never {
            return always_throws(f.span);
        }
        let told = self.guard_keeps(guard.as_ref(), &ps[0].fact);
        let own = (&types[..], &made.gives.ty);
        let back = self.through_types(Back::Inline(made.lam), own, &gets(given), f.span)?;
        Ok(Handed {
            back,
            gives: made.gives,
            keeps: told.or(made.keeps),
        })
    }

    fn value_back(
        &mut self,
        x: Expr,
        e: &'s Expression<'s>,
        given: &[Given<'s>],
        span: Span,
    ) -> C<(Back, Fact)> {
        if !super::calls::is_fn(&x.ty) {
            return fail(
                e.span(),
                "callback-not-a-value",
                "pass a function here: an arrow function like `x => ...`, or the name of one",
            );
        }
        let k = self.callable(&x, unparen(e))?;
        let ft = Rc::clone(&self.t.fns[k]);
        let shown = self.name(&x.ty);
        if ft.rest {
            return self.no_rest_value(self.text(e.span()), e.span());
        }
        if ft.asy {
            return fail(
                span,
                "no-async-callback",
                format!(
                    "this function is {shown}: an array method does not wait for its callback; {ALL_OR_EACH}"
                ),
            );
        }
        self.passes(&ft.params, given, (&shown, "but this method passes"), span)?;
        let back = self.through_types(
            Back::Value(x),
            (&ft.params, &ft.ret),
            &gets(given),
            e.span(),
        )?;
        Ok((back, Fact::bare(ft.ret.clone())))
    }

    fn named_back(&mut self, n: &'s str, at: Span, given: &[Given<'s>], span: Span) -> C<Handed> {
        if self.gfns.contains_key(n) {
            return generic_value(n, at);
        }
        let Some(target) = self.named_target(n) else {
            if builtin(n) {
                return called_only(n, at);
            }
            return unknown_name(n, at);
        };
        let sig = self.target_sig(target);
        if sig.asy {
            return fail(
                at,
                "no-async-callback",
                format!(
                    "`{n}` is async: an array method does not wait for its callback; begin all the calls and wait for them with `await Promise.all(xs.map({n}))`, or go one by one with `for (const x of xs)` and `await {n}(x)` inside"
                ),
            );
        }
        if takes_rest(self.fills_of(target).as_ref()) {
            return self.no_rest_value(n, at);
        }
        let gives = self.result_of(target)?;
        let shown = format!("`{n}`");
        let runs = Runs::of(target);
        let but = "but this method passes";
        let read = self.as_reader((runs, &shown), &sig, &holds(given), at, |s| {
            s.passes(&sig.params, given, (&shown, but), span)?;
            Ok((*sig).clone())
        })?;
        self.passes(&read.params, given, (&shown, but), span)?;
        let own = (&read.params[..], &read.ret);
        let back = self.through_types(Back::Named(target), own, &gets(given), at)?;
        let ty = if read.ret == sig.ret {
            gives.ty
        } else {
            read.ret
        };
        let keeps = match target {
            Target::Func(f) => self.guard_keeps(self.guards.get(&f), &given[0].fact),
            Target::Host(_) => None,
        };
        Ok(Handed {
            back,
            gives: Fact { ty, ..gives },
            keeps,
        })
    }

    fn passes(
        &self,
        params: &[Ty],
        given: &[Given<'s>],
        (shown, but): (&str, &str),
        span: Span,
    ) -> C<()> {
        if params.len() > given.len() {
            return fail(
                span,
                "argument-count",
                format!(
                    "{shown} takes {} argument(s), {but} {}",
                    params.len(),
                    given.len()
                ),
            );
        }
        for (t, p) in given.iter().map(|g| g.fact.clone().held()).zip(params) {
            let t = &t;
            if !self.t.passed_as(t, p) {
                return fail(
                    span,
                    "type-mismatch",
                    format!(
                        "{shown} takes {}, {but} {}{}",
                        self.name(p),
                        self.name(t),
                        self.ro_hint(t, p)
                    ),
                );
            }
        }
        Ok(())
    }

    fn given_params(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        given: &[Given<'s>],
    ) -> C<Vec<Given<'s>>> {
        if f.params.items.len() > given.len() {
            return fail(
                f.params.span,
                "argument-count",
                format!("this callback gets {} argument(s)", given.len()),
            );
        }
        let mut out = given.to_vec();
        for (p, t) in f.params.items.iter().zip(&mut out) {
            let Some(ta) = &p.type_annotation else {
                continue;
            };
            let pt = self.resolve(&ta.type_annotation)?;
            let (from, held) = (t.from.clone(), t.fact.clone().held());
            let fact = &mut t.fact;
            let t = &held;
            if let Some(read) = self.only_read_as(t, &pt) {
                fact.ty = read;
                continue;
            }
            let widened = |s: &mut Self| from.is_some_and(|from| s.widen(&from, t, &pt));
            if !self.t.taken_as(t, &pt) && !widened(self) && !self.t.passed_as(t, &pt) {
                return fail(
                    p.span,
                    "type-mismatch",
                    format!(
                        "this parameter is {}, written as {}{}",
                        self.name(t),
                        self.name(&pt),
                        self.ro_hint(t, &pt)
                    ),
                );
            }
            fact.ty = pt;
        }
        Ok(out)
    }

    fn ro_hint(&self, from: &Ty, to: &Ty) -> String {
        if from.plain() != to.plain() {
            return String::new();
        }
        let why = self.readers.why();
        let why = why.unwrap_or("a readonly value cannot go where it could be changed");
        format!(": {why}; write {}", self.name(from))
    }

    pub(crate) fn bind_var(&mut self, b: &'s BindingIdentifier<'s>, v: Var) {
        let sym = b.symbol_id.get().expect("a binding has a symbol");
        if v.mutable {
            self.f().lets.push((v.id, v.last));
        }
        self.f().names.insert(sym, Name::Var(v));
    }
}

fn holds(given: &[Given<'_>]) -> Vec<Ty> {
    given.iter().map(|g| g.fact.clone().held()).collect()
}

fn gets(given: &[Given<'_>]) -> Vec<Ty> {
    given.iter().map(|g| g.fact.ty.clone()).collect()
}

fn no_async_back<T>(span: Span) -> C<T> {
    fail(
        span,
        "no-async-callback",
        format!("an array method does not wait for its callback: {ALL_OR_EACH}"),
    )
}

fn no_rest_back<T>(span: Span) -> C<T> {
    fail(
        span,
        "rest-parameters",
        "an array method gives its callback the element, its place and the list, so there is no `...rest` here: name each parameter",
    )
}
