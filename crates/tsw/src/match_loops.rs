use std::collections::HashMap;

use oxc_ast::AstKind;
use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BinaryOperator, CallExpression, Expression,
    IdentifierReference, WhileStatement,
};
use oxc_semantic::{NodeId, Semantic};
use oxc_span::{GetSpan, Span};

use crate::syntax::unparen;

#[derive(Clone, Copy)]
pub(crate) struct EachMatch {
    pub(crate) head: Span,
    pub(crate) to: Span,
    pub(crate) text: Span,
    pub(crate) pattern: Span,
}

pub(crate) type MatchLoops = HashMap<u32, Option<EachMatch>>;

pub(crate) fn match_loops(sem: &Semantic<'_>) -> MatchLoops {
    let nodes = sem.nodes();
    let calls = nodes.iter().filter_map(|n| match n.kind() {
        AstKind::CallExpression(c) if searches(c) => Some((n.id(), c)),
        _ => None,
    });
    calls
        .filter_map(|(id, c)| {
            let new = match loop_testing(sem, id)? {
                AstKind::WhileStatement(w) => each_match(sem, w),
                _ => None,
            };
            Some((c.span.start, new))
        })
        .collect()
}

fn searches(c: &CallExpression<'_>) -> bool {
    let Expression::StaticMemberExpression(m) = unparen(&c.callee) else {
        return false;
    };
    matches!(m.property.name.as_str(), "exec" | "test")
}

fn loop_testing<'a>(sem: &Semantic<'a>, call: NodeId) -> Option<AstKind<'a>> {
    let nodes = sem.nodes();
    let mut below = nodes.get_node(call).kind().span();
    for k in nodes.ancestor_kinds(call) {
        let test = match k {
            AstKind::WhileStatement(w) => Some(w.test.span()),
            AstKind::DoWhileStatement(w) => Some(w.test.span()),
            AstKind::ForStatement(f) => f.test.as_ref().map(GetSpan::span),
            k if k.is_statement() || matches!(k, AstKind::ArrowFunctionExpression(_)) => {
                return None;
            }
            _ => None,
        };
        if test == Some(below) {
            return Some(k);
        }
        below = k.span();
    }
    None
}

fn found<'a>(
    test: &'a Expression<'a>,
) -> Option<(&'a IdentifierReference<'a>, &'a Expression<'a>)> {
    let set = match unparen(test) {
        Expression::BinaryExpression(b)
            if matches!(
                b.operator,
                BinaryOperator::StrictInequality | BinaryOperator::Inequality
            ) && matches!(unparen(&b.right), Expression::NullLiteral(_)) =>
        {
            unparen(&b.left)
        }
        e => e,
    };
    let Expression::AssignmentExpression(a) = set else {
        return None;
    };
    let AssignmentTarget::AssignmentTargetIdentifier(id) = &a.left else {
        return None;
    };
    (a.operator == AssignmentOperator::Assign).then_some((&**id, unparen(&a.right)))
}

fn each_match(sem: &Semantic<'_>, w: &WhileStatement<'_>) -> Option<EachMatch> {
    let (to, Expression::CallExpression(c)) = found(&w.test)? else {
        return None;
    };
    let Expression::StaticMemberExpression(m) = unparen(&c.callee) else {
        return None;
    };
    let [text] = c.arguments.as_slice() else {
        return None;
    };
    let (Expression::Identifier(pattern), Expression::Identifier(text)) =
        (unparen(&m.object), unparen(text.as_expression()?))
    else {
        return None;
    };
    let uses = |id: &IdentifierReference<'_>| {
        let symbol = sem.scoping().get_reference(id.reference_id()).symbol_id()?;
        let all = sem.scoping().get_resolved_references(symbol);
        Some(all.map(|r| {
            let at = sem.nodes().get_node(r.node_id()).kind().span();
            (r, w.span.contains_inclusive(at))
        }))
    };
    let changes = |id| {
        Some(
            uses(id)?
                .filter(|(r, inside)| *inside && r.is_write())
                .count(),
        )
    };
    let read_after = uses(to)?.any(|(r, inside)| !inside && r.is_read());
    let plain = !read_after && changes(to)? == 1 && changes(pattern)? + changes(text)? == 0;
    (m.property.name == "exec" && plain).then(|| EachMatch {
        head: Span::new(w.span.start, w.body.span().start),
        to: to.span,
        text: text.span,
        pattern: pattern.span,
    })
}
