use oxc_ast::ast::{BinaryExpression, BinaryOperator, CallExpression, Expression};
use oxc_span::{GetSpan, Span};
use wasm_encoder::Instruction as I;

use crate::cx::Cx;
use crate::layout::{F_DADD, F_DCMP, F_DDIV, F_DFROM, F_DMUL, F_DPARSE, F_DROUND, F_DSIGN, F_DTOS};
use crate::syntax::{ident_of, unparen};
use crate::types::Ty;
use crate::{R, decops, err_rule, err_rule_fix};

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

impl<'s> Cx<'s> {
    pub(crate) fn dec_op<T>(&self, n: &'s BinaryExpression<'s>) -> R<T> {
        let op = n.operator.as_str();
        let Some((m, not)) = method_for(n.operator) else {
            return err_rule(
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
        err_rule_fix(
            n.span,
            "decimal-methods",
            format!("`{op}` does not work on decimal: write `{fix}`"),
            Some((n.span, fix)),
        )
    }

    pub(crate) fn dec_number<T>(&self, at: Span) -> R<T> {
        let fix = format!("decimal(\"{}\")", dec_digits(self.text(at)));
        err_rule_fix(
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
        args: &[&'s Expression<'s>],
    ) -> R<Ty> {
        if args.len() != 1 {
            return err_rule(
                c.span,
                "decimal-literal",
                format!("`{name}` takes one argument"),
            );
        }
        self.uses_dec = true;
        match name {
            "decimal" => {
                let text = match unparen(args[0]) {
                    Expression::StringLiteral(s) => s.value.as_str(),
                    Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
                        t.quasis[0].value.cooked.as_ref().and_then(|c| c.as_str())
                    }
                    _ => {
                        return err_rule(
                            args[0].span(),
                            "decimal-literal",
                            "`decimal` takes a number written in quotes, like `decimal(\"12.50\")`; to read a decimal from text, use `parseDecimal(s)`, which gives `decimal | null`",
                        );
                    }
                };
                let Some(bytes) = text.and_then(decops::parse) else {
                    return err_rule(
                        args[0].span(),
                        "decimal-literal",
                        "a decimal is written as digits with an optional `-` and `.`, like \"-12.50\", with at most 28 digits after the point and a value below 2^96",
                    );
                };
                let p = self.intern_dec(bytes);
                self.e(I::I32Const(p));
                Ok(Ty::Dec)
            }
            "parseDecimal" => {
                self.expr_as(args[0], &Ty::Str)?;
                self.e(I::Call(self.fb + F_DPARSE));
                Ok(Ty::Null(Box::new(Ty::Dec)))
            }
            _ => {
                self.expr_as(args[0], &Ty::I64)?;
                self.e(I::Call(self.fb + F_DFROM));
                Ok(Ty::Dec)
            }
        }
    }

    pub(crate) fn dec_method(
        &mut self,
        obj: &'s Expression<'s>,
        method: &str,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        let (arg, ret) = match method {
            "add" | "sub" | "mul" | "div" => (Some(Ty::Dec), Ty::Dec),
            "cmp" => (Some(Ty::Dec), Ty::I64),
            "eq" | "lt" | "le" | "gt" | "ge" => (Some(Ty::Dec), Ty::Bool),
            "round" => (Some(Ty::I64), Ty::Dec),
            "neg" | "abs" => (None, Ty::Dec),
            "toString" => (None, Ty::Str),
            _ => {
                return err_rule(
                    span,
                    "decimal-methods",
                    format!("a decimal has no `{method}`; it has {METHODS}"),
                );
            }
        };
        if matches!(method, "add" | "sub")
            && let [a] = args
            && let Some(n) = zero_digits(a)
        {
            return err_rule(
                a.span(),
                "show-digits-with-to-fixed",
                format!(
                    "`{method}` with a zero gives back the other decimal as it is, without digits after the point; to show {n} digits, write `d.toFixed({n})`, which gives a string"
                ),
            );
        }
        let want = usize::from(arg.is_some());
        if args.len() != want {
            return err_rule(
                span,
                "decimal-methods",
                format!("`{method}` takes {want} argument(s)"),
            );
        }
        self.uses_dec = true;
        self.expr_as(obj, &Ty::Dec)?;
        if let Some(t) = &arg {
            self.expr_as(args[0], t)?;
        }
        let fb = self.fb;
        match method {
            "add" | "sub" => {
                self.e(I::I32Const(i32::from(method == "sub")));
                self.e(I::Call(fb + F_DADD));
            }
            "mul" => self.e(I::Call(fb + F_DMUL)),
            "div" => self.e(I::Call(fb + F_DDIV)),
            "round" => self.e(I::Call(fb + F_DROUND)),
            "neg" | "abs" => {
                self.e(I::I32Const(i32::from(method == "abs")));
                self.e(I::Call(fb + F_DSIGN));
            }
            "toString" => self.e(I::Call(fb + F_DTOS)),
            "cmp" => {
                self.e(I::Call(fb + F_DCMP));
                self.e(I::I64ExtendI32S);
            }
            _ => {
                self.e(I::Call(fb + F_DCMP));
                self.e(I::I32Const(0));
                self.e(match method {
                    "eq" => I::I32Eq,
                    "lt" => I::I32LtS,
                    "le" => I::I32LeS,
                    "gt" => I::I32GtS,
                    _ => I::I32GeS,
                });
            }
        }
        Ok(ret)
    }
}
