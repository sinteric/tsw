use oxc_ast::ast::{BinaryOperator, Expression, UnaryOperator};

pub(crate) fn unparen<'a, 'b>(e: &'b Expression<'a>) -> &'b Expression<'a> {
    match e {
        Expression::ParenthesizedExpression(p) => unparen(&p.expression),
        _ => e,
    }
}

fn radix(raw: &str) -> Option<(u32, &str)> {
    let digits = raw.get(2..)?;
    match raw.get(..2)? {
        "0x" | "0X" => Some((16, digits)),
        "0o" | "0O" => Some((8, digits)),
        "0b" | "0B" => Some((2, digits)),
        _ => None,
    }
}

pub(crate) fn float_text(raw: &str) -> bool {
    radix(raw).is_none() && raw.contains(['.', 'e', 'E'])
}

pub(crate) fn int_text(raw: &str) -> Option<u64> {
    let raw = raw.replace('_', "");
    match radix(&raw) {
        Some((r, digits)) => u64::from_str_radix(digits, r).ok(),
        None if float_text(&raw) => None,
        None => raw.parse().ok(),
    }
}

pub(crate) fn float_lit(src: &str, e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::NumericLiteral(n) => src
            .get(n.span.start as usize..n.span.end as usize)
            .is_some_and(float_text),
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::UnaryNegation && float_lit(src, &u.argument)
        }
        _ => false,
    }
}

pub(crate) fn flexible(src: &str, e: &Expression<'_>) -> bool {
    match unparen(e) {
        Expression::NumericLiteral(_) => !float_lit(src, e),
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::UnaryNegation && flexible(src, &u.argument)
        }
        Expression::BinaryExpression(b) => {
            matches!(
                b.operator,
                BinaryOperator::Addition
                    | BinaryOperator::Subtraction
                    | BinaryOperator::Multiplication
            ) && flexible(src, &b.left)
                && flexible(src, &b.right)
        }
        Expression::ConditionalExpression(c) => {
            flexible(src, &c.consequent) && flexible(src, &c.alternate)
        }
        _ => false,
    }
}

pub(crate) fn ident_of<'a>(e: &Expression<'a>) -> Option<&'a str> {
    match unparen(e) {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

pub(crate) fn builtin(n: &str) -> bool {
    matches!(
        n,
        "toI8"
            | "toI16"
            | "toI32"
            | "toI64"
            | "toU8"
            | "toU16"
            | "toU32"
            | "toU64"
            | "toF32"
            | "toF64"
            | "idiv"
            | "drop"
            | "assert"
            | "decimal"
            | "parseDecimal"
            | "toDecimal"
            | "places"
            | "parseI64"
            | "parseF64"
            | "parseRegExp"
            | "parseJson"
            | "toUtf8"
            | "parseUtf8"
            | "toBase64"
            | "parseBase64"
            | "isNaN"
            | "isFinite"
            | "parseInt"
            | "parseFloat"
            | "Number"
            | "String"
    )
}
