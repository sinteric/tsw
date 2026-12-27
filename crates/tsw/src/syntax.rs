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
            | "encodeURIComponent"
            | "decodeURIComponent"
            | "isNaN"
            | "isFinite"
            | "parseInt"
            | "parseFloat"
            | "Number"
            | "String"
            | "Boolean"
    )
}

pub(crate) fn named_by_language(name: &str) -> bool {
    builtin(name) || LANGUAGE.contains(&name)
}

const LANGUAGE: &[&str] = &[
    "Array",
    "Boolean",
    "Error",
    "Exclude",
    "Extract",
    "Generator",
    "Infinity",
    "JSON",
    "Map",
    "Math",
    "NaN",
    "NonNullable",
    "Object",
    "Omit",
    "Partial",
    "Pick",
    "Places",
    "Promise",
    "RangeError",
    "Readonly",
    "ReadonlyArray",
    "ReadonlyMap",
    "ReadonlySet",
    "Record",
    "RegExp",
    "RegExpExecArray",
    "Required",
    "Set",
    "Temporal",
    "TypeError",
    "URIError",
    "console",
    "f32",
    "f64",
    "i16",
    "i32",
    "i64",
    "i8",
    "u16",
    "u32",
    "u64",
    "u8",
];

#[cfg(test)]
mod tests {
    use super::named_by_language;

    const FOR_TSC: &[&str] = &[
        "ArrayConstructor",
        "Awaited",
        "BooleanConstructor",
        "CallableFunction",
        "ErrorConstructor",
        "Function",
        "IArguments",
        "Iterable",
        "IterableIterator",
        "Iterator",
        "IteratorResult",
        "IteratorReturnResult",
        "IteratorYieldResult",
        "MapConstructor",
        "NewableFunction",
        "NumberConstructor",
        "ObjectConstructor",
        "PromiseConstructor",
        "PromiseLike",
        "RangeErrorConstructor",
        "RegExpMatchArray",
        "SetConstructor",
        "StringConstructor",
        "Symbol",
        "SymbolConstructor",
        "TemplateStringsArray",
        "TypeErrorConstructor",
        "URIErrorConstructor",
        "placesBrand",
    ];

    #[test]
    fn every_name_of_the_library_is_the_languages() {
        let text = include_str!("../lib/tsw.d.ts");
        let mut count = 0;
        for line in text.lines() {
            let line = line.strip_prefix("declare ").unwrap_or(line);
            let mut words = line.split(|c: char| !c.is_alphanumeric());
            let kinds = [
                "function",
                "class",
                "interface",
                "type",
                "const",
                "namespace",
            ];
            let Some(name) = words.next().filter(|w| kinds.contains(w)).and(words.next()) else {
                continue;
            };
            count += 1;
            let one = named_by_language(name) != FOR_TSC.contains(&name);
            assert!(one, "`{name}` is in both lists or in none");
        }
        assert!(count > 50, "only {count} names found");
    }
}
