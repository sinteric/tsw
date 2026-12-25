use std::rc::Rc;

use oxc_ast::ast::{Argument, CallExpression, Expression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, FuncId, Kind, Lib, Target};
use crate::syntax::unparen;
use crate::types::{FnSig, Num, Ty};

use super::cond::Test;
use super::generic::Early;
use super::{C, Check, Fail, Name, fail};

pub(crate) type Args<'a, 's> = &'a [&'s Expression<'s>];

pub(crate) fn func_of(target: Target) -> Option<FuncId> {
    match target {
        Target::Func(f) => Some(f),
        Target::Host(_) => None,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn plain_args(
        &self,
        list: &'s [Argument<'s>],
        span: Span,
    ) -> C<Vec<&'s Expression<'s>>> {
        match list.iter().map(Argument::as_expression).collect() {
            Some(out) => Ok(out),
            None => fail(span, "known-syntax", "spread arguments are not supported"),
        }
    }

    pub(crate) fn arguments(
        &mut self,
        name: &str,
        func: Option<FuncId>,
        ps: &[Ty],
        args: Args<'_, 's>,
        early: Early,
        span: Span,
    ) -> C<Vec<Expr>> {
        if !self.args_fit(func, args.len(), ps.len()) {
            return takes(span, &format!("`{name}`"), ps.len());
        }
        let mut early = early.into_iter();
        let mut out = vec![];
        for (a, p) in args.iter().zip(ps) {
            out.push(match early.next().flatten() {
                Some(x) if self.t.assignable(&x.ty, p) => self.convert(x, p),
                _ => self.expr_as(a, p)?,
            });
        }
        self.fill_defaults(func, &mut out, ps)?;
        Ok(out)
    }

    pub(crate) fn space_fn(&mut self, e: &'s Expression<'s>) -> C<Option<&'s str>> {
        let Expression::StaticMemberExpression(m) = e else {
            return Ok(None);
        };
        let Expression::Identifier(id) = &m.object else {
            return Ok(None);
        };
        let space = id.name.as_str();
        if !self.spaces.contains(space) || self.lookup(id)?.is_some() {
            return Ok(None);
        }
        Ok(Some(self.qualify(space, m.property.name.as_str())))
    }

    pub(crate) fn target_sig(&self, t: Target) -> Rc<FnSig> {
        match t {
            Target::Func(f) => Rc::clone(&self.sigs[f]),
            Target::Host(h) => {
                let h = &self.hosts[h];
                Rc::new(FnSig {
                    params: h.params.clone(),
                    ret: h.ret.clone(),
                    asy: h.asy,
                })
            }
        }
    }

    pub(crate) fn named_target(&self, name: &str) -> Option<Target> {
        match self.host_fns.get(name) {
            Some(h) => Some(Target::Host(*h)),
            None => self.fns.get(name).map(|f| Target::Func(*f)),
        }
    }

    pub(crate) fn call(&mut self, c: &'s CallExpression<'s>, exp: Option<&Ty>) -> C<Expr> {
        if c.optional {
            return fail(
                c.span,
                "no-optional-chaining",
                "optional call is not supported",
            );
        }
        let args = self.plain_args(&c.arguments, c.span)?;
        let callee = unparen(&c.callee);
        if let Some(name) = self.space_fn(callee)? {
            return self.top_call(c, name, &args, None);
        }
        match callee {
            Expression::StaticMemberExpression(m) => self.method_call(c, m, &args, exp),
            Expression::Identifier(id) => match self.lookup(id)? {
                Some(Name::Bad) => Err(Fail::Told),
                None => self.top_call(c, id.name.as_str(), &args, exp),
                Some(_) if c.type_arguments.is_some() => {
                    no_type_args(c.span, &format!("`{}`", id.name))
                }
                Some(Name::Lam(k)) => self.call_local(k, &args, c.span),
                Some(Name::Var(v)) => {
                    let f = self.var_value(&v, id.span);
                    if !is_fn(&f.ty) {
                        return fail(
                            id.span,
                            "callable-values",
                            format!(
                                "`{n}` here is a value of type {}, not a function: rename it to call the function `{n}`",
                                self.name(&f.ty),
                                n = id.name
                            ),
                        );
                    }
                    let args = self.with_defaults(id, &args);
                    self.call_value(f, callee, &args, c.span)
                }
            },
            _ => {
                let f = self.expr(callee, None)?;
                self.call_value(f, callee, &args, c.span)
            }
        }
    }

    pub(crate) fn callable(&self, f: &Expr, callee: &'s Expression<'s>) -> C<usize> {
        match &f.ty {
            Ty::Fn(k) => Ok(*k),
            t if is_fn(t) => {
                let shown = self.text(callee.span());
                let check = if matches!(callee, Expression::Identifier(_)) {
                    format!("if ({shown} !== null) {{ {shown}(...); }}")
                } else {
                    format!("const f = {shown}; if (f !== null) {{ f(...); }}")
                };
                fail(
                    callee.span(),
                    "index-is-nullable",
                    format!("`{shown}` is {}: check it first, `{check}`", self.name(t)),
                )
            }
            _ => fail(
                callee.span(),
                "callable-values",
                "only a function, or a value of a function type, can be called",
            ),
        }
    }

    fn call_value(
        &mut self,
        f: Expr,
        callee: &'s Expression<'s>,
        args: Args<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let k = self.callable(&f, callee)?;
        let sig = Rc::clone(&self.t.fns[k]);
        if sig.asy {
            return self.unawaited(span, self.text(callee.span()), false);
        }
        if args.len() != sig.params.len() {
            return takes(span, &self.name(&Ty::Fn(k)), sig.params.len());
        }
        let out = self.arguments("", None, &sig.params, args, vec![], span)?;
        let kind = Kind::CallValue(Box::new(f), out);
        Ok(Expr::new(kind, sig.ret.clone(), span))
    }

    fn top_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &'s str,
        args: Args<'_, 's>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let (target, early) = if self.gfns.contains_key(name) {
            self.generic_call(name, c.type_arguments.as_deref(), args, c.span)?
        } else {
            if c.type_arguments.is_some() {
                return no_type_args(c.span, &format!("`{name}`"));
            }
            if let Some(x) = self.builtin_call(c, name, args, exp)? {
                return Ok(x);
            }
            match self.named_target(name) {
                Some(t) => (t, vec![]),
                None => {
                    return fail(c.span, "known-name", format!("unknown function `{name}`"));
                }
            }
        };
        let sig = self.target_sig(target);
        if sig.asy {
            return self.unawaited(c.span, name, false);
        }
        let gives = self.result_of(target)?;
        let out = self.arguments(name, func_of(target), &sig.params, args, early, c.span)?;
        let kind = match target {
            Target::Func(f) => Kind::Call(f, out),
            Target::Host(h) => Kind::Host(h, out),
        };
        Ok(Expr::new(kind, gives.ty, c.span).with(gives.known))
    }

    fn builtin_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: Args<'_, 's>,
        exp: Option<&Ty>,
    ) -> C<Option<Expr>> {
        if let Some(to) = Num::ALL.into_iter().find(|k| k.conv() == name) {
            return self.convert_call(c, to, args).map(Some);
        }
        Ok(Some(match name {
            "idiv" => self.idiv_call(c, args, exp)?,
            "assert" => {
                let [a] = args else {
                    return takes(c.span, "`assert`", 1);
                };
                let Test { x, yes, .. } = self.value_test(a)?;
                let x = self.fit(x, &Ty::Bool, a.span())?;
                self.f().flow = yes;
                Expr::new(Kind::Lib(Lib::Assert, vec![x]), Ty::Void, c.span)
            }
            "drop" => self.drop_call(c, args)?,
            "decimal" | "parseDecimal" | "toDecimal" => self.dec_builtin(c, name, args)?,
            "parseI64" | "parseF64" => self.parse_call(c, name, args)?,
            "parseInt" | "parseFloat" | "Number" => return self.loose_parse(c, name, args),
            "places" => self.places_call(c, args)?,
            _ => return Ok(None),
        }))
    }

    fn drop_call(&mut self, c: &'s CallExpression<'s>, args: Args<'_, 's>) -> C<Expr> {
        let [a] = args else {
            return takes(c.span, "`drop`", 1);
        };
        let x = self.expr(a, None)?;
        self.drop_ok(a)?;
        if !matches!(x.ty, Ty::Res(_)) {
            return fail(
                c.span,
                "drop-resources-only",
                format!("drop takes a resource, got {}", self.name(&x.ty)),
            );
        }
        Ok(Expr::new(Kind::Lib(Lib::Drop, vec![x]), Ty::Void, c.span))
    }

    fn method_call(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        args: Args<'_, 's>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        if matches!(method, "then" | "catch" | "finally") {
            self.promise_method(m)?;
        }
        if c.type_arguments.is_some() {
            return no_type_args(c.span, &format!("`{method}`"));
        }
        if let Expression::Identifier(id) = unparen(&m.object)
            && id.name.as_str() == "Math"
            && self.lookup(id)?.is_none()
        {
            return self.math_call(c, method, m.span, args, exp);
        }
        let on = self.object_of(m)?;
        match on.ty.clone() {
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) if !self.has_method(&on.ty, method) => {
                if self.field(&on.ty, method, m.span).is_err() {
                    return self.no_method(&on.ty, method, m.span);
                }
                let f = self.member_of(on, m)?;
                self.call_value(f, unparen(&c.callee), args, c.span)
            }
            Ty::Struct(..) => self.class_method(c, m, on, args),
            Ty::Num(_) | Ty::Dec if method == "toFixed" => {
                self.fixed_call(&m.object, on, args, c.span)
            }
            Ty::Dec => self.dec_method(on, method, args, c.span),
            Ty::Str | Ty::Lits(_) => {
                let on = self.convert(on, &Ty::Str);
                self.string_method(on, method, args, c.span)
            }
            Ty::Array(..) => self.array_method(on, m, args, exp, c.span),
            Ty::Res(_) => self.res_method(c, m, on, args),
            Ty::Null(_) => self.maybe_null(&on.ty, m.object.span()),
            t => self.no_method(&t, method, m.span),
        }
    }

    pub(crate) fn no_method<T>(&self, ot: &Ty, method: &str, span: Span) -> C<T> {
        fail(
            span,
            "known-method",
            format!("{} has no method `{method}`", self.name(ot)),
        )
    }

    pub(crate) fn method_sig(
        &self,
        m: &'s StaticMemberExpression<'s>,
        ot: &Ty,
    ) -> C<(Target, Rc<FnSig>)> {
        let method = m.property.name.as_str();
        if let Ty::Res(ri) = ot {
            let Some((_, h)) = self.t.resources[*ri].methods.iter().find(|x| x.0 == method) else {
                return self.no_method(ot, method, m.span);
            };
            let mut sig = (*self.target_sig(Target::Host(*h))).clone();
            sig.params.remove(0);
            return Ok((Target::Host(*h), Rc::new(sig)));
        }
        let md = self
            .t
            .class_of(ot)
            .and_then(|ci| self.t.classes[ci].methods.iter().find(|x| x.name == method));
        let Some(md) = md else {
            return self.no_method(ot, method, m.span);
        };
        self.private_ok(ot, method, m.span)?;
        if ot.readonly() {
            return fail(
                m.span,
                "readonly-no-change",
                format!(
                    "{} is readonly, and a method may change it: call methods on a value that is not readonly",
                    self.name(ot)
                ),
            );
        }
        Ok((Target::Func(md.func), Rc::clone(&self.sigs[md.func])))
    }

    fn class_method(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        on: Expr,
        args: Args<'_, 's>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        let (Target::Func(func), sig) = self.method_sig(m, &on.ty)? else {
            unreachable!("a class method is a function of the program")
        };
        if sig.asy {
            let shown = match unparen(&m.object) {
                Expression::Identifier(id) => id.name.as_str(),
                Expression::ThisExpression(_) => "this",
                _ => "x",
            };
            return self.unawaited(c.span, &format!("{shown}.{method}"), true);
        }
        let gives = self.result_of(Target::Func(func))?;
        let rest = self.arguments(method, Some(func), &sig.params, args, vec![], c.span)?;
        let out = std::iter::once(on).chain(rest).collect();
        Ok(Expr::new(Kind::Call(func, out), gives.ty, c.span).with(gives.known))
    }

    fn res_method(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        on: Expr,
        args: Args<'_, 's>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        let (Target::Host(h), sig) = self.method_sig(m, &on.ty)? else {
            unreachable!("a resource method is the host's")
        };
        if sig.asy {
            let shown = format!("{}.{method}", self.name(&on.ty));
            return self.unawaited(c.span, &shown, true);
        }
        let rest = self.arguments(method, None, &sig.params, args, vec![], c.span)?;
        let out = std::iter::once(on).chain(rest).collect();
        Ok(Expr::new(Kind::Host(h, out), sig.ret.clone(), c.span))
    }
}

pub(crate) fn is_fn(t: &Ty) -> bool {
    match t {
        Ty::Null(t) => is_fn(t),
        t => matches!(t, Ty::Fn(_)),
    }
}

pub(crate) fn takes<T>(span: Span, shown: &str, n: usize) -> C<T> {
    fail(
        span,
        "argument-count",
        format!("{shown} takes {n} argument(s)"),
    )
}

pub(crate) fn no_type_args<T>(span: Span, shown: &str) -> C<T> {
    fail(
        span,
        "type-argument-count",
        format!("{shown} takes no type arguments"),
    )
}
