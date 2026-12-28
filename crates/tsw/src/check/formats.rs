use oxc_ast::ast::{CallExpression, Expression, StaticMemberExpression};
use oxc_span::{GetSpan, Span};

use crate::ir::{Bit, Expr, Kind, Target};
use crate::types::{Num, Ty};

use super::calls::{Counted, takes};
use super::numbers::{int_literal, is_negated_literal};
use super::{C, Check, fail};

fn count_of(method: &str) -> (i64, i64, &'static str) {
    match method {
        "toString" | "parseI64" => (2, 36, "a base from 2 to 36"),
        "toPrecision" => (1, 100, "a count of digits from 1 to 100"),
        _ => (0, 100, "a count of digits after the point from 0 to 100"),
    }
}

fn printed(x: Expr, span: Span) -> Expr {
    if x.ty == Ty::Str {
        return x;
    }
    Expr::new(Kind::Template(vec![Bit::Value(x)]), Ty::Str, span)
}

impl<'s> Check<'s> {
    pub(crate) fn plain_text(
        &self,
        on: Expr,
        args: Counted<'_, 's>,
        c: &CallExpression<'s>,
    ) -> C<Expr> {
        if !args.is_empty() {
            return takes(c.span, "`toString`", 0);
        }
        Ok(printed(on, c.span))
    }

    pub(crate) fn number_method(
        &mut self,
        (on, m): (Expr, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: Counted<'_, 's>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        match (method, args) {
            ("toFixed", _) => self.fixed_call(&m.object, on, args, c.span),
            ("toString", []) => Ok(printed(on, c.span)),
            ("toExponential", []) => {
                let on = printed(on, c.span);
                self.number_text("toExponential$short", vec![on], c.span)
            }
            ("toString" | "toExponential" | "toPrecision", [count]) => {
                let count = self.count_given(method, count)?;
                let (name, ty) = match (method, on.ty.num()) {
                    ("toString", Some(Num::U64)) => ("toString$unsigned", Ty::Num(Num::U64)),
                    ("toString", Some(n)) if !n.is_float() => ("toString$whole", Ty::I64),
                    ("toString", _) => ("toString$number", Ty::F64),
                    ("toExponential", _) => ("toExponential$digits", Ty::F64),
                    _ => ("toPrecision", Ty::F64),
                };
                let on = if on.ty != ty && (on.ty == Ty::Num(Num::F32) || ty == Ty::I64) {
                    let span = on.span;
                    Expr::new(Kind::ToNum(Box::new(on)), ty, span)
                } else {
                    self.convert(on, &ty)
                };
                self.number_text(name, vec![on, count], c.span)
            }
            ("toPrecision" | "toString" | "toExponential", _) => {
                takes(c.span, &format!("`{method}`"), 1)
            }
            ("toLocaleString", _) => fail(
                m.span,
                "number-text-without-locale",
                "toLocaleString writes a number by the language settings of the machine it runs on, so two machines can disagree: use `toFixed` for the digits, and put the separators in where you want them",
            ),
            _ => fail(
                m.span,
                "known-method",
                format!(
                    "{} has no method `{method}`; numbers have toExponential, toFixed, toPrecision and toString",
                    self.name(&on.ty)
                ),
            ),
        }
    }

    pub(crate) fn count_given(&mut self, method: &str, count: &'s Expression<'s>) -> C<Expr> {
        let (least, most, what) = count_of(method);
        let written = int_literal(count);
        let fits =
            written.is_none_or(|v| v.fract() == 0.0 && (least as f64..=most as f64).contains(&v));
        if !fits || is_negated_literal(count) {
            return fail(
                count.span(),
                "number-text-count",
                format!("`{method}` takes {what}"),
            );
        }
        self.place_as(count)
    }

    fn number_text(&mut self, name: &str, args: Vec<Expr>, span: Span) -> C<Expr> {
        self.number_part(name, args, Ty::Str, span)
    }

    pub(crate) fn number_part(
        &mut self,
        name: &str,
        args: Vec<Expr>,
        gives: Ty,
        span: Span,
    ) -> C<Expr> {
        self.called_part("Number", name, args, gives, span)
    }

    pub(crate) fn called_part(
        &mut self,
        of: &str,
        name: &str,
        args: Vec<Expr>,
        gives: Ty,
        span: Span,
    ) -> C<Expr> {
        let name = self.library_fn(of, name).expect("the text names it");
        let Target::Func(func) = self.inst_fn(name, vec![], span)? else {
            unreachable!("the library is part of the program")
        };
        Ok(Expr::new(Kind::Call(func, args), gives, span))
    }
}
