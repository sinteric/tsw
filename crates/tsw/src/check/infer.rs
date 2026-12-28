use std::rc::Rc;

use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, CallExpression, Expression, FormalParameters,
    Function, ReturnStatement, Statement, TSType, TSTypeAnnotation, TSTypeParameterDeclaration,
};
use oxc_span::{GetSpan, Span};

use crate::CompileError;
use crate::ir::{Expr, FuncId, Kind, Shape, Stmt, StmtKind, Target, Wait};
use crate::syntax::unparen;
use crate::types::{FnSig, Ty};

use super::decl::Work;
use super::flow::Fact;
use super::rigid::holds;
use super::together::adds_no_wait;
use super::{C, Check, Fail, Goal, Returns, fail};

#[derive(Clone, Copy)]
pub(crate) enum Code<'s> {
    Fn(&'s Function<'s>),
    Arrow(&'s ArrowFunctionExpression<'s>, Option<&'s TSType<'s>>),
    Passed(&'s ArrowFunctionExpression<'s>, &'s CallExpression<'s>),
}

pub(crate) enum Body<'s> {
    Passed(&'s ArrowFunctionExpression<'s>, &'s CallExpression<'s>),
    Block(&'s [Statement<'s>]),
    Value(&'s Expression<'s>),
}

impl<'s> Code<'s> {
    pub(crate) fn placed(f: &'s ArrowFunctionExpression<'s>, asy: bool) -> Code<'s> {
        match f.body.as_expression().map(unparen) {
            Some(Expression::CallExpression(c)) if asy && !f.r#async => Code::Passed(f, c),
            _ => Code::Arrow(f, None),
        }
    }

    pub(crate) fn is_arrow(self) -> bool {
        matches!(self, Code::Arrow(..) | Code::Passed(..))
    }

    pub(crate) fn params(self) -> &'s FormalParameters<'s> {
        match self {
            Code::Fn(f) => &f.params,
            Code::Arrow(f, _) | Code::Passed(f, _) => &f.params,
        }
    }

    pub(crate) fn ret(self) -> Option<&'s TSTypeAnnotation<'s>> {
        match self {
            Code::Fn(f) => f.return_type.as_deref(),
            Code::Arrow(f, _) | Code::Passed(f, _) => f.return_type.as_deref(),
        }
    }

    pub(crate) fn generics(self) -> Option<&'s TSTypeParameterDeclaration<'s>> {
        match self {
            Code::Fn(f) => f.type_parameters.as_deref(),
            Code::Arrow(f, _) | Code::Passed(f, _) => f.type_parameters.as_deref(),
        }
    }

    pub(crate) fn asy(self) -> bool {
        match self {
            Code::Fn(f) => f.r#async,
            Code::Arrow(f, _) => f.r#async,
            Code::Passed(..) => true,
        }
    }

    pub(crate) fn passes(self) -> bool {
        let f = match self {
            Code::Arrow(f, _) => f,
            Code::Passed(..) => return true,
            Code::Fn(_) => return false,
        };
        matches!(f.body.as_expression(), Some(Expression::AwaitExpression(a)) if adds_no_wait(a))
    }

    pub(crate) fn generator(self) -> bool {
        matches!(self, Code::Fn(f) if f.generator)
    }

    pub(crate) fn span(self) -> Span {
        match self {
            Code::Fn(f) => f.span,
            Code::Arrow(f, _) | Code::Passed(f, _) => f.span,
        }
    }

    pub(crate) fn named_at(self) -> Span {
        match self {
            Code::Fn(f) => f.id.as_ref().map_or(f.params.span, |id| id.span),
            Code::Arrow(f, _) | Code::Passed(f, _) => f.params.span,
        }
    }

    pub(crate) fn body(self) -> Body<'s> {
        let b = match self {
            Code::Passed(f, c) => return Body::Passed(f, c),
            Code::Fn(f) => return Body::Block(f.body.as_ref().map_or(&[], |b| &b.statements)),
            Code::Arrow(f, _) => &f.body,
        };
        match b {
            ArrowFunctionBody::FunctionBody(b) => Body::Block(&b.statements),
            e => Body::Value(
                e.as_expression()
                    .expect("an arrow body is a block or an expression"),
            ),
        }
    }

    pub(crate) fn gives_nothing(self) -> bool {
        match self.body() {
            Body::Block(ss) => {
                let throws = self.is_arrow() && ss.iter().any(throws);
                !throws && !self.generator() && !ss.iter().any(returns_value)
            }
            Body::Value(_) | Body::Passed(..) => false,
        }
    }

    pub(crate) fn plain(self) -> C<()> {
        let Code::Fn(f) = self else {
            return Ok(());
        };
        if f.generator && f.r#async {
            return fail(
                f.span,
                "no-async-generator",
                "an `async function*` is not supported: give a list, `Promise<T[]>`, or let the caller ask for one part after another, `await load(page)`",
            );
        }
        if let Some(t) = &f.this_param {
            return fail(
                t.span,
                "plain-parameters",
                "`this` parameters are not supported",
            );
        }
        Ok(())
    }
}

fn returns_value(s: &Statement<'_>) -> bool {
    match s {
        Statement::ReturnStatement(r) => r.argument.is_some(),
        Statement::BlockStatement(b) => b.body.iter().any(returns_value),
        Statement::IfStatement(i) => {
            returns_value(&i.consequent) || i.alternate.as_ref().is_some_and(returns_value)
        }
        Statement::WhileStatement(w) => returns_value(&w.body),
        Statement::DoWhileStatement(w) => returns_value(&w.body),
        Statement::LabeledStatement(l) => returns_value(&l.body),
        Statement::ForStatement(f) => returns_value(&f.body),
        Statement::ForOfStatement(f) => returns_value(&f.body),
        Statement::SwitchStatement(s) => s
            .cases
            .iter()
            .any(|c| c.consequent.iter().any(returns_value)),
        Statement::TryStatement(t) => {
            let parts = [Some(&t.block), t.handler.as_ref().map(|h| &h.body)];
            let parts = parts.into_iter().chain([t.finalizer.as_ref()]).flatten();
            parts.flat_map(|b| &b.body).any(returns_value)
        }
        _ => false,
    }
}

fn throws(s: &Statement<'_>) -> bool {
    match s {
        Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(b) => b.body.iter().any(throws),
        Statement::IfStatement(i) => i.alternate.as_ref().is_some_and(throws),
        _ => false,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn settled(&mut self, t: Target) -> C<()> {
        let Target::Func(f) = t else {
            return Ok(());
        };
        if self.open.contains_key(&f) {
            self.needs.push(f);
            return Err(Fail::Told);
        }
        if self.t.unknown.contains(&f) {
            return Err(Fail::Told);
        }
        Ok(())
    }

    pub(crate) fn result_of(&mut self, t: Target) -> C<Fact> {
        self.settled(t)?;
        if let Target::Func(f) = t
            && let Some(gives) = self.gives.get(&f)
        {
            return Ok(gives.clone());
        }
        Ok(Fact::bare(self.target_sig(t).ret.clone()))
    }

    pub(crate) fn run_jobs(&mut self) {
        let mut at = 0;
        loop {
            while at < self.jobs.len() {
                self.run_with_needs(at);
                at += 1;
            }
            if !self.write_late() {
                break;
            }
        }
    }

    pub(crate) fn run_with_needs(&mut self, first: usize) {
        let mut stack = vec![(first, false)];
        while let Some((at, begun)) = stack.last_mut() {
            let at = *at;
            if self.jobs[at].ran {
                stack.pop();
                continue;
            }
            *begun = true;
            let (told, numbers, made) = (self.diags.len(), self.numbers.len(), self.done.len());
            let failed = self.failed;
            let func = self.jobs[at].func;
            if !self.tops.consts_known {
                self.constants_of_job(at);
            }
            self.t.asked();
            let done = self.run_job(at);
            let mut needs = std::mem::take(&mut self.needs);
            needs.extend(self.t.asked());
            needs.retain(|f| self.open.contains_key(f));
            let widened =
                needs.is_empty() && self.keep_widened(!self.jobs[at].gcx.subst.is_empty());
            self.widened.clear();
            if needs.is_empty() && !widened {
                if self.readers.has(func) {
                    self.numbers.truncate(numbers);
                    self.drop_values(made);
                    let passed = done.is_some() && self.failed == failed;
                    let over = self.reader_done(at, passed, told);
                    stack.truncate(stack.len() - usize::from(over));
                    continue;
                }
                self.jobs[at].ran = true;
                stack.pop();
                self.finish(func, done);
                continue;
            }
            self.forget_told(at, told);
            self.numbers.truncate(numbers);
            self.drop_values(made);
            for f in needs {
                let Some(&job) = self.open.get(&f) else {
                    continue;
                };
                if stack.contains(&(job, true)) {
                    self.goes_round(f);
                    continue;
                }
                stack.retain(|(waits, _)| *waits != job);
                stack.push((job, false));
            }
        }
    }

    pub(crate) fn forget_told(&mut self, job: usize, before: usize) {
        match self.jobs[job].code_span() {
            Some(own) => self.forget_within(own, before),
            None => self.diags.truncate(before),
        }
    }

    pub(crate) fn forget_within(&mut self, own: Span, before: usize) {
        let elsewhere = |e: &CompileError| !holds(own, e);
        let kept: Vec<CompileError> = self.diags.drain(before..).filter(elsewhere).collect();
        self.diags.extend(kept);
    }

    pub(crate) fn keep_widened(&mut self, generic: bool) -> bool {
        let mut here = false;
        for s in std::mem::take(&mut self.widened) {
            let constant = self.consts.iter().flatten();
            let constant = constant
                .map(|c| c.init.span())
                .chain(self.field_values.values().map(|v| v.span()))
                .any(|c| c.contains_inclusive(s));
            self.again |= constant || generic;
            here |= !constant;
            self.wide.insert(s);
        }
        here
    }

    pub(crate) fn drop_values(&mut self, from: usize) {
        for f in &mut self.done[from..] {
            if f.as_ref()
                .is_some_and(|f| matches!(f.shape, Shape::Value { .. } | Shape::Steps(_)))
            {
                *f = None;
            }
        }
    }

    pub(crate) fn needs_result<T>(name: &str, span: Span) -> C<T> {
        fail(
            span,
            "write-types",
            format!(
                "what `{name}` returns depends on a call of `{name}` itself: write its return type"
            ),
        )
    }

    fn goes_round(&mut self, f: FuncId) {
        if self.readers.has(f) {
            return self.assume_reads(f);
        }
        let job = self.open.remove(&f).expect("only an open function waits");
        let (name, span) = self.jobs[job].named();
        let inside = self.jobs[job].gcx.clone();
        let r = self.in_gen(inside, |s| match s.jobs[job].work {
            Work::Fields { class, c } => s.no_field_type(class, c),
            Work::Field { p, .. } => s.type_goes_round(p),
            _ => Self::needs_result(&name, span),
        });
        self.t.untyped.retain(|_, own| *own != f);
        self.t.untyped_arrows.retain(|_, own| *own != f);
        self.told(r);
        self.t.unknown.insert(f);
    }

    fn finish(&mut self, func: FuncId, done: Option<(crate::ir::Func, Fact)>) {
        let open = self.open.remove(&func).is_some();
        self.t.untyped.retain(|_, own| *own != func);
        self.t.untyped_arrows.retain(|_, own| *own != func);
        let Some((done, gives)) = done else {
            if open {
                self.t.unknown.insert(func);
            }
            return;
        };
        if open {
            let sig = FnSig {
                ret: done.ret.clone(),
                ..(*self.sigs[func]).clone()
            };
            if let Some((class, at)) = self.open_methods.remove(&func) {
                let sig = self.t.fn_index(sig.clone());
                Rc::make_mut(&mut self.t.classes[class]).methods[at].sig = Some(sig);
            }
            self.sigs[func] = Rc::new(sig);
            if gives != Fact::bare(done.ret.clone()) {
                self.gives.insert(func, gives);
            }
        }
        self.done[func] = Some(done);
    }

    pub(crate) fn code_body(
        &mut self,
        code: Code<'s>,
        want: Option<&Ty>,
        goal: Goal,
    ) -> C<(Vec<Stmt>, Ty, Fact)> {
        match code.body() {
            Body::Block(ss) => {
                if code.generator() {
                    return self.steps_body(code, ss, want);
                }
                let returns = Returns {
                    goal,
                    told: self.told_in(code)?,
                    ..self.returns(want, code.is_arrow())
                };
                self.body_of(ss, returns, code.span())
            }
            Body::Value(e) if let Some(told) = self.told_in(code)? => {
                let kind = StmtKind::Return(Some(self.told_answer(e, &told)?));
                let span = e.span();
                Ok((vec![Stmt { kind, span }], Ty::Bool, Fact::bare(Ty::Bool)))
            }
            Body::Value(e) if goal == Goal::Test => {
                let kind = StmtKind::Return(Some(self.tested(e)?));
                let span = e.span();
                Ok((vec![Stmt { kind, span }], Ty::Bool, Fact::bare(Ty::Bool)))
            }
            Body::Value(e) => self.expr_body(e, want),
            Body::Passed(f, c) => {
                let x = self.passed_call(f, c)?;
                let x = match want {
                    Some(t) if !self.t.open(t) => self.fit(x, t, c.span)?,
                    _ => x,
                };
                self.value_body(x, want, c.span)
            }
        }
    }

    fn expr_body(&mut self, e: &'s Expression<'s>, want: Option<&Ty>) -> C<(Vec<Stmt>, Ty, Fact)> {
        if want == Some(&Ty::Void) {
            let out = self.expr_stmt(e)?;
            return Ok((out, Ty::Void, Fact::bare(Ty::Void)));
        }
        let x = self.initial(e, want)?;
        self.value_body(x, want, e.span())
    }

    fn value_body(&self, x: Expr, want: Option<&Ty>, span: Span) -> C<(Vec<Stmt>, Ty, Fact)> {
        let mut out = vec![];
        if x.ty == Ty::Void {
            out.push(Stmt {
                kind: StmtKind::Expr(x),
                span,
            });
            return Ok((out, Ty::Void, Fact::bare(Ty::Void)));
        }
        if x.ty == Ty::NullLit {
            return only_null(span);
        }
        let (ty, gives) = match want {
            Some(t) if !self.t.open(t) => (t.clone(), Fact::bare(t.clone())),
            _ => {
                let ty = x.ty.clone().value();
                let gives = self.exact(&ty, &x).given();
                (ty, gives)
            }
        };
        out.push(Stmt {
            kind: StmtKind::Return(Some(self.convert(x, &ty))),
            span,
        });
        Ok((out, ty, gives))
    }

    pub(crate) fn body_of(
        &mut self,
        ss: &'s [Statement<'s>],
        returns: Returns<'s>,
        span: Span,
    ) -> C<(Vec<Stmt>, Ty, Fact)> {
        let failed = self.failed;
        self.f().returns.push(returns);
        let mut body = self.stmts(ss);
        let r = self.f().returns.pop().expect("the entry pushed above");
        if self.failed > failed || !self.needs.is_empty() {
            return Err(Fail::Told);
        }
        if r.steps && r.want.is_some() {
            return Ok((body, Ty::Void, Fact::bare(Ty::Void)));
        }
        if let Some(ret) = r.want {
            self.every_path(&ret, span)?;
            return Ok((body, ret.clone(), Fact::bare(ret)));
        }
        let ends = r.arrow && !self.live();
        if r.steps && r.found.is_none() {
            return fail(
                span,
                "write-types",
                "nothing says what this generator gives: write its type, `function* f(): Generator<T>`",
            );
        }
        let ret = r.found.unwrap_or(if ends { Ty::Never } else { Ty::Void });
        if ret == Ty::NullLit {
            return only_null(span);
        }
        if no_element(&ret) {
            return fail(
                span,
                "typed-empty-array",
                if r.steps {
                    "this generator gives only `[]`: write its type, `Generator<T[]>`"
                } else {
                    "this function returns only `[]`: give it a return type, `(...): T[]`"
                },
            );
        }
        if !r.steps {
            self.every_path(&ret, span)?;
        }
        self.fit_returns(&mut body, &ret)?;
        let gives = r.gives.map_or_else(|| Fact::bare(ret.clone()), Fact::given);
        Ok((body, ret, gives))
    }

    fn every_path(&self, ret: &Ty, span: Span) -> C<()> {
        if *ret != Ty::Void && self.live() {
            let msg = if *ret == Ty::Never {
                "a function that returns `never` does not reach its end: end each path with `throw`, or with a call that returns `never`"
            } else {
                "not every path returns a value"
            };
            return fail(span, "every-path-returns", msg);
        }
        Ok(())
    }

    fn fit_returns(&self, ss: &mut [Stmt], ret: &Ty) -> C<()> {
        for s in ss {
            match &mut s.kind {
                StmtKind::Return(Some(x)) | StmtKind::Wait(_, Wait::Yield(x)) => {
                    let span = x.span;
                    let mut got = std::mem::replace(x, Expr::new(Kind::Null, Ty::NullLit, span));
                    if no_element(&got.ty) {
                        got.ty = match ret {
                            Ty::Null(t, _) => (**t).clone(),
                            t => t.clone(),
                        };
                    }
                    *x = self.fit(got, ret, span)?;
                }
                StmtKind::If(_, a, b) => {
                    self.fit_returns(a, ret)?;
                    self.fit_returns(b, ret)?;
                }
                StmtKind::Loop(l) => self.fit_returns(&mut l.body, ret)?,
                StmtKind::Each(e) => self.fit_returns(&mut e.body, ret)?,
                StmtKind::Switch(sw) => {
                    for a in &mut sw.arms {
                        self.fit_returns(&mut a.body, ret)?;
                    }
                    if let Some(rest) = &mut sw.rest {
                        self.fit_returns(rest, ret)?;
                    }
                }
                StmtKind::Block(b) | StmtKind::Part(_, b) => self.fit_returns(b, ret)?,
                StmtKind::Catch(c) => {
                    self.fit_returns(&mut c.body, ret)?;
                    self.fit_returns(&mut c.handler, ret)?;
                }
                StmtKind::Finally(f) => {
                    self.fit_returns(&mut f.body, ret)?;
                    self.fit_returns(&mut f.last, ret)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(crate) fn found_return(
        &mut self,
        r: &'s ReturnStatement<'s>,
        found: Option<Ty>,
    ) -> C<Option<Expr>> {
        let Some(a) = &r.argument else {
            return match found {
                None | Some(Ty::Void) => {
                    self.found(Ty::Void, None);
                    Ok(None)
                }
                Some(_) => fail(r.span, "every-path-returns", "missing return value"),
            };
        };
        self.found_value(a, found).map(Some)
    }

    pub(crate) fn found_value(&mut self, a: &'s Expression<'s>, found: Option<Ty>) -> C<Expr> {
        if found == Some(Ty::Void) {
            return fail(
                a.span(),
                "every-path-returns",
                "an earlier `return;` gives no value, and this one does",
            );
        }
        let hint = found.as_ref().filter(|t| !no_element(t));
        let x = match (hint, unparen(a)) {
            (None | Some(Ty::NullLit), Expression::ArrayExpression(l)) if l.elements.is_empty() => {
                let ty = Fact::bare(Ty::Never).list();
                Expr::new(Kind::Array(vec![]), ty, a.span())
            }
            (Some(t), _) => {
                self.note_slot(a, false);
                let before = self.returning().from.clone();
                self.arm_with(a, t, &before)?
            }
            _ => {
                let hint = self.returning().hint.clone();
                self.initial(a, hint.as_ref())?
            }
        };
        let from = self.written_at(a);
        self.returning().from.extend(from);
        if self.holds_nothing(&x.ty) {
            return fail(a.span(), "void-is-not-a-value", "void value");
        }
        let was_empty = found.as_ref().is_some_and(no_element);
        let ty = match found {
            None if x.ty == Ty::NullLit => Ty::NullLit,
            None => x.ty.clone().value(),
            Some(t) if no_element(&t) || no_element(&x.ty) => one_list(t, &x.ty),
            Some(t) => self.meet(&Expr::new(Kind::Null, t, x.span), &x)?,
        };
        let fact = if was_empty || no_element(&x.ty) {
            Fact::bare(ty.clone())
        } else {
            self.exact(&ty, &x)
        };
        self.found(ty, Some(fact));
        Ok(x)
    }

    fn found(&mut self, ty: Ty, fact: Option<Fact>) {
        let all = self.returning().gives.take();
        let gives = match (all, fact) {
            (Some(a), Some(b)) => {
                let met = self.wider_ty(&a.ty, &b.ty).unwrap_or_else(|| ty.clone());
                Some(Fact {
                    ty: met,
                    ..self.both(a, &b)
                })
            }
            (a, b) => a.or(b),
        };
        let entry = self.returning();
        entry.found = Some(ty);
        entry.gives = gives;
    }

    fn returning(&mut self) -> &mut Returns<'s> {
        let all = self.f().returns.last_mut();
        all.expect("a body is being checked")
    }
}

pub(crate) fn no_element(t: &Ty) -> bool {
    match t {
        Ty::Null(t, _) => no_element(t),
        Ty::Array(el, ..) => **el == Ty::Never,
        _ => false,
    }
}

fn one_list(a: Ty, b: &Ty) -> Ty {
    let (one, other) = (a.nil(), b.nil());
    let t = if no_element(&a) && *b != Ty::NullLit {
        b.clone().value()
    } else {
        a
    };
    t.or(one).or(other)
}

fn only_null<T>(span: Span) -> C<T> {
    fail(
        span,
        "null-with-a-type",
        "this function returns only `null`: give it a return type, `(...): T | null`",
    )
}
