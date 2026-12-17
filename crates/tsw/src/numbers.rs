use oxc_ast::ast::{CallExpression, Expression, UnaryOperator};
use oxc_span::{GetSpan, Span};
use wasm_encoder::Instruction as I;

use crate::cx::Cx;
use crate::decops::MAX_SCALE;
use crate::layout::{F_DFIX, F_PINT, F_PNUM, F_TOFIXED};
use crate::numparse::MAX_FIXED;
use crate::syntax::unparen;
use crate::types::Ty;
use crate::{R, err_rule, err_rule_fix};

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

fn fixed_digits(arg: &Expression, max: i64, name: &str, range: &str) -> R<i32> {
    match int_literal(arg) {
        Some(v) if v.fract() == 0.0 && (0.0..=max as f64).contains(&v) => Ok(v as i32),
        Some(_) => err_rule(arg.span(), "to-fixed-digits", range),
        None if is_negated_literal(arg) => err_rule(arg.span(), "to-fixed-digits", range),
        None => err_rule(
            arg.span(),
            "to-fixed-literal",
            format!(
                "`toFixed` needs its count of digits written as a number from 0 to {max}, like `{name}.toFixed(2)`, so the compiler can check it"
            ),
        ),
    }
}

impl<'s> Cx<'s> {
    pub(crate) fn parse_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: &[&'s Expression<'s>],
    ) -> R<Ty> {
        let base_ok = name == "parseInt" && args.len() == 2 && int_literal(args[1]) == Some(10.0);
        if args.len() != 1 && !base_ok {
            let msg = if name == "parseInt" && args.len() == 2 {
                "`parseInt` reads base-10 text only: write `parseInt(s)` or `parseInt(s, 10)`"
            } else {
                "`parseInt`, `parseFloat` and `Number` take one string"
            };
            return err_rule(c.span, "parse-reads-text", msg);
        }
        let t = self.expr_type_of_code(args[0])?;
        if t != Ty::Str && !matches!(t, Ty::Lits(_)) {
            let hint = match t {
                Ty::I64 => "for an i64 use `toF64(n)`",
                Ty::F64 => "an f64 needs no conversion; for an i64 use `toI64(x)`",
                _ => "turn the value into text first",
            };
            let tn = self.ty_name(&t);
            return err_rule(
                args[0].span(),
                "parse-reads-text",
                format!("`{name}` reads a number from a string, not from {tn}: {hint}"),
            );
        }
        self.expr_as(args[0], &Ty::Str)?;
        self.uses_numparse = true;
        if name == "parseInt" {
            self.e(I::Call(self.fb + F_PINT));
            return Ok(Ty::Null(Box::new(Ty::I64)));
        }
        self.e(I::Call(self.fb + F_PNUM));
        Ok(Ty::Null(Box::new(Ty::F64)))
    }

    pub(crate) fn fixed_call(
        &mut self,
        obj: &'s Expression<'s>,
        ot: &Ty,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        if *ot == Ty::Dec {
            return self.dec_fixed(obj, args, span);
        }
        if *ot != Ty::F64 {
            let tn = self.ty_name(ot);
            let at = obj.span();
            let edit = self
                .src
                .get(at.start as usize..at.end as usize)
                .map(|text| (at, format!("toF64({text})")));
            return err_rule_fix(
                span,
                "to-fixed-f64",
                format!(
                    "`toFixed` is for f64 and decimal, not {tn}: convert it first, `toF64(n).toFixed(2)`"
                ),
                edit,
            );
        }
        if args.len() != 1 {
            return err_rule(
                span,
                "to-fixed-digits",
                "`toFixed` takes the number of digits after the point, from 0 to 19",
            );
        }
        let digits = fixed_digits(
            args[0],
            MAX_FIXED,
            "x",
            "`toFixed` keeps 0 to 19 digits after the point, because more cannot be exact in an f64",
        )?;
        self.uses_ftos = true;
        self.uses_numparse = true;
        self.expr_as(obj, &Ty::F64)?;
        self.e(I::I32Const(digits));
        self.e(I::Call(self.fb + F_TOFIXED));
        Ok(Ty::Str)
    }

    fn dec_fixed(
        &mut self,
        obj: &'s Expression<'s>,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        if args.len() != 1 {
            return err_rule(
                span,
                "to-fixed-digits",
                "`toFixed` on a decimal takes the number of digits after the point, from 0 to 28",
            );
        }
        let digits = fixed_digits(
            args[0],
            i64::from(MAX_SCALE),
            "d",
            "`toFixed` on a decimal keeps 0 to 28 digits after the point, as many as a decimal holds",
        )?;
        self.uses_dec = true;
        self.expr_as(obj, &Ty::Dec)?;
        self.e(I::I64Const(i64::from(digits)));
        self.e(I::Call(self.fb + F_DFIX));
        Ok(Ty::Str)
    }
}
