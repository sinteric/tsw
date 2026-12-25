use oxc_ast::ast::{BinaryExpression, BinaryOperator, CallExpression, Expression};
use oxc_span::{GetSpan, Span};

use crate::decops;
use crate::ir::{DecOp, Expr, Kind, Lib};
use crate::syntax::{ident_of, unparen};
use crate::types::Ty;

use super::calls::Counted;
use super::{C, Check, fail, fail_fix};

const METHODS: &str =
    "add, sub, mul, div, round, cmp, eq, lt, le, gt, ge, neg, abs, toString and toFixed";

fn zero_digits(e: &Expression) -> Option<usize> {
    let Expression::CallExpression(c) = unparen(e) else {
        return None;
    };
    if ident_of(&c.callee) != Some("decimal") || c.arguments.len() != 1 {
        return None;
    }
    let Some(Expression::StringLiteral(s)) = c.arguments[0].as_expression().map(unparen) else {
        return None;
    };
    let text = s.value.as_str()?;
    let bytes = decops::parse(text)?;
    let digits = text.split_once('.').map_or(0, |(_, f)| f.len());
    (bytes[..12].iter().all(|&b| b == 0) && digits > 0).then_some(digits)
}

fn method_for(op: BinaryOperator) -> Option<(&'static str, bool)> {
    use BinaryOperator as B;
    Some(match op {
        B::Addition => ("add", false),
        B::Subtraction => ("sub", false),
        B::Multiplication => ("mul", false),
        B::Division => ("div", false),
        B::StrictEquality => ("eq", false),
        B::StrictInequality => ("eq", true),
        B::LessThan => ("lt", false),
        B::LessEqualThan => ("le", false),
        B::GreaterThan => ("gt", false),
        B::GreaterEqualThan => ("ge", false),
        _ => return None,
    })
}

fn dec_digits(text: &str) -> String {
    let t: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '(' | ')'))
        .collect();
    let (sign, body) = t.strip_prefix('-').map_or(("", t.as_str()), |b| ("-", b));
    match crate::syntax::int_text(body) {
        Some(v) => format!("{sign}{v}"),
        None => format!("{sign}{}", body.replace('_', "")),
    }
}

pub(crate) fn number(e: &Expression) -> bool {
    match unparen(e) {
        Expression::NumericLiteral(_) => true,
        Expression::UnaryExpression(u) => {
            u.operator == oxc_ast::ast::UnaryOperator::UnaryNegation
                && matches!(unparen(&u.argument), Expression::NumericLiteral(_))
        }
        _ => false,
    }
}

fn tight(e: &Expression) -> bool {
    matches!(
        unparen(e),
        Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::CallExpression(_)
    ) || matches!(e, Expression::ParenthesizedExpression(_))
}

impl<'s> Check<'s> {
    pub(crate) fn dec_op<T>(&self, n: &'s BinaryExpression<'s>) -> C<T> {
        let op = n.operator.as_str();
        let Some((m, not)) = method_for(n.operator) else {
            return fail(
                n.span,
                "decimal-methods",
                format!("`{op}` does not work on decimal; a decimal has {METHODS}"),
            );
        };
        let l = self.side(&n.left);
        let r = self.side(&n.right);
        let r = r
            .strip_prefix('(')
            .and_then(|x| x.strip_suffix(')'))
            .filter(|_| !tight(&n.right) && !number(&n.right))
            .map_or(r.clone(), str::to_owned);
        let call = format!("{l}.{m}({r})");
        let fix = if not { format!("!{call}") } else { call };
        fail_fix(
            n.span,
            "decimal-methods",
            format!("`{op}` does not work on decimal: write `{fix}`"),
            Some((n.span, fix)),
        )
    }

    pub(crate) fn dec_number<T>(&self, at: Span) -> C<T> {
        let fix = format!("decimal(\"{}\")", dec_digits(self.text(at)));
        fail_fix(
            at,
            "decimal-literal",
            format!("a number is not a decimal: write `{fix}`"),
            Some((at, fix)),
        )
    }

    fn side(&self, e: &Expression<'s>) -> String {
        let t = self.text(e.span());
        if number(e) {
            format!("decimal(\"{}\")", dec_digits(t))
        } else if tight(e) {
            t.to_owned()
        } else {
            format!("({t})")
        }
    }

    pub(crate) fn dec_builtin(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: Counted<'_, 's>,
    ) -> C<Expr> {
        let [a] = args else {
            return fail(
                c.span,
                "decimal-literal",
                format!("`{name}` takes one argument"),
            );
        };
        let (op, x, ty) = match name {
            "decimal" => return dec_literal(a, c.span),
            "parseDecimal" => (DecOp::Parse, self.expr_as(a, &Ty::Str)?, Ty::Dec.or_null()),
            _ => (DecOp::From, self.expr_as(a, &Ty::I64)?, Ty::Dec),
        };
        Ok(Expr::new(Kind::Lib(Lib::Dec(op), vec![x]), ty, c.span))
    }

    pub(crate) fn dec_method(
        &mut self,
        on: Expr,
        method: &str,
        args: Counted<'_, 's>,
        span: Span,
    ) -> C<Expr> {
        let Some((op, arg, ret)) = method_of(method) else {
            return fail(
                span,
                "decimal-methods",
                format!("a decimal has no `{method}`; it has {METHODS}"),
            );
        };
        if matches!(op, DecOp::Add | DecOp::Sub)
            && let [a] = args
            && let Some(n) = zero_digits(a)
        {
            return fail(
                a.span(),
                "show-digits-with-to-fixed",
                format!(
                    "`{method}` with a zero gives back the other decimal as it is, without digits after the point; to show {n} digits, write `d.toFixed({n})`, which gives a string"
                ),
            );
        }
        let want = usize::from(arg.is_some());
        if args.len() != want {
            return fail(
                span,
                "decimal-methods",
                format!("`{method}` takes {want} argument(s)"),
            );
        }
        let mut out = vec![on];
        if let Some(t) = &arg {
            out.push(self.expr_as(args[0], t)?);
        }
        Ok(Expr::new(Kind::Lib(Lib::Dec(op), out), ret, span))
    }
}

fn method_of(method: &str) -> Option<(DecOp, Option<Ty>, Ty)> {
    let two = |op, ret| (op, Some(Ty::Dec), ret);
    Some(match method {
        "add" => two(DecOp::Add, Ty::Dec),
        "sub" => two(DecOp::Sub, Ty::Dec),
        "mul" => two(DecOp::Mul, Ty::Dec),
        "div" => two(DecOp::Div, Ty::Dec),
        "cmp" => two(DecOp::Cmp, Ty::I64),
        "eq" => two(DecOp::Eq, Ty::Bool),
        "lt" => two(DecOp::Lt, Ty::Bool),
        "le" => two(DecOp::Le, Ty::Bool),
        "gt" => two(DecOp::Gt, Ty::Bool),
        "ge" => two(DecOp::Ge, Ty::Bool),
        "round" => (DecOp::Round, Some(Ty::I64), Ty::Dec),
        "neg" => (DecOp::Neg, None, Ty::Dec),
        "abs" => (DecOp::Abs, None, Ty::Dec),
        "toString" => (DecOp::Text, None, Ty::Str),
        _ => return None,
    })
}

fn dec_literal(a: &Expression<'_>, span: Span) -> C<Expr> {
    let text = match unparen(a) {
        Expression::StringLiteral(s) => s.value.as_str(),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
            t.quasis[0].value.cooked.as_ref().and_then(|c| c.as_str())
        }
        _ => {
            return fail(
                a.span(),
                "decimal-literal",
                "`decimal` takes a number written in quotes, like `decimal(\"12.50\")`; to read a decimal from text, use `parseDecimal(s)`, which gives `decimal | null`",
            );
        }
    };
    let Some(bytes) = text.and_then(decops::parse) else {
        return fail(
            a.span(),
            "decimal-literal",
            "a decimal is written as digits with an optional `-` and `.`, like \"-12.50\", with at most 28 digits after the point and a value below 2^96",
        );
    };
    Ok(Expr::new(Kind::Dec(bytes), Ty::Dec, span))
}
