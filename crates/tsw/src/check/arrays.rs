use std::rc::Rc;

use oxc_ast::ast::{Expression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Back, Each, EachOp, Expr, Kind, Lam, LamBody, Lib};
use crate::syntax::{flexible, unparen};
use crate::types::{Num, Ty};

use super::calls::Args;
use super::flow::Fact;
use super::{C, Check, fail};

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

impl<'s> Check<'s> {
    pub(crate) fn array_method(
        &mut self,
        on: Expr,
        m: &'s StaticMemberExpression<'s>,
        args: Args<'_, 's>,
        exp: Option<&Ty>,
        span: Span,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        match method {
            "push" => self.push(on, &m.object, args, span),
            "join" => self.join_array(on, args, span),
            "includes" | "indexOf" => self.array_search(on, m, args, span),
            "slice" => self.array_slice(on, args, span),
            "reverse" | "toReversed" => self.array_reverse(on, m, args, span),
            _ => match each_op(method) {
                Some(EachOp::Reduce) => self.reduce(on, args, exp, span),
                Some(op @ (EachOp::Sort | EachOp::ToSorted)) => self.sort(on, m, op, args, span),
                Some(op) => self.each(on, op, method, args, exp, span),
                None => self.no_method(&on.ty, method, m.span),
            },
        }
    }

    fn push(
        &mut self,
        on: Expr,
        obj: &'s Expression<'s>,
        args: Args<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        self.change_ok(obj)?;
        self.writable(obj, &on.ty)?;
        let [a] = args else {
            return fail(span, "argument-count", "push takes one value");
        };
        let x = self.elem_as(a, &Fact::element(&on.ty))?;
        Ok(Expr::new(Kind::Lib(Lib::Push, vec![on, x]), Ty::Void, span))
    }

    fn join_array(&mut self, on: Expr, args: Args<'_, 's>, span: Span) -> C<Expr> {
        let on = self.as_texts(on);
        let el = Fact::element(&on.ty).ty;
        if el != Ty::Str {
            return fail(
                span,
                "join-strings",
                format!(
                    "join puts strings together, and these elements are {}: make them text first with `map`, turning each into a template string, then join",
                    self.name(&el)
                ),
            );
        }
        let rest = self.counted_args("join", args, &[Ty::Str], 0, span)?;
        let out = std::iter::once(on).chain(rest).collect();
        Ok(Expr::new(Kind::Lib(Lib::JoinArray, out), Ty::Str, span))
    }

    fn as_texts(&mut self, list: Expr) -> Expr {
        match Fact::element(&list.ty).ty {
            Ty::Lits(_) => self.elements_as(list, &Ty::Str),
            _ => list,
        }
    }

    pub(crate) fn elements_as(&mut self, list: Expr, want: &Ty) -> Expr {
        let el = Fact::element(&list.ty).ty;
        if self.t.stored_alike(&el, want) {
            return list;
        }
        let span = list.span;
        let params = vec![self.new_local(el.clone()), self.new_local(Ty::I64)];
        let one = Expr::new(Kind::Local(params[0]), el, span);
        let back = Back::Inline(Rc::new(Lam {
            params,
            ret: want.clone(),
            body: LamBody::Value(self.convert(one, want)),
        }));
        let each = Each {
            op: EachOp::Map,
            list,
            back,
            start: None,
        };
        Expr::new(Kind::Each(Box::new(each)), Ty::arr(want.clone()), span)
    }

    fn array_search(
        &mut self,
        on: Expr,
        m: &'s StaticMemberExpression<'s>,
        args: Args<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        let [a] = args else {
            return fail(
                span,
                "argument-count",
                format!(
                    "{method} takes one value: `xs.{method}(x)`; to start further on, use `xs.slice(i).{method}(x)`"
                ),
            );
        };
        let whole = Fact::element(&on.ty);
        let el = whole.ty.clone();
        let includes = method == "includes";
        if !matches!(el, Ty::Num(_) | Ty::Bool | Ty::Str | Ty::Lits(_)) {
            return fail(
                span,
                "search-compares-values",
                format!(
                    "{method} compares numbers, strings, booleans and string unions, not {}: say what matches, `{}.{}(x => ...)`",
                    self.name(&el),
                    self.text(m.object.span()),
                    if includes { "some" } else { "findIndex" }
                ),
            );
        }
        let x = self.elem_as(a, &whole)?;
        let (lib, ty) = if includes {
            (Lib::Includes, Ty::Bool)
        } else {
            (Lib::IndexOf, Ty::I64)
        };
        Ok(Expr::new(Kind::Lib(lib, vec![on, x]), ty, span))
    }

    fn array_slice(&mut self, on: Expr, args: Args<'_, 's>, span: Span) -> C<Expr> {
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
            out.push(self.expr_as(a, &Ty::I64)?);
        }
        Ok(Expr::new(Kind::Lib(Lib::Slice, out), ty, span))
    }

    fn array_reverse(
        &mut self,
        on: Expr,
        m: &'s StaticMemberExpression<'s>,
        args: Args<'_, 's>,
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
        list: Expr,
        op: EachOp,
        method: &str,
        args: Args<'_, 's>,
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
        let given = [el.clone(), Fact::bare(Ty::I64)];
        let (back, got) = self.back(f, &given, want.as_ref(), op == EachOp::ForEach, span)?;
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
        Ok(Expr::new(Kind::Each(Box::new(each)), ty, span).with(known))
    }

    fn sort(
        &mut self,
        list: Expr,
        m: &'s StaticMemberExpression<'s>,
        op: EachOp,
        args: Args<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        let [f] = args else {
            return fail(
                span,
                "sort-compares",
                format!(
                    "{method} needs one function that compares two elements, `xs.{method}((a, b) => a - b)`: without one, JavaScript compares them as text"
                ),
            );
        };
        let el = Fact::element(&list.ty);
        if op == EachOp::Sort {
            self.change_ok(&m.object)?;
            if list.ty.readonly() {
                let text = self.text(m.object.span());
                return fail(
                    span,
                    "sort-readonly",
                    format!(
                        "sort changes the array, and `{text}` is {}: `{text}.toSorted(...)` gives a sorted copy",
                        self.name(&list.ty)
                    ),
                );
            }
        }
        let (back, got) = self.back(f, &[el.clone(), el.clone()], None, false, span)?;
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

    fn reduce(&mut self, list: Expr, args: Args<'_, 's>, exp: Option<&Ty>, span: Span) -> C<Expr> {
        let [f, start] = *args else {
            return fail(
                span,
                "reduce-start",
                "reduce takes a function and a start value: `xs.reduce((sum, x) => sum + x, 0)`",
            );
        };
        let exp = match exp {
            Some(Ty::Null(t)) if !matches!(unparen(start), Expression::NullLiteral(_)) => {
                Some(&**t)
            }
            e => e,
        };
        let el = Fact::element(&list.ty);
        let start = match exp {
            Some(t) => self.expr_as(start, t)?,
            None if !flexible(self.src, start) => {
                let x = self.expr(start, None)?;
                let ty = x.ty.clone().value();
                self.convert(x, &ty)
            }
            None => {
                let whole = self.tried(|s| {
                    let x = s.expr_as(start, &Ty::I64)?;
                    s.reduce_from(f, x, &el, span)
                });
                if let Some((back, start)) = whole {
                    return Ok(reduced(list, back, start, span));
                }
                let ty = match &el.ty {
                    Ty::Num(n) if *n != Num::I64 => el.ty.clone(),
                    _ => Ty::F64,
                };
                self.expr_as(start, &ty)?
            }
        };
        let (back, start) = self.reduce_from(f, start, &el, span)?;
        Ok(reduced(list, back, start, span))
    }

    fn reduce_from(
        &mut self,
        f: &'s Expression<'s>,
        start: Expr,
        el: &Fact,
        span: Span,
    ) -> C<(Back, Expr)> {
        let ty = &start.ty;
        if matches!(ty, Ty::Void | Ty::NullLit) {
            return fail(
                start.span,
                "null-with-a-type",
                "the start value needs a type",
            );
        }
        let given = [Fact::bare(ty.clone()), el.clone(), Fact::bare(Ty::I64)];
        let (back, got) = self.back(f, &given, Some(ty), false, span)?;
        if !self.t.assignable(&got.ty, ty) {
            return fail(
                span,
                "type-mismatch",
                format!("expected {}, got {}", self.name(ty), self.name(&got.ty)),
            );
        }
        Ok((back, start))
    }
}

fn reduced(list: Expr, back: Back, start: Expr, span: Span) -> Expr {
    let ty = start.ty.clone();
    let each = Each {
        op: EachOp::Reduce,
        list,
        back,
        start: Some(start),
    };
    Expr::new(Kind::Each(Box::new(each)), ty, span)
}
