use oxc_ast::ast::{
    ArrowFunctionExpression, AwaitExpression, CallExpression, Expression, StaticMemberExpression,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Target, Wait};
use crate::library::shown;
use crate::syntax::{ident_of, unparen};
use crate::types::Ty;

use super::calls::{is_fn, no_type_args, plain_call};
use super::computed::NO_HOST;
use super::elsewhere::unknown_function;
use super::flow::Fact;
use super::lends::Callee;
use super::rest::Args;
use super::targs::{Around, Early};
use super::together::adds_no_wait;
use super::{C, Check, Fail, Name, fail, fail_fix};

pub(crate) const ALL_OR_EACH: &str = "begin all the calls and wait for them with `await Promise.all(xs.map((x) => load(x)))`, or go one by one with `for (const x of xs)` and `await` inside";
const AWAIT_IN_ASYNC: &str = "await-in-async";
pub(crate) type Waited = (Wait, Fact);

#[derive(Clone, Copy)]
pub(crate) enum WaitedBy<'s> {
    Await(&'s AwaitExpression<'s>),
    All,
    Passed(&'s ArrowFunctionExpression<'s>),
}

pub(crate) fn write_async<T>(span: Span, why: &str) -> C<T> {
    fail_fix(
        span,
        "async-matches-type",
        format!("{why}: write `async` before the function"),
        Some((Span::empty(span.start), "async ".to_owned())),
    )
}

fn no_wait<T>(span: Span) -> C<T> {
    fail(
        span,
        NO_HOST,
        "a constant is worked out while the program compiles, where nothing can be waited for: await this inside an async function",
    )
}

impl<'s> Check<'s> {
    fn can_wait(&self) -> bool {
        self.fr().asy && self.fr().inline == 0
    }

    pub(crate) fn note_slot(&mut self, e: &'s Expression<'s>, alone: bool) {
        if let Expression::CallExpression(c) = e {
            self.slot = Some((c.span, alone));
        }
    }

    pub(crate) fn unawaited<T>(&self, span: Span, shown: &str, method: bool) -> C<T> {
        if self.fr().constant {
            return no_wait(span);
        }
        if !self.can_wait() && self.fr().asy {
            return fail(
                span,
                AWAIT_IN_ASYNC,
                format!(
                    "`{shown}` is async, and this function inside is not: make it `async`; an array method does not wait for its callback, so there {ALL_OR_EACH}"
                ),
            );
        }
        if !self.can_wait() {
            return fail(
                span,
                AWAIT_IN_ASYNC,
                format!(
                    "`{shown}` is async, and only an async function can wait for it: make this function `async` with a `Promise<...>` result, or hand an `async` arrow that awaits it to a host function that takes a function returning `Promise`"
                ),
            );
        }
        let slot = self.slot.filter(|(at, _)| *at == span);
        let rule = match (method, slot) {
            (true, _) => "await-async-methods",
            (false, Some((_, true))) => "no-floating-promise",
            (false, _) => "no-stored-promise",
        };
        let fix = match slot {
            Some(_) => (Span::new(span.start, span.start), "await ".to_owned()),
            None => (span, format!("(await {})", self.text(span))),
        };
        fail_fix(
            span,
            rule,
            format!(
                "`{shown}` is async, and a promise is not stored or passed: wait for it with `await {shown}(...)`"
            ),
            Some(fix),
        )
    }

    pub(crate) fn promise_method(&self, m: &'s StaticMemberExpression<'s>) -> C<()> {
        let Expression::CallExpression(inner) = unparen(&m.object) else {
            return Ok(());
        };
        let Some(name) = ident_of(unparen(&inner.callee)) else {
            return Ok(());
        };
        let asy = self
            .named_target(name)
            .is_some_and(|t| self.target_sig(t).asy);
        if !asy {
            return Ok(());
        }
        if !self.can_wait() {
            return self.unawaited(inner.span, name, false);
        }
        fail(
            m.property.span,
            "no-then",
            format!(
                "a promise has no `.{}`: write `const v = await {name}(...);` and use `v`",
                m.property.name
            ),
        )
    }

    fn await_allowed(&self, a: &'s AwaitExpression<'s>) -> C<()> {
        if self.fr().asy {
            return Ok(());
        }
        if self.fr().constant {
            return no_wait(a.span);
        }
        fail(
            a.span,
            AWAIT_IN_ASYNC,
            "await is only allowed inside an async function: make this function `async` with a `Promise<...>` result",
        )
    }

    pub(crate) fn awaited(&mut self, a: &'s AwaitExpression<'s>) -> C<Expr> {
        self.await_allowed(a)?;
        let c = match unparen(&a.argument) {
            Expression::CallExpression(c) => c,
            Expression::ChainExpression(c) => {
                return fail(
                    c.span,
                    "await-async-only",
                    "a call that is awaited does not go through `?.`: test the value with `if` first, then await the call",
                );
            }
            _ => return direct_call(a.span),
        };
        self.waited_for(WaitedBy::Await(a), c, a.span)
    }

    pub(crate) fn passed_call(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        c: &'s CallExpression<'s>,
    ) -> C<Expr> {
        self.waited_for(WaitedBy::Passed(f), c, c.span)
    }

    fn waited_for(&mut self, by: WaitedBy<'s>, c: &'s CallExpression<'s>, span: Span) -> C<Expr> {
        if let Some(all) = self.all_awaited(c)? {
            return Ok(all);
        }
        let args = Args::of(&c.arguments);
        let (wait, Fact { ty: ret, known }) = self.waited(by, c, &args)?;
        if matches!(by, WaitedBy::Await(_)) {
            self.note_num(span, &ret);
        }
        Ok(Expr::new(Kind::Await(Box::new(wait)), ret, span).with(known))
    }

    pub(crate) fn waited(
        &mut self,
        by: WaitedBy<'s>,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
    ) -> C<Waited> {
        let callee = unparen(&c.callee);
        if let Some(n) = self.space_fn(callee)? {
            return self.wait_named(by, c, n, args);
        }
        match callee {
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                let what = match self.lookup(id)? {
                    None if self.const_at(n).is_some() => {
                        plain_call(c, n)?;
                        let x = self.expr(callee, None)?;
                        if is_fn(&x.ty) {
                            return self.wait_value(x, callee, c, args, vec![]);
                        }
                        format!("value of type {}", self.name(&x.ty))
                    }
                    None => return self.wait_named(by, c, n, args),
                    Some(Name::Bad) => return Err(Fail::Told),
                    Some(Name::Lam(_)) => "local function".to_owned(),
                    Some(Name::Gen(k)) => match self.lifted(k) {
                        Some(key) => return self.wait_named(by, c, key, args),
                        None => {
                            let got = self.wait_generic(k, c, args)?;
                            return got.map_or_else(|| self.not_async(by, c, n), Ok);
                        }
                    },
                    Some(Name::Var(v)) => {
                        let early = self.called_itself(id, c, args, None)?;
                        if early.is_none() {
                            plain_call(c, n)?;
                        }
                        let x = self.var_value(&v, id.span);
                        if is_fn(&x.ty) {
                            return self.wait_value(x, callee, c, args, early.unwrap_or_default());
                        }
                        format!("value of type {}", self.name(&x.ty))
                    }
                };
                fail(
                    callee.span(),
                    "await-async-only",
                    format!(
                        "`{n}` here is a {what}, not an async function: rename it to await the function `{n}`"
                    ),
                )
            }
            Expression::StaticMemberExpression(m) => self.wait_member(by, c, m, args),
            _ => {
                let x = self.expr(callee, None)?;
                if !is_fn(&x.ty) {
                    return direct_call(c.span);
                }
                self.wait_value(x, callee, c, args, vec![])
            }
        }
    }

    fn wait_named(
        &mut self,
        by: WaitedBy<'s>,
        c: &'s CallExpression<'s>,
        n: &'s str,
        args: &Args<'s>,
    ) -> C<Waited> {
        let (target, early) = if self.gfns.contains_key(n) {
            self.generic_call(
                n,
                c.type_arguments.as_deref(),
                args,
                Around::default(),
                c.span,
            )?
        } else {
            if c.type_arguments.is_some() {
                return no_type_args(c.span, &format!("`{n}`"));
            }
            let Some(t) = self.named_target(n) else {
                return unknown_function(n, c.callee.span());
            };
            (t, vec![])
        };
        let sig = self.target_sig(target);
        let n = shown(n);
        if !sig.asy {
            return self.not_async(by, c, n);
        }
        if let Some(f) = self.called_by_type(target, c, args)? {
            return self.wait_value(f, &c.callee, c, args, vec![]);
        }
        let gives = self.result_of(target)?;
        let (shown, fills) = (format!("`{n}`"), self.fills_of(target));
        let to = Callee::value(&shown, fills.as_ref(), &sig.params).of(target);
        let out = self.arguments(&to, args, early, c.span)?;
        let ty = self.lent_result(&out.gives, gives.ty);
        Ok((self.wait_on(target, out.values, args), Fact { ty, ..gives }))
    }

    fn wait_member(
        &mut self,
        by: WaitedBy<'s>,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        args: &Args<'s>,
    ) -> C<Waited> {
        let method = m.property.name.as_str();
        let on = self.object_of(m)?;
        if !self.has_generic(&on.ty, method) {
            plain_call(c, method)?;
        }
        if let Some(k) = self.asked_method(&on.ty, method, m.span) {
            let (func, out, sig) = self.asked_call(c, m, (on, k), args)?;
            if !sig.asy {
                return self.not_async(by, c, method);
            }
            return Ok((Wait::Call(func, out), Fact::bare(sig.ret.clone())));
        }
        if matches!(on.ty, Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..))
            && !self.has_method(&on.ty, method)
            && (self.has_accessor(&on.ty, method) || self.field(&on.ty, method, m.span).is_ok())
        {
            let x = self.member_of(on, m)?;
            if is_fn(&x.ty) {
                return self.wait_value(x, unparen(&c.callee), c, args, vec![]);
            }
            return no_async_method(&self.name(&x.ty), method, m.span);
        }
        if let Ty::Null(..) = on.ty {
            return self.maybe_null(&on.ty, m.object.span());
        }
        if !matches!(on.ty, Ty::Res(_)) && self.t.class_of(&on.ty).is_none() {
            return no_async_method(&self.name(&on.ty), method, m.span);
        }
        let called = self.method_sig((c, m), &on.ty, args, None)?;
        let (target, sig, fills) = (called.target, called.sig, called.fills);
        if !sig.asy {
            return self.not_async(by, c, method);
        }
        let gives = self.result_of(target)?;
        let shown = format!("`{method}`");
        let ps = &sig.params;
        let to = Callee::value(&shown, fills.as_ref(), ps).of(target);
        let to = to.on(&on.ty);
        let rest = self.arguments(&to, args, called.early, c.span)?;
        let ty = self.lent_result(&rest.gives, gives.ty);
        let out = std::iter::once(on).chain(rest.values).collect();
        Ok((self.wait_on(target, out, args), Fact { ty, ..gives }))
    }

    pub(crate) fn wait_value(
        &mut self,
        f: Expr,
        callee: &'s Expression<'s>,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        early: Early,
    ) -> C<Waited> {
        let k = self.callable(&f, callee)?;
        let sig = std::rc::Rc::clone(&self.t.fns[k]);
        let shown = self.name(&Ty::Fn(k));
        if !sig.asy {
            return fail(
                c.span,
                "await-async-only",
                format!(
                    "`{}` is {shown}, not async: call it without `await`",
                    self.text(callee.span())
                ),
            );
        }
        let fills = self.fills_named(callee).or_else(|| sig.fills());
        let ps = &sig.params;
        let shown = self.shown_callee(callee, k);
        let to = Callee {
            shown: &shown,
            fills: fills.as_ref(),
            ps,
            runs: self.runs_named(callee),
            on: None,
        };
        let out = self.arguments(&to, args, early, c.span)?;
        let ret = self.lent_result(&out.gives, sig.ret.clone());
        Ok((Wait::Value(f, out.values), Fact::bare(ret)))
    }

    fn wait_on(&mut self, target: Target, out: Vec<Expr>, args: &Args<'s>) -> Wait {
        match target {
            Target::Func(f) => Wait::Call(f, out),
            Target::Host(h) => {
                self.note_texts(h, args);
                Wait::Host(h, out)
            }
        }
    }

    fn not_async<T>(&self, by: WaitedBy<'s>, c: &'s CallExpression<'s>, name: &str) -> C<T> {
        let a = match by {
            WaitedBy::Await(a) if !adds_no_wait(a) => a,
            WaitedBy::Await(_) | WaitedBy::All => return self.not_begun(c, name),
            WaitedBy::Passed(f) => {
                let wants = "this place wants an async function";
                return write_async(f.span, &format!("{wants}, and `{name}` is not async"));
            }
        };
        fail_fix(
            c.span,
            "await-async-only",
            format!("`{name}` is not async: call it without `await`"),
            Some((Span::new(a.span.start, c.span.start), String::new())),
        )
    }
}

fn direct_call<T>(span: Span) -> C<T> {
    fail(
        span,
        "await-async-only",
        "await takes a direct call of an async function: `await f(...)`",
    )
}

fn no_async_method<T>(on: &str, method: &str, span: Span) -> C<T> {
    fail(
        span,
        "known-method",
        format!("{on} has no async method `{method}`"),
    )
}
