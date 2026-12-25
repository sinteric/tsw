use std::rc::Rc;

use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingIdentifier, BindingPattern, Expression,
    FunctionBody,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Back, Expr, Kind, Lam, LamBody, LocalId, Stmt};
use crate::syntax::unparen;
use crate::types::Ty;

use super::calls::Args;
use super::flow::Fact;
use super::{C, Check, Fail, LocalFn, Name, Returns, Var, fail};

impl<'s> Check<'s> {
    pub(crate) fn arrow_form(&self, f: &'s ArrowFunctionExpression<'s>) -> C<()> {
        if f.type_parameters.is_some() {
            return fail(
                f.span,
                "no-generic-arrow",
                "generic arrow functions are not supported: write a top-level generic function, `function f<T>(x: T): T { ... }`",
            );
        }
        if f.params.rest.is_some() {
            return fail(
                f.span,
                "plain-parameters",
                "rest parameters are not supported",
            );
        }
        for p in &f.params.items {
            if !matches!(p.pattern, BindingPattern::BindingIdentifier(_)) {
                return fail(p.span, "plain-parameters", "destructuring is not supported");
            }
            if p.optional || p.initializer.is_some() {
                return fail(
                    p.span,
                    "plain-parameters",
                    "optional and default parameters are not supported: pass every argument",
                );
            }
        }
        Ok(())
    }

    fn plain_arrow(&self, f: &'s ArrowFunctionExpression<'s>) -> C<()> {
        if f.r#async {
            return fail(
                f.span,
                "no-async-arrow",
                "an async arrow function needs a function type returning `Promise` where it stands, like `const f: (x: i64) => Promise<i64> = async (x) => ...`, or write a top-level `async function`",
            );
        }
        self.arrow_form(f)
    }

    pub(crate) fn bind_given(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        given: &[Fact],
    ) -> Vec<LocalId> {
        let named = f.params.items.iter().map(Some);
        let mut out = vec![];
        for (t, p) in given.iter().zip(named.chain(std::iter::repeat(None))) {
            out.push(match p {
                Some(p) => self.bind_param(p, t),
                None => self.new_local(t.ty.clone()),
            });
        }
        out
    }

    fn inline(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        given: &[Fact],
        want: Option<Ty>,
        each: bool,
    ) -> C<(Rc<Lam>, Fact)> {
        let from = self.fr().sets.len();
        let closed = self.fr().flow.closed(&self.fr().lets, f.span.start);
        let fr = self.f();
        let flow = std::mem::replace(&mut fr.flow, closed);
        let loops = std::mem::take(&mut fr.loops);
        let ctor = std::mem::replace(&mut fr.ctor, false);
        fr.inline += 1;
        let params = self.bind_given(f, given);
        let made = self.inline_body(f, want, each);
        let fr = self.f();
        fr.flow = flow;
        fr.loops = loops;
        fr.ctor = ctor;
        fr.inline -= 1;
        for i in from..fr.sets.len() {
            let root = fr.sets[i];
            fr.flow.forget_root(root);
        }
        let (body, ret, gives) = made?;
        Ok((Rc::new(Lam { params, ret, body }), gives))
    }

    fn inline_body(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        want: Option<Ty>,
        each: bool,
    ) -> C<(LamBody, Ty, Fact)> {
        let e = match &f.body {
            ArrowFunctionBody::FunctionBody(b) => {
                let (body, ret, gives) = self.inline_block(f, b, want, each)?;
                return Ok((LamBody::Block(body), ret, gives));
            }
            e => e
                .as_expression()
                .expect("an arrow body is a block or an expression"),
        };
        if each {
            let body = LamBody::Block(self.expr_stmt(e)?);
            return Ok((body, Ty::Void, Fact::bare(Ty::Void)));
        }
        if let Some(t) = want {
            let body = LamBody::Value(self.expr_as(e, &t)?);
            return Ok((body, t.clone(), Fact::bare(t)));
        }
        let x = self.expr(e, None)?;
        if x.ty == Ty::NullLit {
            return fail(
                e.span(),
                "null-with-a-type",
                "this function returns only `null`: give it a return type, `(...): T | null => ...`",
            );
        }
        let ty = x.ty.clone().value();
        let gives = self.exact(&ty, &x).given();
        Ok((LamBody::Value(self.convert(x, &ty)), ty, gives))
    }

    fn inline_block(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        body: &'s FunctionBody<'s>,
        want: Option<Ty>,
        each: bool,
    ) -> C<(Vec<Stmt>, Ty, Fact)> {
        let told = self.diags.len();
        self.f().returns.push(Returns {
            want: if each { Some(Ty::Void) } else { want },
            gives: None,
            lam: true,
            each,
        });
        let out = self.stmts(&body.statements);
        let r = self.f().returns.pop().expect("the entry pushed above");
        if self.diags.len() > told {
            return Err(Fail::Told);
        }
        let ret = r.want.unwrap_or(Ty::Void);
        if ret != Ty::Void && self.live() {
            return fail(
                f.span,
                "every-path-returns",
                "not every path returns a value",
            );
        }
        let gives = r.gives.map_or_else(|| Fact::bare(ret.clone()), Fact::given);
        Ok((out, ret, gives))
    }

    pub(crate) fn define_local(
        &mut self,
        b: &'s BindingIdentifier<'s>,
        f: &'s ArrowFunctionExpression<'s>,
        mutable: bool,
        typed: Option<usize>,
        span: Span,
    ) -> C<()> {
        let sym = b.symbol_id.get().expect("a binding has a symbol");
        self.f().names.insert(sym, Name::Bad);
        if mutable {
            let name = b.name.as_str();
            return fail(
                span,
                "local-function-const",
                format!(
                    "a `let` that holds a function needs its type, `let {name}: (x: i64) => i64 = ...`; a local function that does not change is a const, `const {name} = (...) => ...`"
                ),
            );
        }
        let ft = typed.map(|k| Rc::clone(&self.t.fns[k]));
        if let Some(ft) = &ft {
            self.arrow_form(f)?;
            self.arrow_fits(f, &ft.params, &ft.ret)?;
        } else {
            self.plain_arrow(f)?;
        }
        let mut params = vec![];
        for (i, p) in f.params.items.iter().enumerate() {
            params.push(match (&p.type_annotation, &ft) {
                (Some(ta), _) => self.resolve(&ta.type_annotation)?,
                (None, Some(ft)) => ft.params[i].clone(),
                (None, None) => {
                    return fail(
                        p.span,
                        "local-function-types",
                        "a local function needs parameter types: `(x: i64) => ...`",
                    );
                }
            });
        }
        if let Some(ft) = &ft {
            params.extend(ft.params[params.len()..].iter().cloned());
        }
        let want = match (&f.return_type, &ft) {
            (Some(rt), _) => Some(self.resolve(&rt.type_annotation)?),
            (None, Some(ft)) => Some(ft.ret.clone()),
            (None, None) => None,
        };
        let from = self.fr().sets.len();
        let fr = self.f();
        let k = fr.fns.len();
        let flow = fr.flow.clone();
        fr.fns.push(LocalFn {
            lam: usize::MAX,
            open: true,
            params: params.clone(),
            ret: Fact::bare(want.clone().unwrap_or(Ty::Void)),
            written_ret: want.is_some(),
            arrow: f,
            sets: vec![],
            flow,
        });
        fr.names.insert(sym, Name::Lam(k));
        let dropped = want == Some(Ty::Void) && f.return_type.is_none();
        let given: Vec<Fact> = params.into_iter().map(Fact::bare).collect();
        let made = self.inline(f, &given, want, dropped);
        let fr = self.f();
        let (lam, gives) = match made {
            Ok(lam) => lam,
            Err(e) => {
                fr.names.insert(sym, Name::Bad);
                return Err(e);
            }
        };
        let sets = fr.sets[from..].to_vec();
        let at = fr.lams.len();
        let def = &mut fr.fns[k];
        def.lam = at;
        def.open = false;
        def.ret = gives;
        def.sets = sets;
        fr.lams.push(lam);
        Ok(())
    }

    fn ready_local(&mut self, k: usize, span: Span) -> C<LocalFn<'s>> {
        let def = self.fr().fns[k].clone();
        if def.open {
            return fail(
                span,
                "no-recursive-local",
                "a local function cannot call itself: make it a top-level function",
            );
        }
        let fr = self.f();
        for root in &def.sets {
            fr.flow.forget_root(*root);
            fr.sets.push(*root);
        }
        Ok(def)
    }

    pub(crate) fn call_local(&mut self, k: usize, args: Args<'_, 's>, span: Span) -> C<Expr> {
        let params = self.fr().fns[k].params.clone();
        if args.len() != params.len() {
            return fail(
                span,
                "argument-count",
                format!("takes {} argument(s)", params.len()),
            );
        }
        let mut out = vec![];
        for (a, t) in args.iter().zip(&params) {
            out.push(self.expr_as(a, t)?);
        }
        let def = self.ready_local(k, span)?;
        let Fact { ty, known } = def.ret;
        Ok(Expr::new(Kind::Inline(def.lam, out), ty, span).with(known))
    }

    pub(crate) fn back(
        &mut self,
        e: &'s Expression<'s>,
        given: &[Fact],
        want: Option<&Ty>,
        each: bool,
        span: Span,
    ) -> C<(Back, Fact)> {
        let (back, ret) = match unparen(e) {
            Expression::ArrowFunctionExpression(f) => {
                self.plain_arrow(f)?;
                let ps = self.given_params(f, given)?;
                let rt = match &f.return_type {
                    Some(rt) => Some(self.resolve(&rt.type_annotation)?),
                    None => want.cloned(),
                };
                let (lam, ret) = self.inline(f, &ps, rt, each)?;
                return Ok((Back::Inline(lam), ret));
            }
            Expression::Identifier(id) => match self.lookup(id)? {
                Some(Name::Bad) => return Err(Fail::Told),
                Some(Name::Lam(k)) => {
                    let def = self.ready_local(k, id.span)?;
                    self.passes(&def.params, given, ("this function", "but gets"), span)?;
                    let lam = Rc::clone(&self.fr().lams[def.lam]);
                    (Back::Inline(lam), def.ret)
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
                    self.value_back(x, e, given, span)?
                }
                None => self.named_back(id.name.as_str(), id.span, given, span)?,
            },
            Expression::FunctionExpression(f) => {
                return fail(
                    f.span,
                    "arrow-functions",
                    "write the callback as an arrow function: `x => ...`",
                );
            }
            other => {
                let x = self.expr(other, None)?;
                self.value_back(x, e, given, span)?
            }
        };
        if each {
            self.not_ignored(&ret.ty, span)?;
            return Ok((back, Fact::bare(Ty::Void)));
        }
        Ok((back, ret))
    }

    fn value_back(
        &self,
        x: Expr,
        e: &'s Expression<'s>,
        given: &[Fact],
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
        if ft.asy {
            return fail(
                span,
                "no-async-callback",
                format!(
                    "this function is {shown}: an array callback runs to the end without waiting; loop with `for (const x of xs)` and await inside"
                ),
            );
        }
        self.passes(&ft.params, given, (&shown, "but this method passes"), span)?;
        Ok((Back::Value(x), Fact::bare(ft.ret.clone())))
    }

    fn named_back(&self, n: &'s str, at: Span, given: &[Fact], span: Span) -> C<(Back, Fact)> {
        if self.gfns.contains_key(n) {
            return fail(
                at,
                "generic-needs-arguments",
                format!("`{n}` is generic: call it inside an arrow function, `(x) => {n}(x)`"),
            );
        }
        let Some(target) = self.named_target(n) else {
            return fail(at, "known-name", format!("unknown `{n}`"));
        };
        let sig = self.target_sig(target);
        if sig.asy {
            return fail(
                at,
                "no-async-callback",
                format!(
                    "`{n}` is async: an array callback runs to the end without waiting; loop with `for (const x of xs)` and write `const v = await {n}(x);` inside"
                ),
            );
        }
        let shown = format!("`{n}`");
        self.passes(&sig.params, given, (&shown, "but this method passes"), span)?;
        Ok((Back::Named(target), Fact::bare(sig.ret.clone())))
    }

    fn passes(
        &self,
        params: &[Ty],
        given: &[Fact],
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
        for (t, p) in given.iter().map(|f| &f.ty).zip(params) {
            if !self.same_value(t, p) {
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

    fn given_params(&mut self, f: &'s ArrowFunctionExpression<'s>, given: &[Fact]) -> C<Vec<Fact>> {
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
            let t = &mut t.ty;
            if !self.same_value(t, &pt) {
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
            *t = pt;
        }
        Ok(out)
    }

    fn same_value(&self, from: &Ty, to: &Ty) -> bool {
        from.plain() == to.plain() && self.t.assignable(from, to)
    }

    fn ro_hint(&self, from: &Ty, to: &Ty) -> String {
        if from.plain() != to.plain() {
            return String::new();
        }
        format!(
            ": a readonly value cannot go where it could be changed; write {}",
            self.name(from)
        )
    }

    pub(crate) fn bind_var(&mut self, b: &'s BindingIdentifier<'s>, v: Var) {
        let sym = b.symbol_id.get().expect("a binding has a symbol");
        if v.mutable {
            self.f().lets.push((v.id, v.last));
        }
        self.f().names.insert(sym, Name::Var(v));
    }
}
