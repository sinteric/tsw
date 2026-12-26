use oxc_ast::ast::{
    Class, ClassElement, Declaration, Function, MethodDefinitionKind, PropertyKey, Statement,
    TSEnumDeclaration, TSEnumMemberName,
};
use oxc_span::Span;

use super::{C, fail};

const OVERLOAD_RULE: &str = "one-signature";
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
