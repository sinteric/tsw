use std::rc::Rc;

use oxc_ast::ast::{CallExpression, Expression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Lib, Target};
use crate::library::{PLAIN, shown};
use crate::syntax::{builtin, unparen};
use crate::types::{FnSig, Num, Ty};

use super::cond::Test;
use super::elsewhere::unknown_function;
use super::generic::GenKind;
use super::lends::Callee;
use super::members::not_null;
use super::regex::{PARSE, PATTERN};
use super::rest::Args;
use super::targs::{Around, Early};
use super::{C, Check, Defaults, Fail, Name, fail, fail_fix, json};

pub(crate) type Counted<'a, 's> = &'a [&'s Expression<'s>];

pub(crate) struct CalledMethod<'s> {
    pub(crate) target: Target,
    pub(crate) sig: Rc<FnSig>,
    pub(crate) fills: Option<Defaults<'s>>,
    pub(crate) early: Early,
}

impl<'s> Check<'s> {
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
                    rest: false,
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
        let args = Args::of(&c.arguments);
        let callee = unparen(&c.callee);
        if let Some(name) = self.space_fn(callee)? {
            self.surely_called(c)?;
            return self.top_call(c, name, &args, exp);
        }
        match callee {
            Expression::StaticMemberExpression(m) => self.method_call(c, m, &args, exp),
            Expression::Identifier(id) => match self.lookup(id)? {
                Some(Name::Bad) => Err(Fail::Told),
                None if self.const_at(&id.name).is_some() => {
                    if c.type_arguments.is_some() {
                        return no_type_args(c.span, &format!("`{}`", id.name));
                    }
                    self.value_called(c, callee, &args)
                }
                None => {
                    self.surely_called(c)?;
                    self.top_call(c, id.name.as_str(), &args, exp)
                }
                Some(Name::Gen(k)) => {
                    self.surely_called(c)?;
                    self.call_generic(k, c, &args, exp)
                }
                Some(Name::Var(v))
                    if let Some(early) = self.called_itself(id, c, &args, exp)? =>
                {
                    let f = self.var_value(&v, id.span);
                    self.call_value(f, callee, &args, early, c.span)
                }
                Some(_) if c.type_arguments.is_some() => {
                    no_type_args(c.span, &format!("`{}`", id.name))
                }
                Some(Name::Lam(k)) => {
                    self.surely_called(c)?;
                    self.call_local(k, &id.name, &args, vec![], c.span)
                }
                Some(Name::Var(v)) => {
                    let f = self.var_value(&v, id.span);
                    if !is_fn(&self.t.bound(&f.ty)) {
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
                    let f = self.called(c, f)?;
                    self.call_value(f, callee, &args, vec![], c.span)
                }
            },
            _ => self.value_called(c, callee, &args),
        }
    }

    fn value_called(
        &mut self,
        c: &'s CallExpression<'s>,
        callee: &'s Expression<'s>,
        args: &Args<'s>,
    ) -> C<Expr> {
        let f = self.expr(callee, None)?;
        let f = self.called(c, f)?;
        self.call_value(f, callee, args, vec![], c.span)
    }

    pub(crate) fn callable(&self, f: &Expr, callee: &'s Expression<'s>) -> C<usize> {
        match &self.t.bound(&f.ty) {
            Ty::Fn(k) => Ok(*k),
            t if is_fn(t) => {
                let shown = self.text(callee.span());
                let test = not_null(t);
                let check = if matches!(callee, Expression::Identifier(_)) {
                    format!("if ({shown} {test}) {{ {shown}(...); }}")
                } else {
                    format!("const f = {shown}; if (f {test}) {{ f(...); }}")
                };
                let msg = format!("`{shown}` is {}: check it first, `{check}`", self.name(t));
                let at = callee.span();
                self.fail_marked((at, "index-is-nullable"), &msg, at)
            }
            _ => fail(
                callee.span(),
                "callable-values",
                "only a function, or a value of a function type, can be called",
            ),
        }
    }

    pub(crate) fn call_value(
        &mut self,
        f: Expr,
        callee: &'s Expression<'s>,
        args: &Args<'s>,
        early: Early,
        span: Span,
    ) -> C<Expr> {
        let k = self.callable(&f, callee)?;
        let sig = Rc::clone(&self.t.fns[k]);
        if sig.asy {
            return self.unawaited(span, self.text(callee.span()), false);
        }
        let shown = self.shown_callee(callee, k);
        let fills = self.fills_named(callee).or_else(|| sig.fills());
        let to = Callee {
            shown: &shown,
            fills: fills.as_ref(),
            ps: &sig.params,
            runs: self.runs_named(callee),
            on: None,
        };
        let out = self.arguments(&to, args, early, span)?;
        let ty = self.lent_result(&out.gives, sig.ret.clone());
        let kind = Kind::CallValue(Box::new(f), out.values);
        Ok(Expr::new(kind, ty, span))
    }

    pub(crate) fn top_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &'s str,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let (target, early) = if self.gfns.contains_key(name) {
            self.generic_call(
                name,
                c.type_arguments.as_deref(),
                args,
                Around { on: None, exp },
                c.span,
            )?
        } else {
            if self.in_library(c.span)
                && let Some(x) = self.library_call(c, name, args.counted()?)?
            {
                return Ok(x);
            }
            let class = self.error_named(name).is_some()
                || self.class_named(name).is_some()
                || matches!(self.gtypes.get(name), Some(g) if matches!(g.kind, GenKind::Class(_)))
                || self.library_type(name).is_some();
            if class {
                return fail_fix(
                    c.span,
                    "known-name",
                    format!("`{name}` is a class: write `new {name}(...)`"),
                    Some((Span::empty(c.span.start), "new ".to_owned())),
                );
            }
            if name == PATTERN && self.free_name(name) {
                return self.made_pattern(&c.arguments, c.span);
            }
            let array = name == "Array" && self.free_name(name);
            if c.type_arguments.is_some() && name != json::PARSE && !array {
                return no_type_args(c.span, &format!("`{name}`"));
            }
            if builtin(name)
                && let Some(x) = self.builtin_call(c, name, args.counted()?, exp)?
            {
                return Ok(x);
            }
            match self.named_target(name) {
                Some(t) => (t, vec![]),
                None => {
                    self.js_bytes_called(c)?;
                    if array {
                        return fail_fix(
                            c.span,
                            "new-array",
                            "a list with places is made with `new`: `new Array(n).fill(value)`",
                            Some((Span::empty(c.span.start), "new ".into())),
                        );
                    }
                    return unknown_function(name, c.span);
                }
            }
        };
        let sig = self.target_sig(target);
        let name = shown(name);
        if let Some(f) = self.called_by_type(target, c, args)? {
            return self.call_value(f, &c.callee, args, vec![], c.span);
        }
        if sig.asy {
            return self.unawaited(c.span, name, false);
        }
        let gives = self.result_of(target)?;
        let (shown, fills) = (format!("`{name}`"), self.fills_of(target));
        let to = Callee::value(&shown, fills.as_ref(), &sig.params).of(target);
        let out = self.arguments(&to, args, early, c.span)?;
        let ty = self.lent_result(&out.gives, gives.ty);
        let kind = match target {
            Target::Func(f) => Kind::Call(f, out.values),
            Target::Host(h) => {
                self.note_texts(h, args);
                Kind::Host(h, out.values)
            }
        };
        Ok(Expr::new(kind, ty, c.span).with(gives.known))
    }

    fn builtin_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: Counted<'_, 's>,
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
            "String" => self.string_call(c, args)?,
            "Boolean" => {
                let [a] = args else {
                    return takes(c.span, "`Boolean`", 1);
                };
                self.tested(a)?
            }
            "decimal" | "parseDecimal" | "toDecimal" => self.dec_builtin(c, name, args)?,
            "parseI64" | "parseF64" => self.parse_call(c, name, args)?,
            "isNaN" | "isFinite" => return self.number_test(c, name, args.len()),
            "parseInt" | "parseFloat" | "Number" => return self.loose_parse(c, name, args),
            "places" => self.places_call(c, args)?,
            PARSE => self.called_by_name(c, name, args, exp)?,
            _ if PLAIN.contains(&name) => self.called_by_name(c, name, args, exp)?,
            json::PARSE => self.parse_json(c, args, exp)?,
            _ => return Ok(None),
        }))
    }

    fn drop_call(&mut self, c: &'s CallExpression<'s>, args: Counted<'_, 's>) -> C<Expr> {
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
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        if matches!(method, "then" | "catch" | "finally") {
            self.promise_method(m)?;
        }
        if let Some(kind) = self.date_class(&m.object)? {
            self.surely_called(c)?;
            plain_call(c, method)?;
            return self.date_static((kind, m), c, args);
        }
        if self.is_old_date(&m.object)? {
            return self.old_date(self.text(c.span), c.span);
        }
        self.js_bytes_method(c, m)?;
        if self.is_temporal(&m.object)? {
            return self.date_kind_called(c, method);
        }
        if self.is_promise(&m.object)? {
            return self.promise_call(c, m);
        }
        if let Some(space) = self.space_of(&m.object)? {
            self.surely_called(c)?;
            if !matches!(space, "Array" | "Map" | "Object") {
                plain_call(c, method)?;
            }
            return self.static_call((space, m), c, args, exp);
        }
        if method == "fill"
            && let Some(x) = self.new_list(&m.object)?
        {
            self.surely_called(c)?;
            plain_call(c, method)?;
            return self.filled_list(c, x, args, exp);
        }
        let on = self.object_of(m)?;
        let on = self.match_texts(on);
        if self.t.tuple(&on.ty).is_some() {
            self.surely_called(c)?;
            let on = self.tuple_method(on, m)?;
            let x = self.array_method(on, m, c, args, exp)?;
            return Ok(self.read_last(x));
        }
        if let Some(own) = self.t.own(&on.ty) {
            self.surely_called(c)?;
            plain_call(c, method)?;
            if own.kind == PATTERN {
                return self.pattern_method((on, m), c, args);
            }
            return match self.dated(&on.ty) {
                Some(kind) => self.date_method(kind, (on, m), c, args),
                None => self.own_method(&own, (on, m), c, args, exp),
            };
        }
        let object = matches!(on.ty, Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..));
        let known =
            self.has_method(&on.ty, method) || self.asked_method(&on.ty, method, m.span).is_some();
        if !object || known {
            self.surely_called(c)?;
        }
        if !matches!(on.ty, Ty::Array(..)) && !self.has_generic(&on.ty, method) {
            plain_call(c, method)?;
        }
        match on.ty.clone() {
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) if !self.has_method(&on.ty, method) => {
                if let Some(k) = self.asked_method(&on.ty, method, m.span) {
                    return self.method_of_type(c, m, (on, k), args);
                }
                if self.record_here(&on.ty, m.span).is_none()
                    && !self.has_accessor(&on.ty, method)
                    && self.field(&on.ty, method, m.span).is_err()
                {
                    return self.no_method(&on.ty, method, m.span);
                }
                let f = self.member_of(on, m)?;
                let f = self.called(c, f)?;
                self.call_value(f, unparen(&c.callee), args, vec![], c.span)
            }
            Ty::Struct(..) => self.class_method((c, m), on, args, exp),
            Ty::Dec if method == "toFixed" => {
                self.fixed_call(&m.object, on, args.counted()?, c.span)
            }
            Ty::Num(_) => self.number_method((on, m), c, args.counted()?),
            Ty::Bool | Ty::Is(_) | Ty::Str | Ty::Lits(_) if method == "toString" => {
                self.plain_text(on, args.counted()?, c)
            }
            Ty::Dec => self.dec_method(on, method, args.counted()?, c.span),
            Ty::Str | Ty::Lits(_) => {
                let on = self.convert(on, &Ty::Str);
                self.string_method((on, m), c, args, exp)
            }
            Ty::Array(..) => {
                self.js_base64(&on, m, c)?;
                self.array_method(on, m, c, args, exp)
            }
            Ty::Res(_) => self.res_method(c, m, on, args),
            Ty::Null(..) => self.maybe_null(&on.ty, m.object.span()),
            Ty::Unknown => self.unknown_member(method, m.span),
            t @ Ty::Mix(..) => self.one_part_first(&t, m.object.span()),
            t => self.no_method(&t, method, m.span),
        }
    }

    pub(crate) fn no_method<T>(&self, ot: &Ty, method: &str, span: Span) -> C<T> {
        self.whole_class(ot)?;
        let untyped = |st: &usize| self.t.type_of_field(*st, method) == Some(&Ty::Void);
        if self.t.members(ot).iter().any(untyped) {
            return Err(Fail::Told);
        }
        fail(
            span,
            "known-method",
            format!(
                "{} has no method `{method}`{}",
                self.name(ot),
                self.on_class(ot, method)
            ),
        )
    }

    pub(crate) fn method_sig(
        &mut self,
        (c, m): (&'s CallExpression<'s>, &'s StaticMemberExpression<'s>),
        ot: &Ty,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<CalledMethod<'s>> {
        let method = m.property.name.as_str();
        if let Ty::Res(ri) = ot {
            let Some((_, h)) = self.t.resources[*ri].methods.iter().find(|x| x.0 == method) else {
                return self.no_method(ot, method, m.span);
            };
            let mut sig = (*self.target_sig(Target::Host(*h))).clone();
            sig.params.remove(0);
            let target = Target::Host(*h);
            let fills = self.fills_of(target).map(|f| f[1..].into());
            return Ok(CalledMethod {
                target,
                sig: Rc::new(sig),
                fills,
                early: vec![],
            });
        }
        let class = self.t.class_of(ot);
        let generic = class.and_then(|ci| Some(self.generic_of(ci, method)?.0));
        if let Some(own) = generic {
            self.private_ok(ot, method, m.span)?;
            let key = self.method_key(own, method);
            let written = c.type_arguments.as_deref();
            let around = Around { on: None, exp };
            let (target, early) = self.generic_call(key, written, args, around, c.span)?;
            return Ok(self.called_method(target, early));
        }
        let md = class.and_then(|ci| self.method_of(ci, method));
        let Some((_, md)) = md else {
            return self.no_method(ot, method, m.span);
        };
        let target = Target::Func(md.func);
        self.private_ok(ot, method, m.span)?;
        Ok(self.called_method(target, vec![]))
    }

    fn called_method(&self, target: Target, early: Early) -> CalledMethod<'s> {
        CalledMethod {
            target,
            sig: self.target_sig(target),
            fills: self.fills_of(target),
            early,
        }
    }

    fn class_method(
        &mut self,
        (c, m): (&'s CallExpression<'s>, &'s StaticMemberExpression<'s>),
        on: Expr,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        let called = self.method_sig((c, m), &on.ty, args, exp)?;
        let (sig, fills) = (called.sig, called.fills);
        let Target::Func(func) = called.target else {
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
        let shown = format!("`{method}`");
        let ps = &sig.params;
        let to = Callee::value(&shown, fills.as_ref(), ps).of(called.target);
        let to = to.on(&on.ty);
        let rest = self.arguments(&to, args, called.early, c.span)?;
        let ty = self.lent_result(&rest.gives, gives.ty);
        let out = std::iter::once(on).chain(rest.values).collect();
        Ok(Expr::new(Kind::Call(func, out), ty, c.span).with(gives.known))
    }

    fn res_method(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        on: Expr,
        args: &Args<'s>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        let called = self.method_sig((c, m), &on.ty, args, None)?;
        let (sig, fills) = (called.sig, called.fills);
        let Target::Host(h) = called.target else {
            unreachable!("a resource method is the host's")
        };
        if sig.asy {
            let shown = format!("{}.{method}", self.name(&on.ty));
            return self.unawaited(c.span, &shown, true);
        }
        let shown = format!("`{method}`");
        let to = Callee::value(&shown, fills.as_ref(), &sig.params);
        let rest = self.arguments(&to, args, vec![], c.span)?;
        let out = std::iter::once(on).chain(rest.values).collect();
        self.note_texts(h, args);
        Ok(Expr::new(Kind::Host(h, out), sig.ret.clone(), c.span))
    }
}

pub(crate) fn is_fn(t: &Ty) -> bool {
    match t {
        Ty::Null(t, _) => is_fn(t),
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

pub(crate) fn plain_call(c: &CallExpression<'_>, method: &str) -> C<()> {
    if c.type_arguments.is_some() {
        return no_type_args(c.span, &format!("`{method}`"));
    }
    Ok(())
}

pub(crate) fn no_type_args<T>(span: Span, shown: &str) -> C<T> {
    fail(
        span,
        "type-argument-count",
        format!("{shown} takes no type arguments"),
    )
}
