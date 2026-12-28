use oxc_ast::ast::{CallExpression, Expression, UnaryExpression, UnaryOperator};
use oxc_span::{GetSpan, Span};

use crate::decops::MAX_SCALE;
use crate::ir::{DecOp, Expr, FuncId, Kind, Lib, MathOp, Target};
use crate::library::{PARSE_F64, READ_F64, READ_I64};
use crate::syntax::{flexible, float_lit, unparen};
use crate::types::{Num, Ty};

use super::calls::{Counted, takes};
use super::consts::not_constant;
use super::rest::Args;
use super::widen::mixed;
use super::{C, Check, fail, fail_fix};

pub(crate) fn int_literal(e: &Expression) -> Option<f64> {
    match unparen(e) {
        Expression::NumericLiteral(n) => Some(n.value),
        _ => None,
    }
}

pub(crate) fn is_negated_literal(e: &Expression) -> bool {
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
        args: Counted<'_, 's>,
    ) -> C<Expr> {
        let (a, radix) = match args {
            [a] => (a, None),
            [a, radix] if name != PARSE_F64 => (a, Some(radix)),
            _ => return takes(c.span, &format!("`{name}`"), 1),
        };
        let x = self.expr(a, None)?;
        if x.ty != Ty::Str && !matches!(x.ty, Ty::Lits(_)) {
            let hint = match x.ty {
                Ty::Num(_) => {
                    "a number needs no reading; to change its type use a conversion like `toF64(n)` or `toI64(x)`"
                }
                _ => "turn the value into text first",
            };
            return fail(
                a.span(),
                "parse-reads-text",
                format!(
                    "`{name}` reads a number from a string, not from {}: {hint}",
                    self.name(&x.ty)
                ),
            );
        }
        let x = self.convert(x, &Ty::Str);
        let ty = Ty::F64.or_null();
        if name == PARSE_F64 {
            if self.in_const {
                return not_constant(c.span);
            }
            let func = self.reader(READ_F64, c.span)?;
            return Ok(Expr::new(Kind::Call(func, vec![x]), ty, c.span));
        }
        if let Some(radix) = radix {
            let radix = self.count_given(name, radix)?;
            if self.in_const {
                return not_constant(c.span);
            }
            let func = self.reader(READ_I64, c.span)?;
            let kind = Kind::Call(func, vec![x, radix]);
            return Ok(Expr::new(kind, Ty::I64.or_null(), c.span));
        }
        let kind = Kind::Lib(Lib::ParseInt, vec![x]);
        Ok(Expr::new(kind, Ty::I64.or_null(), c.span))
    }

    fn reader(&mut self, name: &'s str, span: Span) -> C<FuncId> {
        match self.inst_fn(name, vec![], span)? {
            Target::Func(func) => Ok(func),
            Target::Host(_) => unreachable!("the library is part of the program"),
        }
    }

    pub(crate) fn loose_parse<T>(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: Counted<'_, 's>,
    ) -> C<T> {
        let to = if name == "parseInt" {
            "parseI64"
        } else {
            "parseF64"
        };
        if let [a] = args
            && let Some(x) = self.tried(|s| s.expr(a, None))
            && x.ty.num().is_some()
        {
            let conv = if name == "parseInt" { "toI64" } else { "toF64" };
            let text = self.text(a.span());
            return fail_fix(
                c.span,
                "strict-parse",
                format!(
                    "`{name}` does not exist here, and {} needs no reading: `{conv}({text})` converts it",
                    self.name(&x.ty)
                ),
                Some((c.span, format!("{conv}({text})"))),
            );
        }
        let given = match args {
            [a, radix] if name == "parseInt" && int_literal(radix) != Some(10.0) => {
                Some(Span::new(a.span().start, radix.span().end))
            }
            [a, _] if name == "parseInt" => Some(a.span()),
            [a] => Some(a.span()),
            _ => None,
        };
        let fix = given.map(|x| (c.span, format!("{to}({})", self.text(x))));
        fail_fix(
            c.span,
            "strict-parse",
            format!(
                "`{name}` does not exist here, because JavaScript's reads a number out of text that is not one: `{to}(s)` reads a whole string, and gives `null` when it is not a number"
            ),
            fix,
        )
    }

    pub(crate) fn no_plus<T>(&mut self, u: &'s UnaryExpression<'s>) -> C<T> {
        let x = self.expr(&u.argument, None)?;
        let text = self.text(unparen(&u.argument).span());
        let there = *x.ty.there() == x.ty;
        let (rule, says, fix) = match x.ty.there() {
            Ty::Num(_) => (
                "known-operator",
                "`+` before a number changes nothing: leave it out".to_owned(),
                self.text(u.argument.span()).to_owned(),
            ),
            Ty::Str | Ty::Lits(_) => (
                "strict-parse",
                format!(
                    "`+` does not read a number out of text: `parseF64({text})` reads a whole string, and gives `null` when it is not a number"
                ),
                format!("parseF64({text})"),
            ),
            t => {
                let says = format!("`+` does not make a number of {}", self.name(t));
                return fail(u.span, "known-operator", says);
            }
        };
        fail_fix(u.span, rule, says, there.then_some((u.span, fix)))
    }

    pub(crate) fn fixed_call(
        &mut self,
        obj: &'s Expression<'s>,
        on: Expr,
        args: Counted<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let lib = match on.ty {
            Ty::Dec => Lib::Dec(DecOp::Fixed),
            Ty::F64 => Lib::Fixed,
            Ty::Num(n) if !n.is_float() => {
                let digits = self.fixed_digits(args, span)?;
                let on = self.convert(on, &Ty::F64);
                return Ok(Expr::new(
                    Kind::Lib(Lib::Fixed, vec![on, digits]),
                    Ty::Str,
                    span,
                ));
            }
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

    fn fixed_digits(&mut self, args: Counted<'_, 's>, span: Span) -> C<Expr> {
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
        let given = self.tried(|s| s.expr(a, None));
        if given.is_some_and(|x| x.ty == Ty::Places || x.ty == Ty::Places.or_null()) {
            return self.expr_as(a, &Ty::Places);
        }
        let count = self.place_as(a)?;
        self.number_part("toFixed$count", vec![count], Ty::Places, span)
    }

    pub(crate) fn places_call(
        &mut self,
        c: &'s CallExpression<'s>,
        args: Counted<'_, 's>,
    ) -> C<Expr> {
        let [a] = args else {
            return fail(
                c.span,
                "argument-count",
                "`places` takes one i64, a count of digits, and gives `Places | null`",
            );
        };
        let x = self.place_as(a)?;
        let kind = Kind::Lib(Lib::Places, vec![x]);
        Ok(Expr::new(kind, Ty::Places.or_null(), c.span))
    }

    pub(crate) fn convert_call(
        &mut self,
        c: &'s CallExpression<'s>,
        to: Num,
        args: Counted<'_, 's>,
    ) -> C<Expr> {
        let name = to.conv();
        let [a] = args else {
            return takes(c.span, &format!("`{name}`"), 1);
        };
        let x = self.expr(a, None)?;
        let x = self.apparent(x);
        if x.ty.num().is_none() {
            return fail(
                a.span(),
                "type-mismatch",
                format!("`{name}` converts a number, not {}", self.name(&x.ty)),
            );
        }
        Ok(Expr::new(Kind::ToNum(Box::new(x)), Ty::Num(to), c.span))
    }

    fn deciding(&mut self, args: Counted<'_, 's>) -> C<Option<(usize, Expr)>> {
        let at = args
            .iter()
            .position(|a| !flexible(self.src, a) && !float_lit(self.src, a));
        match at {
            Some(i) => {
                let x = self.expr(args[i], None)?;
                Ok(Some((i, self.apparent(x))))
            }
            None => Ok(None),
        }
    }

    fn with_decided(
        &mut self,
        args: Counted<'_, 's>,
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
        args: Counted<'_, 's>,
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
        method: &'s str,
        span: Span,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let Some(op) = MathOp::of(method) else {
            return self.no_static("Math", method, span);
        };
        if matches!(op, MathOp::Min | MathOp::Max) && args.counted().is_err() {
            return self.extreme_of(c, op, args);
        }
        self.math_of(c, (method, op), args.counted()?, exp)
    }

    pub(crate) fn math_of(
        &mut self,
        c: &'s CallExpression<'s>,
        (method, op): (&str, MathOp),
        args: Counted<'_, 's>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let many = matches!(op, MathOp::Min | MathOp::Max);
        if args.is_empty() || !many && args.len() > 1 {
            let count = if many { "at least 1" } else { "1" };
            return fail(
                c.span,
                "argument-count",
                format!("Math.{method} takes {count} argument(s)"),
            );
        }
        let (out, ty) = self.math_args(method, args, exp, c.span)?;
        let whole = many || op == MathOp::Abs;
        let ty = if whole || ty == Ty::Num(Num::F32) {
            ty
        } else {
            Ty::F64
        };
        let loose = args.iter().zip(&out).all(|(a, x)| self.loose(a, x));
        let out = out.into_iter().map(|x| self.convert(x, &ty)).collect();
        let x = Expr::new(Kind::Lib(Lib::Math(op), out), ty, c.span);
        Ok(Expr { loose, ..x })
    }

    pub(crate) fn math_args(
        &mut self,
        method: &str,
        args: Counted<'_, 's>,
        exp: Option<&Ty>,
        span: Span,
    ) -> C<(Vec<Expr>, Ty)> {
        let decided = self.deciding(args)?;
        let hint = match (&decided, exp) {
            (Some((_, x)), _) => Some(x.ty.clone()),
            (None, t) => t.filter(|t| t.num().is_some()).cloned(),
        };
        let (at, mut done) = match decided {
            Some((i, x)) => (i, Some(x)),
            None => (args.len(), None),
        };
        let mut out: Vec<Expr> = vec![];
        let mut all: Option<Num> = None;
        for (i, a) in args.iter().enumerate() {
            let x = match done.take_if(|_| i == at) {
                Some(x) => x,
                None => self.expr(a, hint.as_ref())?,
            };
            let x = self.apparent(x);
            let Ty::Num(n) = x.ty else {
                self.maybe_number(&x.ty, x.span, method)?;
                unreachable!("a value that is not a number is refused")
            };
            let both = all.map_or(Some(n), |all| mixed(all, n));
            let Some(both) = both else {
                return self.mixed_numbers(span, all.unwrap_or(n), n);
            };
            all = Some(both);
            out.push(x);
        }
        Ok((out, Ty::Num(all.unwrap_or(Num::F64))))
    }

    pub(crate) fn maybe_number(&self, t: &Ty, span: Span, method: &str) -> C<()> {
        if let Ty::Null(..) = t {
            return self.maybe_null(t, span);
        }
        if let Ty::Mix(..) = t {
            return self.one_part_first(t, span);
        }
        fail(
            span,
            "type-mismatch",
            format!("Math.{method} takes numbers, not {}", self.name(t)),
        )
    }
}
