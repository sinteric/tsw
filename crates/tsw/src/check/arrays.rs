use std::rc::Rc;

use oxc_ast::ast::{CallExpression, Expression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Back, Bit, Each, EachOp, Expr, Kind, Lam, LamBody, Lib, LocalId};
use crate::syntax::{flexible, unparen};
use crate::types::{Num, Ty};

use super::arrows::{Given, Handed};
use super::calls::{Counted, plain_call};
use super::flow::Fact;
use super::rest::Args;
use super::widen::Origin;
use super::{C, Check, Fail, Goal, fail, fail_fix};

fn each_op(method: &str) -> Option<EachOp> {
    Some(match method {
        "forEach" => EachOp::ForEach,
        "map" => EachOp::Map,
        "filter" => EachOp::Filter,
        "some" => EachOp::Some,
        "every" => EachOp::Every,
        "find" => EachOp::Find,
        "findIndex" => EachOp::FindIndex,
        "reduce" => EachOp::Reduce,
        "sort" => EachOp::Sort,
        "toSorted" => EachOp::ToSorted,
        _ => return None,
    })
}

pub(crate) fn is_array_method(name: &str) -> bool {
    each_op(name).is_some()
}

fn by_library(method: &str, args: &Args<'_>) -> bool {
    match method {
        "push" => args.counted().map_or(true, |a| a.len() != 1),
        "includes" | "indexOf" => args.plain.len() == 2,
        "join" | "slice" | "reverse" | "toReversed" => false,
        _ => each_op(method).is_none(),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn array_method(
        &mut self,
        on: Expr,
        m: &'s StaticMemberExpression<'s>,
        c: &'s CallExpression<'s>,
        all: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        let el = Fact::element(&on.ty).ty;
        if matches!(method, "includes" | "indexOf" | "lastIndexOf") {
            let some = match method {
                "includes" => "some",
                "indexOf" => "findIndex",
                _ => "findLastIndex",
            };
            self.compared_elements(&el, (method, some), m, (all.plain.first().copied(), c.span))?;
        }
        if method == "fill"
            && let Some(value) = all.plain.first()
        {
            self.fills_apart(&el, value, None)?;
        }
        if method == "reduceRight" && all.counted().is_ok_and(|a| a.len() == 1) {
            let name = self.library_fn("Array$reduceRight", "first");
            let name = name.expect("a program that names `reduceRight` holds it");
            return self.library_named(name, (on, m), c, all, exp);
        }
        if let "sort" | "toSorted" = method
            && all.counted().is_ok_and(<[_]>::is_empty)
            && matches!(el, Ty::Str | Ty::Lits(_) | Ty::Forms(_))
        {
            return self.sort_texts((on, m), c, all, exp);
        }
        if method == "flatMap" {
            self.one_or_many(all);
        }
        if method == "flat" && all.counted().is_ok_and(<[_]>::is_empty) {
            self.flat_of_lists(&el, m, c.span)?;
        }
        if by_library(method, all) {
            return self.library_method("Array", (on, m), c, all, exp);
        }
        let typed = match (method, &c.type_arguments) {
            ("map" | "reduce", Some(ta)) if ta.params.len() == 1 => {
                let t = self.resolve(&ta.params[0])?;
                Some(if method == "map" { Ty::arr(t) } else { t })
            }
            _ => {
                plain_call(c, method)?;
                None
            }
        };
        if typed.is_none() && (method == "map" || !self.t.holds_literals(&on.ty)) {
            self.plain_templates(all);
        }
        let exp = typed.as_ref().or(exp);
        let (args, span) = (all.counted()?, c.span);
        match method {
            "push" => self.push(on, &m.object, args, span),
            "join" => self.join_array((on, &m.object), args, span),
            "includes" | "indexOf" => self.array_search(on, method, args, span),
            "slice" => self.array_slice(on, args, span),
            "reverse" | "toReversed" => self.array_reverse(on, m, args, span),
            _ => match each_op(method) {
                Some(EachOp::Reduce) => self.reduce((on, &m.object), args, exp, span),
                Some(op @ (EachOp::Sort | EachOp::ToSorted)) => self.sort(on, m, op, args, span),
                Some(op) => self.each((on, &m.object), (op, method), args, exp, span),
                None => self.no_method(&on.ty, method, m.span),
            },
        }
    }

    fn flat_of_lists(&self, el: &Ty, m: &'s StaticMemberExpression<'s>, span: Span) -> C<()> {
        let one_by_one = match el {
            Ty::Mix(..) => self.t.parts(el).iter().any(|t| matches!(t, Ty::Array(..))),
            t => self.t.tuple(t).is_some(),
        };
        if !one_by_one {
            return Ok(());
        }
        let own = "flatMap((x) => x)";
        fail_fix(
            m.property.span,
            "known-method",
            format!(
                "`flat` takes a list whose elements are all lists, and these are {}: `{own}` puts each element in, or what it holds",
                self.name(el)
            ),
            Some((Span::new(m.property.span.start, span.end), own.to_owned())),
        )
    }

    fn push(
        &mut self,
        on: Expr,
        obj: &'s Expression<'s>,
        args: Counted<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        self.change_ok(obj)?;
        self.writable(obj, &on.ty)?;
        let [a] = args else {
            unreachable!("the library pushes any other count")
        };
        let from = Origin::of(obj).element();
        let x = self.put_code(Some(from), a, &Fact::element(&on.ty))?;
        Ok(Expr::new(Kind::Lib(Lib::Push, vec![on, x]), Ty::I64, span))
    }

    fn join_array(
        &mut self,
        (on, obj): (Expr, &'s Expression<'s>),
        args: Counted<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let on = self.as_texts(on, span)?;
        let el = Fact::element(&on.ty).ty;
        if el != Ty::Str {
            let says = format!(
                "join puts text together, and these elements are {}: say with `map` what each one is as text, then join",
                self.name(&el)
            );
            return match mapped_to(obj) {
                Some(read) if matches!(el, Ty::Null(..)) => {
                    self.fail_marked((span, "join-strings"), &says, read.span())
                }
                _ => fail(span, "join-strings", says),
            };
        }
        let rest = self.counted_args("join", args, &[Ty::Str], 0, span)?;
        let out = std::iter::once(on).chain(rest).collect();
        Ok(Expr::new(Kind::Lib(Lib::JoinArray, out), Ty::Str, span))
    }

    fn as_texts(&mut self, list: Expr, at: Span) -> C<Expr> {
        let el = Fact::element(&list.ty).ty;
        if matches!(el, Ty::Lits(_)) {
            return Ok(self.elements_as(list, &Ty::Str));
        }
        if el == Ty::Str || !self.has_text(&el, at) {
            return Ok(list);
        }
        let (params, one) = self.one_element(&list);
        let span = one.span;
        let text = vec![Bit::Value(self.as_text(one, at)?)];
        let text = Expr::new(Kind::Template(text), Ty::Str, span);
        Ok(mapped(list, params, text, &Ty::Str))
    }

    pub(crate) fn elements_as(&mut self, list: Expr, want: &Ty) -> Expr {
        let el = Fact::element(&list.ty).ty;
        if self.t.stored_alike(&el, want) {
            return list;
        }
        self.each_element(list, want, |s, one| s.convert(one, want))
    }

    pub(crate) fn each_element(
        &mut self,
        list: Expr,
        want: &Ty,
        change: impl FnOnce(&mut Self, Expr) -> Expr,
    ) -> Expr {
        let (params, one) = self.one_element(&list);
        let made = change(self, one);
        mapped(list, params, made, want)
    }

    fn one_element(&mut self, list: &Expr) -> (Vec<LocalId>, Expr) {
        let el = Fact::element(&list.ty).ty;
        let params = vec![self.new_local(el.clone()), self.new_local(Ty::I64)];
        let one = Expr::new(Kind::Local(params[0]), el, list.span);
        (params, one)
    }

    fn array_search(
        &mut self,
        on: Expr,
        method: &str,
        args: Counted<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let [a] = args else {
            return fail(
                span,
                "argument-count",
                format!("{method} takes a value and, if you like, where to start"),
            );
        };
        let el = Fact::element(&on.ty);
        let el = Fact {
            ty: el.ty.to_read(),
            ..el
        };
        let x = self.elem_as(a, &el)?;
        self.not_told(&x)?;
        let (lib, ty) = if method == "includes" {
            (Lib::Includes, Ty::Bool)
        } else {
            (Lib::IndexOf, Ty::I64)
        };
        Ok(Expr::new(Kind::Lib(lib, vec![on, x]), ty, span))
    }

    fn array_slice(&mut self, on: Expr, args: Counted<'_, 's>, span: Span) -> C<Expr> {
        if args.len() > 2 {
            return fail(
                span,
                "argument-count",
                "slice takes at most a start and an end: `xs.slice(1, 3)`",
            );
        }
        let ty = Fact::element(&on.ty).list();
        let mut out = vec![on];
        for a in args {
            out.push(self.place_as(a)?);
        }
        Ok(Expr::new(Kind::Lib(Lib::Slice, out), ty, span))
    }

    fn array_reverse(
        &mut self,
        on: Expr,
        m: &'s StaticMemberExpression<'s>,
        args: Counted<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        if !args.is_empty() {
            return fail(
                span,
                "argument-count",
                format!("{method} takes no arguments"),
            );
        }
        if method == "toReversed" {
            let ty = Fact::element(&on.ty).list();
            return Ok(Expr::new(Kind::Lib(Lib::ToReversed, vec![on]), ty, span));
        }
        self.change_ok(&m.object)?;
        if on.ty.readonly() {
            let text = self.text(m.object.span());
            return fail(
                span,
                "reverse-readonly",
                format!(
                    "reverse changes the array, and `{text}` is {}: `{text}.toReversed()` gives a reversed copy",
                    self.name(&on.ty)
                ),
            );
        }
        let ty = on.ty.clone();
        Ok(Expr::new(Kind::Lib(Lib::Reverse, vec![on]), ty, span))
    }

    fn each(
        &mut self,
        (list, code): (Expr, &'s Expression<'s>),
        (op, method): (EachOp, &str),
        args: Counted<'_, 's>,
        exp: Option<&Ty>,
        span: Span,
    ) -> C<Expr> {
        let [f] = args else {
            return fail(
                span,
                "argument-count",
                format!("{method} takes one function"),
            );
        };
        let el = Fact::element(&list.ty);
        let want = match (op, exp) {
            (EachOp::Map, Some(Ty::Array(t, _, None))) => Some((**t).clone()),
            (EachOp::Map | EachOp::ForEach, _) => None,
            _ => Some(Ty::Bool),
        };
        let goal = match op {
            EachOp::ForEach => Goal::Nothing,
            EachOp::Map => Goal::Value,
            _ => Goal::Test,
        };
        let from = Origin::of(code).element();
        let given = [Given::new(el.clone(), from), Given::bare(Ty::I64)];
        let Handed {
            back,
            gives: got,
            keeps,
        } = self.back(f, &given, want.as_ref(), goal, span)?;
        let kept = keeps.filter(|f| !matches!(f.ty, Ty::NullLit | Ty::Never));
        let told = kept.as_ref().filter(|f| self.is_told(&el.ty, &f.ty));
        let told = told.map(|f| f.ty.clone());
        let el = kept.filter(|_| told.is_none()).unwrap_or(el);
        let mut known = None;
        let ty = match op {
            EachOp::ForEach => Ty::Void,
            EachOp::Map if matches!(got.ty, Ty::Void | Ty::NullLit) => {
                return fail(
                    f.span(),
                    "void-is-not-a-value",
                    format!(
                        "map needs a value for each element, got {}",
                        self.name(&got.ty)
                    ),
                );
            }
            EachOp::Map => got.list(),
            _ if got.ty != Ty::Bool => {
                return fail(
                    f.span(),
                    "type-mismatch",
                    format!(
                        "{method} needs a function that gives boolean, got {}",
                        self.name(&got.ty)
                    ),
                );
            }
            EachOp::Filter => el.list(),
            EachOp::Find => {
                known = el.known;
                el.ty.or_null()
            }
            EachOp::FindIndex => Ty::I64,
            _ => Ty::Bool,
        };
        let each = Each {
            op,
            list,
            back,
            start: None,
        };
        let x = Expr::new(Kind::Each(Box::new(each)), ty, span).with(known);
        match (op, told) {
            (EachOp::Filter | EachOp::Find, Some(t)) => self.kept_lists(x, t),
            _ => Ok(x),
        }
    }

    fn sorts_own(&mut self, list: &Expr, m: &'s StaticMemberExpression<'s>, span: Span) -> C<()> {
        self.change_ok(&m.object)?;
        if !list.ty.readonly() {
            return Ok(());
        }
        let text = self.text(m.object.span());
        fail(
            span,
            "sort-readonly",
            format!(
                "sort changes the array, and `{text}` is {}: `{text}.toSorted(...)` gives a sorted copy",
                self.name(&list.ty)
            ),
        )
    }

    fn sort_texts(
        &mut self,
        (on, m): (Expr, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let family = if m.property.name == "sort" {
            self.sorts_own(&on, m, c.span)?;
            "Array$sort"
        } else {
            "Array$toSorted"
        };
        let name = self.library_fn(family, "texts");
        let name = name.expect("a program that names the method holds it");
        self.library_named(name, (on, m), c, args, exp)
    }

    fn sort(
        &mut self,
        list: Expr,
        m: &'s StaticMemberExpression<'s>,
        op: EachOp,
        args: Counted<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        let [f] = args else {
            return fail(
                span,
                "sort-compares",
                format!(
                    "{method} needs one function that compares two elements, `xs.{method}((a, b) => a - b)`: without one, JavaScript compares them as text, which is right only for a list of strings"
                ),
            );
        };
        let el = Fact::element(&list.ty);
        if op == EachOp::Sort {
            self.sorts_own(&list, m, span)?;
        }
        let one = Given::new(el.clone(), Origin::of(&m.object).element());
        let Handed {
            back, gives: got, ..
        } = self.back(f, &[one.clone(), one], None, Goal::Value, span)?;
        if got.ty.num().is_none() {
            return fail(
                f.span(),
                "sort-returns-number",
                format!(
                    "{method}'s function returns a number, negative when `a` goes first and positive when `b` does, got {}",
                    self.name(&got.ty)
                ),
            );
        }
        let ty = match op {
            EachOp::Sort => list.ty.clone(),
            _ => el.list(),
        };
        let each = Each {
            op,
            list,
            back,
            start: None,
        };
        Ok(Expr::new(Kind::Each(Box::new(each)), ty, span))
    }

    fn reduce(
        &mut self,
        (list, code): (Expr, &'s Expression<'s>),
        args: Counted<'_, 's>,
        exp: Option<&Ty>,
        span: Span,
    ) -> C<Expr> {
        let (f, start) = match *args {
            [f, start] => (f, start),
            [f] => return self.reduce_all((list, code), f, span),
            _ => {
                return fail(
                    span,
                    "argument-count",
                    "reduce takes a function and a start value: `xs.reduce((sum, x) => sum + x, 0)`",
                );
            }
        };
        let exp = match exp {
            Some(Ty::Null(t, _)) if !matches!(unparen(start), Expression::NullLiteral(_)) => {
                Some(&**t)
            }
            e => e,
        };
        let told = match exp {
            None => self.told_total(f, start)?,
            Some(_) => None,
        };
        let exp = exp.or(told.as_ref());
        let el = Given::new(Fact::element(&list.ty), Origin::of(code).element());
        let x = match exp {
            Some(t) => {
                let whole = (*t == Ty::F64).then(|| self.whole_reduce(f, start, &el, span));
                if let Some(Some((back, x))) = whole {
                    return Ok(reduced(list, back, x, span));
                }
                self.expr_as(start, t)?
            }
            None if !flexible(self.src, start) => {
                let x = self.expr(start, None)?;
                let ty = x.ty.clone().value();
                self.convert(x, &ty)
            }
            None => {
                let whole = self.tried(|s| {
                    let x = s.expr_as(start, &Ty::I64)?;
                    s.reduce_from(f, (&x, start), &el, span)
                        .map(|back| (back, x))
                });
                if let Some((back, x)) = whole {
                    return Ok(reduced(list, back, x, span));
                }
                let ty = match el.fact.ty.num() {
                    Some(n) if n != Num::I64 => Ty::Num(n),
                    _ => Ty::F64,
                };
                self.expr_as(start, &ty)?
            }
        };
        let known = match exp {
            Some(Ty::Forms(_)) => exp.and_then(|t| t.clone().opened().1),
            _ => x.known.clone(),
        };
        let x = Expr { known, ..x };
        let known = self.tried(|s| s.reduce_from(f, (&x, start), &el, span));
        let back = match known {
            Some(back) => back,
            None => match self.wider_start(f, (&x, start), &el, span) {
                Some(back) => back,
                None => self.reduce_from(f, (&x, start), &el, span)?,
            },
        };
        Ok(reduced(list, back, x, span))
    }

    fn reduce_all(
        &mut self,
        (list, code): (Expr, &'s Expression<'s>),
        f: &'s Expression<'s>,
        span: Span,
    ) -> C<Expr> {
        let from = Origin::of(code).element();
        let el = Given::new(Fact::element(&list.ty), from.clone());
        let ty = el.fact.clone().held();
        let sum = Given::new(Fact::bare(ty.clone()).opened(), from.clone());
        let given = [sum, el, Given::bare(Ty::I64)];
        let known = self.tried(|s| s.back(f, &given, Some(&ty), Goal::Value, span));
        let own = known.or_else(|| self.tried(|s| s.back(f, &given, None, Goal::Value, span)));
        let made = match own {
            Some(made) => made,
            None => self.back(f, &given, Some(&ty), Goal::Value, span)?,
        };
        if !self.t.stored_alike(&made.gives.ty, &ty) && !self.widen(&from, &ty, &made.gives.ty) {
            return fail(
                span,
                "reduce-start",
                format!(
                    "without a start value the first element is the start, so the function gives {}, and this one gives {}: write a start value after the function",
                    self.name(&ty),
                    self.name(&made.gives.ty)
                ),
            );
        }
        let each = Each {
            op: EachOp::Reduce,
            list,
            back: made.back,
            start: None,
        };
        let (ty, known) = ty.opened();
        Ok(Expr::new(Kind::Each(Box::new(each)), ty, span).with(known))
    }

    fn whole_reduce(
        &mut self,
        f: &'s Expression<'s>,
        start: &'s Expression<'s>,
        el: &Given<'s>,
        span: Span,
    ) -> Option<(Back, Expr)> {
        self.tried(|s| {
            let x = s.expr(start, None)?;
            if x.ty.int().is_none() {
                return Err(Fail::Told);
            }
            let back = s.reduce_from(f, (&x, start), el, span)?;
            Ok((back, x))
        })
    }

    fn reduce_given((x, start): (&Expr, &'s Expression<'s>), el: &Given<'s>) -> [Given<'s>; 3] {
        let sum = Fact::bare(total(x)).opened();
        let sum = Given::new(sum, Origin::of(start));
        [sum, el.clone(), Given::bare(Ty::I64)]
    }

    fn wider_start(
        &mut self,
        f: &'s Expression<'s>,
        (x, start): (&Expr, &'s Expression<'s>),
        el: &Given<'s>,
        span: Span,
    ) -> Option<Back> {
        let given = Self::reduce_given((x, start), el);
        let Handed {
            back, gives: got, ..
        } = self.tried(|s| s.back(f, &given, None, Goal::Value, span))?;
        self.widen(&Origin::of(start), &x.ty, &got.ty)
            .then_some(back)
    }

    fn reduce_from(
        &mut self,
        f: &'s Expression<'s>,
        (x, start): (&Expr, &'s Expression<'s>),
        el: &Given<'s>,
        span: Span,
    ) -> C<Back> {
        let ty = &total(x);
        if matches!(ty, Ty::Void | Ty::NullLit) {
            return fail(x.span, "null-with-a-type", "the start value needs a type");
        }
        let given = Self::reduce_given((x, start), el);
        let Handed {
            back, gives: got, ..
        } = self.back(f, &given, Some(ty), Goal::Value, span)?;
        if !self.t.stored_alike(&got.ty, ty) {
            return fail(
                span,
                "type-mismatch",
                format!("expected {}, got {}", self.name(ty), self.name(&got.ty)),
            );
        }
        Ok(back)
    }
}

fn total(start: &Expr) -> Ty {
    match &start.known {
        Some(k) if k.has_form() => start.ty.clone().held_to(Some(k)),
        _ => start.ty.clone(),
    }
}

fn reduced(list: Expr, back: Back, start: Expr, span: Span) -> Expr {
    let (ty, known) = total(&start).opened();
    let each = Each {
        op: EachOp::Reduce,
        list,
        back,
        start: Some(start),
    };
    Expr::new(Kind::Each(Box::new(each)), ty, span).with(known)
}

fn mapped(list: Expr, params: Vec<LocalId>, made: Expr, ret: &Ty) -> Expr {
    let span = list.span;
    let back = Back::Inline(Rc::new(Lam {
        params,
        ret: ret.clone(),
        body: LamBody::Value(made),
    }));
    let each = Each {
        op: EachOp::Map,
        list,
        back,
        start: None,
    };
    Expr::new(Kind::Each(Box::new(each)), Ty::arr(ret.clone()), span)
}

fn mapped_to<'s>(list: &'s Expression<'s>) -> Option<&'s Expression<'s>> {
    let Expression::CallExpression(c) = unparen(list) else {
        return None;
    };
    let by = c.callee.as_member_expression()?.static_property_name()?;
    match c.arguments.first()?.as_expression().map(unparen)? {
        Expression::ArrowFunctionExpression(f) if by == "map" => f.get_expression(),
        _ => None,
    }
}
