use oxc_ast::ast::{AwaitExpression, CallExpression, Expression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Stmt, StmtKind, Target, Wait};
use crate::library::shown;
use crate::syntax::{ident_of, unparen};
use crate::types::Ty;

use super::calls::{is_fn, no_type_args, plain_call};
use super::flow::Fact;
use super::rest::Args;
use super::targs::{Around, Early};
use super::{C, Check, Fail, Name, fail, fail_fix};

const AWAIT_IN_ASYNC: &str = "await-in-async";
const AWAIT_ALONE: &str = "await must be the whole value of a statement: `const x = await f(...)`, `x = await f(...)`, `await f(...);` or `return await f(...);`; put the value in a `const` first, then use it";

pub(crate) type Waited = (Wait, Fact);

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
        if !self.can_wait() {
            return fail(
                span,
                AWAIT_IN_ASYNC,
                format!(
                    "`{shown}` is async, and only an async function can wait for it: make this function `async` with a `Promise<...>` result, or hand an `async` arrow that awaits it to a host function that takes a function returning `Promise`"
                ),
            );
        }
        let Some((_, alone)) = self.slot.filter(|(at, _)| *at == span) else {
            return fail(
                span,
                if method {
                    "await-async-methods"
                } else {
                    "no-stored-promise"
                },
                format!(
                    "`{shown}` is async, and a promise cannot be stored or passed: write `const v = await {shown}(...);` as its own statement, then use `v`"
                ),
            );
        };
        let rule = match (method, alone) {
            (true, _) => "await-async-methods",
            (false, true) => "no-floating-promise",
            (false, false) => "no-stored-promise",
        };
        fail_fix(
            span,
            rule,
            format!("`{shown}` is async: wait for it with `await {shown}(...)`"),
            Some((Span::new(span.start, span.start), "await ".to_owned())),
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
                "a promise has no `.{}`: write `const v = await {name}(...);` as its own statement, then use `v`",
                m.property.name
            ),
        )
    }

    pub(crate) fn await_inside(&self, a: &'s AwaitExpression<'s>) -> C<Expr> {
        self.await_allowed(a)?;
        fail(a.span, "await-alone", AWAIT_ALONE)
    }

    fn await_allowed(&self, a: &'s AwaitExpression<'s>) -> C<()> {
        if self.fr().asy {
            return Ok(());
        }
        fail(
            a.span,
            AWAIT_IN_ASYNC,
            "await is only allowed inside an async function: make this function `async` with a `Promise<...>` result",
        )
    }

    pub(crate) fn no_await_here(&self, e: &Expression<'_>) -> C<()> {
        let a = match unparen(e) {
            Expression::AwaitExpression(a) => a,
            Expression::AssignmentExpression(x) => match &x.right {
                Expression::AwaitExpression(a) => a,
                _ => return Ok(()),
            },
            _ => return Ok(()),
        };
        fail(a.span, "await-alone", AWAIT_ALONE)
    }

    pub(crate) fn await_into(
        &mut self,
        a: &'s AwaitExpression<'s>,
        out: &mut Vec<Stmt>,
    ) -> C<Expr> {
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
        let args = Args::of(&c.arguments);
        let (wait, Fact { ty: ret, known }) = self.waited(a, c, &args)?;
        self.note_num(a.span, &ret);
        let id = (ret != Ty::Void).then(|| self.new_local(ret.clone()));
        out.push(Stmt {
            kind: StmtKind::Wait(id, wait),
            span: a.span,
        });
        let kind = id.map_or(Kind::Null, Kind::Local);
        Ok(Expr::new(kind, ret, a.span).with(known))
    }

    fn waited(
        &mut self,
        a: &'s AwaitExpression<'s>,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
    ) -> C<Waited> {
        let callee = unparen(&c.callee);
        if let Some(n) = self.space_fn(callee)? {
            return self.wait_named(a, c, n, args);
        }
        match callee {
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                let what = match self.lookup(id)? {
                    None => return self.wait_named(a, c, n, args),
                    Some(Name::Bad) => return Err(Fail::Told),
                    Some(Name::Lam(_)) => "local function".to_owned(),
                    Some(Name::Gen(k)) => match self.lifted(k) {
                        Some(key) => return self.wait_named(a, c, key, args),
                        None => {
                            let got = self.wait_generic(k, c, args)?;
                            return got.map_or_else(|| not_async(a, c, n), Ok);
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
            Expression::StaticMemberExpression(m) => self.wait_member(a, c, m, args),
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
        a: &'s AwaitExpression<'s>,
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
                return fail(
                    c.callee.span(),
                    "known-name",
                    format!("unknown function `{n}`"),
                );
            };
            (t, vec![])
        };
        let sig = self.target_sig(target);
        let n = shown(n);
        if !sig.asy {
            return not_async(a, c, n);
        }
        let gives = self.result_of(target)?;
        let (shown, fills) = (format!("`{n}`"), self.fills_of(target));
        let out = self.arguments(&shown, fills.as_ref(), &sig.params, args, early, c.span)?;
        Ok((wait_on(target, out), gives))
    }

    fn wait_member(
        &mut self,
        a: &'s AwaitExpression<'s>,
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
                return not_async(a, c, method);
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
            return not_async(a, c, method);
        }
        let gives = self.result_of(target)?;
        let shown = format!("`{method}`");
        let ps = &sig.params;
        let rest = self.arguments(&shown, fills.as_ref(), ps, args, called.early, c.span)?;
        let out = std::iter::once(on).chain(rest).collect();
        Ok((wait_on(target, out), gives))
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
        let fills = self.fills_named(callee);
        let ps = &sig.params;
        let out = self.arguments(&shown, fills.as_ref(), ps, args, early, c.span)?;
        Ok((Wait::Value(f, out), Fact::bare(sig.ret.clone())))
    }
}

fn wait_on(target: Target, args: Vec<Expr>) -> Wait {
    match target {
        Target::Func(f) => Wait::Call(f, args),
        Target::Host(h) => Wait::Host(h, args),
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

fn not_async<T>(a: &AwaitExpression<'_>, c: &CallExpression<'_>, name: &str) -> C<T> {
    fail_fix(
        c.span,
        "await-async-only",
        format!("`{name}` is not async: call it without `await`"),
        Some((Span::new(a.span.start, c.span.start), String::new())),
    )
}
