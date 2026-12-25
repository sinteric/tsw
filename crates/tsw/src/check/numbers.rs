use oxc_ast::ast::{CallExpression, Expression, UnaryOperator};
use oxc_span::{GetSpan, Span};

use crate::decops::MAX_SCALE;
use crate::ir::{DecOp, Expr, Kind, Lib, MathOp};
use crate::syntax::{flexible, float_lit, unparen};
use crate::types::{Num, Ty};

use super::calls::{Args, takes};
use super::{C, Check, fail, fail_fix};

fn int_literal(e: &Expression) -> Option<f64> {
    match unparen(e) {
        Expression::NumericLiteral(n) => Some(n.value),
        _ => None,
    }
}

fn is_negated_literal(e: &Expression) -> bool {
    matches!(
        unparen(e),
        Expression::UnaryExpression(u)
            if u.operator == UnaryOperator::UnaryNegation && int_literal(&u.argument).is_some()
    )
}

impl<'s> Check<'s> {
    pub(crate) fn parse_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: Args<'_, 's>,
    ) -> C<Expr> {
        let base_ok = name == "parseInt" && args.len() == 2 && int_literal(args[1]) == Some(10.0);
        if args.len() != 1 && !base_ok {
            let msg = if name == "parseInt" && args.len() == 2 {
                "`parseInt` reads base-10 text only: write `parseInt(s)` or `parseInt(s, 10)`"
            } else {
                "`parseInt`, `parseFloat` and `Number` take one string"
            };
            return fail(c.span, "parse-reads-text", msg);
        }
        let x = self.expr(args[0], None)?;
        if x.ty != Ty::Str && !matches!(x.ty, Ty::Lits(_)) {
            let hint = match x.ty {
                Ty::Num(_) => {
                    "a number needs no reading; to change its type use a conversion like `toF64(n)` or `toI64(x)`"
                }
                _ => "turn the value into text first",
            };
            return fail(
                args[0].span(),
                "parse-reads-text",
                format!(
                    "`{name}` reads a number from a string, not from {}: {hint}",
                    self.name(&x.ty)
                ),
            );
        }
        let x = self.convert(x, &Ty::Str);
        let (lib, ty) = if name == "parseInt" {
            (Lib::ParseInt, Ty::I64)
        } else {
            (Lib::ParseNum, Ty::F64)
        };
        Ok(Expr::new(Kind::Lib(lib, vec![x]), ty.or_null(), c.span))
    }

    pub(crate) fn fixed_call(
        &mut self,
        obj: &'s Expression<'s>,
        on: Expr,
        args: Args<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let lib = match on.ty {
            Ty::Dec => Lib::Dec(DecOp::Fixed),
            Ty::F64 => Lib::Fixed,
            _ => {
                let at = obj.span();
                return fail_fix(
                    span,
                    "to-fixed-f64",
                    format!(
                        "`toFixed` is for f64 and decimal, not {}: convert it first, `toF64(n).toFixed(2)`",
                        self.name(&on.ty)
                    ),
                    Some((at, format!("toF64({})", self.text(at)))),
                );
            }
        };
        let digits = self.fixed_digits(args, span)?;
        Ok(Expr::new(Kind::Lib(lib, vec![on, digits]), Ty::Str, span))
    }

    fn fixed_digits(&mut self, args: Args<'_, 's>, span: Span) -> C<Expr> {
        let [a] = args else {
            return fail(
                span,
                "to-fixed-digits",
                "`toFixed` takes the number of digits after the point, from 0 to 28",
            );
        };
        let written = int_literal(a);
        let fits = |v: &f64| v.fract() == 0.0 && (0.0..=f64::from(MAX_SCALE)).contains(v);
        if let Some(v) = written.filter(fits) {
            return Ok(Expr::new(Kind::Int(v as i128), Ty::Places, a.span()));
        }
        if written.is_some() || is_negated_literal(a) {
            return fail(
                a.span(),
                "to-fixed-digits",
                "`toFixed` keeps 0 to 28 digits after the point",
            );
        }
        let x = self.expr(a, None)?;
        if x.ty == Ty::Places {
            return Ok(x);
        }
        let msg = if x.ty == Ty::Places.or_null() {
            format!(
                "{} may be null: check it with `=== null` first, then pass the `Places`",
                self.name(&x.ty)
            )
        } else {
            "`toFixed` needs its count of digits as a number from 0 to 28, like `x.toFixed(2)`, or as a `Places`: check a computed count once with `places(n)`, which gives `Places | null`".to_owned()
        };
        fail(a.span(), "to-fixed-literal", msg)
    }

    pub(crate) fn places_call(&mut self, c: &'s CallExpression<'s>, args: Args<'_, 's>) -> C<Expr> {
        let [a] = args else {
            return fail(
                c.span,
                "argument-count",
                "`places` takes one i64, a count of digits, and gives `Places | null`",
            );
        };
        let x = self.expr_as(a, &Ty::I64)?;
        let kind = Kind::Lib(Lib::Places, vec![x]);
        Ok(Expr::new(kind, Ty::Places.or_null(), c.span))
    }

    pub(crate) fn convert_call(
        &mut self,
        c: &'s CallExpression<'s>,
        to: Num,
        args: Args<'_, 's>,
    ) -> C<Expr> {
        let name = to.conv();
        let [a] = args else {
            return takes(c.span, &format!("`{name}`"), 1);
        };
        let x = self.expr(a, None)?;
        if x.ty.num().is_none() {
            return fail(
                a.span(),
                "type-mismatch",
                format!("`{name}` converts a number, not {}", self.name(&x.ty)),
            );
        }
        Ok(Expr::new(Kind::ToNum(Box::new(x)), Ty::Num(to), c.span))
    }

    fn deciding(&mut self, args: Args<'_, 's>) -> C<Option<(usize, Expr)>> {
        let at = args
            .iter()
            .position(|a| !flexible(self.src, a) && !float_lit(self.src, a));
        match at {
            Some(i) => Ok(Some((i, self.expr(args[i], None)?))),
            None => Ok(None),
        }
    }

    fn with_decided(
        &mut self,
        args: Args<'_, 's>,
        ty: &Ty,
        decided: Option<(usize, Expr)>,
    ) -> C<Vec<Expr>> {
        let (at, mut done) = match decided {
            Some((i, x)) => (i, Some(x)),
            None => (args.len(), None),
        };
        let mut out = vec![];
        for (i, a) in args.iter().enumerate() {
            out.push(match done.take_if(|_| i == at) {
                Some(x) => x,
                None => self.expr_as(a, ty)?,
            });
        }
        Ok(out)
    }

    pub(crate) fn idiv_call(
        &mut self,
        c: &'s CallExpression<'s>,
        args: Args<'_, 's>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        if args.len() != 2 {
            return takes(c.span, "`idiv`", 2);
        }
        let decided = self.deciding(args)?;
        let ty = match (&decided, exp) {
            (Some((_, x)), _) => x.ty.clone(),
            (None, Some(t)) if t.int().is_some() => t.clone(),
            _ => Ty::I64,
        };
        if ty.int().is_none() {
            return fail(
                c.span,
                "int-division",
                format!(
                    "`idiv` divides integers, not {}: for f64 and f32 use `/`",
                    self.name(&ty)
                ),
            );
        }
        let out = self.with_decided(args, &ty, decided)?;
        Ok(Expr::new(Kind::Lib(Lib::Divide, out), ty, c.span))
    }

    pub(crate) fn math_call(
        &mut self,
        c: &'s CallExpression<'s>,
        method: &str,
        span: Span,
        args: Args<'_, 's>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let (op, n) = match method {
            "sqrt" => (MathOp::Sqrt, 1),
            "floor" => (MathOp::Floor, 1),
            "ceil" => (MathOp::Ceil, 1),
            "abs" => (MathOp::Abs, 1),
            "trunc" => (MathOp::Trunc, 1),
            "round" => (MathOp::Round, 1),
            "min" => (MathOp::Min, 2),
            "max" => (MathOp::Max, 2),
            _ => {
                return fail(
                    span,
                    "known-method",
                    format!("Math.{method} is not supported"),
                );
            }
        };
        if args.len() != n {
            return takes(c.span, &format!("Math.{method}"), n);
        }
        let float = |t: &Ty| t.num().is_some_and(Num::is_float);
        let decided = self.deciding(args)?;
        let ty = match (&decided, exp) {
            (Some((_, x)), _) => x.ty.clone(),
            (None, Some(t)) if float(t) => t.clone(),
            _ => Ty::F64,
        };
        if !float(&ty) {
            return fail(
                c.span,
                "no-mixed-numbers",
                format!(
                    "Math.{method} takes f64 or f32, not {}: convert with `toF64(...)`",
                    self.name(&ty)
                ),
            );
        }
        let out = self.with_decided(args, &ty, decided)?;
        Ok(Expr::new(Kind::Lib(Lib::Math(op), out), ty, c.span))
    }
}
