use oxc_ast::ast::{
    Class, ClassElement, Declaration, Expression, Function, MethodDefinitionKind, PropertyKey,
    Statement, TSEnumDeclaration, TSEnumMemberName, UnaryExpression, UnaryOperator,
};
use oxc_span::{GetSpan, Span};

use super::generators::no_function_here;
use super::{C, fail, fail_fix};

const OVERLOAD_RULE: &str = "one-signature";
const SYNTAX_RULE: &str = "known-syntax";
const SHOWN: usize = 3;

pub(crate) fn no_enum<T>(e: &TSEnumDeclaration<'_>) -> C<T> {
    let name = e.id.name.as_str();
    let members = e.body.members.iter().filter_map(|m| match &m.id {
        TSEnumMemberName::Identifier(n) => Some(n.name.as_str()),
        TSEnumMemberName::String(s) => s.value.as_str(),
        _ => None,
    });
    let members: Vec<&str> = members.collect();
    let shown: Vec<String> = members
        .iter()
        .take(SHOWN)
        .map(|m| format!("\"{m}\""))
        .collect();
    let more = if members.len() > SHOWN { " | ..." } else { "" };
    let first = members.first().copied().unwrap_or("A");
    fail(
        e.span,
        "no-enum",
        format!(
            "`enum` is not part of the language: write the names as a union, `type {name} = {}{more}`, and `\"{first}\"` where `{name}.{first}` stood",
            shown.join(" | ")
        ),
    )
}

pub(crate) fn no_abstract<T>(span: Span) -> C<T> {
    fail(
        span,
        "no-abstract",
        "`abstract` is not part of the language: write what the classes share as an `interface`, and let each class `implements` it",
    )
}

pub(crate) fn one_signature(st: &Statement<'_>, next: Option<&Statement<'_>>) -> C<()> {
    let Some((a, b)) = function(st).zip(next.and_then(function)) else {
        return Ok(());
    };
    let name = a.id.as_ref().map_or("", |id| id.name.as_str());
    let again = b.id.as_ref().is_some_and(|id| id.name == name);
    if a.body.is_none() && !a.declare && !b.declare && again {
        return overloaded(name, a.span);
    }
    Ok(())
}

pub(crate) fn one_signature_each(c: &Class<'_>) -> C<()> {
    for el in &c.body.body {
        if let ClassElement::MethodDefinition(m) = el
            && m.value.body.is_none()
            && m.kind == MethodDefinitionKind::Method
            && !c.declare
        {
            let name = match &m.key {
                PropertyKey::StaticIdentifier(k) => k.name.as_str(),
                _ => "constructor",
            };
            return overloaded(name, m.span);
        }
    }
    Ok(())
}

fn function<'a, 's>(st: &'a Statement<'s>) -> Option<&'a Function<'s>> {
    match st {
        Statement::FunctionDeclaration(f) => Some(f),
        Statement::ExportDeclaration(x) => match &x.declaration {
            Declaration::FunctionDeclaration(f) => Some(f),
            _ => None,
        },
        _ => None,
    }
}

fn overloaded<T>(name: &str, span: Span) -> C<T> {
    fail(
        span,
        OVERLOAD_RULE,
        format!(
            "`{name}` has one signature, on its body: give a parameter that may be left out a `?`, take a union, or write two functions with names of their own"
        ),
    )
}

pub(crate) fn no_expression<T>(e: &Expression<'_>) -> C<T> {
    let span = e.span();
    let say = match e {
        Expression::FunctionExpression(f) => {
            return no_function_here(
                f,
                "function expressions are not supported: write an arrow function, `(x: T) => ...`",
            );
        }
        Expression::BigIntLiteral(n) => {
            let n = n.raw.as_deref().unwrap_or_default().trim_end_matches('n');
            return fail_fix(
                span,
                SYNTAX_RULE,
                format!("a whole number is an `i64`, exact up to 64 bits: write `{n}`"),
                Some((span, n.to_owned())),
            );
        }
        Expression::TaggedTemplateExpression(_) => {
            "no name stands before a template: call the function with the text, `f(`...`)`"
        }
        Expression::ClassExpression(_) => {
            "a class has a name of its own: write it at the top of the file, `class Row { ... }`"
        }
        Expression::SequenceExpression(_) => {
            "`a, b` gives only the last value: write each one as a statement of its own"
        }
        Expression::ImportMeta(_) | Expression::NewTarget(_) => {
            "a program does not see its own address or how it was called: pass what it needs as an argument"
        }
        _ => "expression not supported",
    };
    fail(span, SYNTAX_RULE, say)
}

pub(crate) fn no_unary<T>(u: &UnaryExpression<'_>) -> C<T> {
    let (say, fix) = if u.operator == UnaryOperator::Void {
        let plain = matches!(u.argument, Expression::NumericLiteral(_));
        (
            "there is no `void`: nothing is `null`, and a call whose value is not used stands as a statement of its own",
            plain.then(|| (u.span, "null".to_owned())),
        )
    } else {
        ("this unary operator is not allowed", None)
    };
    fail_fix(u.span, "known-operator", say, fix)
}

pub(crate) fn no_statement<T>(s: &Statement<'_>) -> C<T> {
    let say = match s {
        Statement::ForInStatement(_) => {
            "`for ... in` is not part of the language: go through the values with `for (const x of xs)`, and through the keys of a `Record` with `for (const k of Object.keys(r))`"
        }
        Statement::ClassDeclaration(_) => "a class stands at the top of the file: move it there",
        Statement::TSTypeAliasDeclaration(_) | Statement::TSInterfaceDeclaration(_) => {
            "a type stands at the top of the file: move it there"
        }
        Statement::DebuggerStatement(_) => {
            "nothing stops at `debugger` here: drop it, or write a line with `console.log`"
        }
        _ => "statement not supported",
    };
    fail(s.span(), "known-statement", say)
}
