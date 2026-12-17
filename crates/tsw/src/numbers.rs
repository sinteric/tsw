use oxc_ast::ast::{CallExpression, Expression, UnaryOperator};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::cx::Cx;
use crate::decops::MAX_SCALE;
use crate::layout::{F_DFIX, F_PINT, F_PNUM, F_TOFIXED};
use crate::numparse::MAX_FIXED;
use crate::sites::TrapKind;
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

fn dec_digits_range<T>(span: Span) -> R<T> {
    err_rule(
        span,
        "to-fixed-digits",
        "`toFixed` on a decimal keeps 0 to 28 digits after the point, as many as a decimal holds",
    )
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
        if let Some(v) = int_literal(args[0])
            && !(0.0..=MAX_FIXED as f64).contains(&v)
        {
            return err_rule(
                args[0].span(),
                "to-fixed-digits",
                "`toFixed` keeps 0 to 19 digits after the point, because more cannot be exact in an f64",
            );
        }
        self.uses_ftos = true;
        self.uses_numparse = true;
        self.expr_as(obj, &Ty::F64)?;
        self.expr_as(args[0], &Ty::I64)?;
        if int_literal(args[0]).is_none() {
            let d = self.tmp(ValType::I64);
            self.e(I::LocalTee(d));
            self.e(I::I64Const(MAX_FIXED));
            self.e(I::I64GtU);
            self.e(I::If(BlockType::Empty));
            self.trap(TrapKind::Digits);
            self.e(I::End);
            self.e(I::LocalGet(d));
        }
        self.e(I::I32WrapI64);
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
        let digits = match int_literal(args[0]) {
            Some(v) if v.fract() == 0.0 && (0.0..=f64::from(MAX_SCALE)).contains(&v) => v as i64,
            Some(_) => return dec_digits_range(args[0].span()),
            None if is_negated_literal(args[0]) => return dec_digits_range(args[0].span()),
            None => {
                return err_rule(
                    args[0].span(),
                    "to-fixed-literal",
                    "`toFixed` on a decimal needs its count of digits written as a number from 0 to 28, like `d.toFixed(2)`, so the compiler can check it",
                );
            }
        };
        self.uses_dec = true;
        self.expr_as(obj, &Ty::Dec)?;
        self.e(I::I64Const(digits));
        self.e(I::Call(self.fb + F_DFIX));
        Ok(Ty::Str)
    }
}
