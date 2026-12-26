use oxc_ast::ast::{BinaryExpression, CallExpression};
use oxc_span::Span;

use crate::ir::{Expr, Kind, Target};
use crate::types::{Num, Ty};

use super::calls::takes;
use super::consts::not_constant;
use super::library::Called;
use super::rest::Args;
use super::{C, Check, fail};

pub(crate) const REAL: [&str; 22] = [
    "acos", "acosh", "asin", "asinh", "atan", "atan2", "atanh", "cbrt", "cos", "cosh", "exp",
    "expm1", "hypot", "log", "log10", "log1p", "log2", "pow", "sin", "sinh", "tan", "tanh",
];
const TWO: [&str; 2] = ["atan2", "pow"];
const EXACT: f64 = 9_007_199_254_740_992.0;

fn literal(x: &Expr) -> Option<f64> {
    match &x.kind {
        Kind::Int(v) => Some(*v as f64),
        Kind::Float(v) => Some(*v),
        Kind::Fit(x) => literal(x),
        _ => None,
    }
}

fn whole_power(base: f64, times: f64) -> Option<f64> {
    if base.fract() != 0.0 || times.fract() != 0.0 || !(0.0..=64.0).contains(&times) {
        return None;
    }
    let all = (0..times as u32).map(|_| base).product::<f64>();
    (all.abs() <= EXACT).then_some(all)
}

impl<'s> Check<'s> {
    pub(crate) fn power(
        &mut self,
        n: &'s BinaryExpression<'s>,
        l: Expr,
        r: Expr,
        ty: &Ty,
    ) -> C<Expr> {
        let loose = self.loose(&n.left, &l) && self.loose(&n.right, &r);
        let folded = literal(&l)
            .zip(literal(&r))
            .and_then(|(l, r)| whole_power(l, r));
        let x = match folded {
            Some(v) => Expr::new(Kind::Float(v), ty.clone(), n.span),
            None if self.in_const => return not_constant(n.span),
            None => self.real_of("pow", vec![l, r], ty, n.span)?,
        };
        Ok(Expr { loose, ..x })
    }

    pub(crate) fn real_of(&mut self, name: &str, args: Vec<Expr>, ty: &Ty, span: Span) -> C<Expr> {
        let name = self.library_fn("Math", name).expect("the text names it");
        let Target::Func(func) = self.inst_fn(name, vec![], span)? else {
            unreachable!("the library is part of the program")
        };
        let single = *ty == Ty::Num(Num::F32);
        let wide = |x: Expr| {
            let x = self.convert(x, ty);
            let span = x.span;
            if single {
                Expr::new(Kind::ToNum(Box::new(x)), Ty::F64, span)
            } else {
                x
            }
        };
        let args = args.into_iter().map(wide).collect();
        let x = Expr::new(Kind::Call(func, args), Ty::F64, span);
        Ok(if single {
            Expr::new(Kind::ToNum(Box::new(x)), ty.clone(), span)
        } else {
            x
        })
    }

    pub(crate) fn real_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &'s str,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let count = args.plain.len();
        let sides = name == "hypot" && (args.counted().is_err() || count != 2);
        if sides {
            let name = self.library_fn("Math", name).expect("the text names it");
            let called = Called {
                name,
                types: None,
                args,
                on: None,
                span: c.span,
            };
            return self.library_function(called, exp);
        }
        let args = args.counted()?;
        let want = if TWO.contains(&name) || name == "hypot" {
            2
        } else {
            1
        };
        if args.len() != want {
            return takes(c.span, &format!("Math.{name}"), want);
        }
        let (out, ty) = self.math_args(name, args, exp, c.span)?;
        let ty = match ty.num() {
            Some(Num::F32) => ty,
            _ => Ty::F64,
        };
        let name = if name == "hypot" { "hypot$two" } else { name };
        self.real_of(name, out, &ty, c.span)
    }

    pub(crate) fn no_math(&self, name: &str, span: Span) -> C<()> {
        let why = match name {
            "random" => {
                "a program gives the same result for the same input, so it makes no random numbers: ask a host function for one"
            }
            "fround" => "the type `f32` holds such a number: `toF32(x)`",
            "imul" => {
                "write it with a type, `toI32(a) * toI32(b)`, which stops when the result does not fit"
            }
            "clz32" => "count them with `>>` on a value whose type is written, like `u32`",
            _ => return Ok(()),
        };
        fail(
            span,
            "known-name",
            format!("`Math` has no `{name}` here: {why}"),
        )
    }
}
