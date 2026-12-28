use oxc_allocator::{Allocator, ReplaceWith, Vec as List};
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, CallExpression, Expression, FormalParameterKind,
    FormalParameters, Program,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};
use oxc_span::GetSpan;

use crate::syntax::unparen;

pub(crate) fn as_waits<'a>(program: &mut Program<'a>, alloc: &'a Allocator) {
    let mut calls = Calls {
        alloc,
        build: AstBuilder::new(alloc),
    };
    calls.visit_program(program);
}

struct Calls<'a> {
    alloc: &'a Allocator,
    build: AstBuilder<'a>,
}

fn member<'e>(c: &'e CallExpression<'_>, name: &str) -> Option<&'e Expression<'e>> {
    match unparen(&c.callee) {
        Expression::StaticMemberExpression(m) if m.property.name == name => {
            Some(unparen(&m.object))
        }
        _ => None,
    }
}

fn begins_all(c: &CallExpression<'_>) -> bool {
    member(c, "all")
        .is_some_and(|on| matches!(on, Expression::Identifier(id) if id.name == "Promise"))
}

fn back_of<'e, 'a>(c: &'e mut CallExpression<'a>) -> Option<&'e mut ArrowFunctionExpression<'a>> {
    let [Argument::CallExpression(each)] = &mut c.arguments[..] else {
        return None;
    };
    let from =
        matches!(member(each, "from"), Some(Expression::Identifier(id)) if id.name == "Array");
    let map = member(each, "map").is_some();
    match &mut each.arguments[..] {
        [Argument::ArrowFunctionExpression(f)] if map => Some(f),
        [_, Argument::ArrowFunctionExpression(f)] if from => Some(f),
        _ => None,
    }
}

impl<'a> Calls<'a> {
    fn in_a_call(&self, x: Expression<'a>) -> Expression<'a> {
        let (span, build) = (x.span(), &self.build);
        let body = Expression::new_await_expression(span, x, build);
        let kind = FormalParameterKind::ArrowFormalParameters;
        let none = List::new_in(&self.alloc);
        let params = FormalParameters::boxed(span, kind, none, None, build);
        let f = Expression::new_arrow_function_expression(
            span,
            true,
            None,
            params,
            None,
            body.into(),
            build,
        );
        Expression::new_call_expression(span, f, None, List::new_in(&self.alloc), false, build)
    }
}

impl<'a> VisitMut<'a> for Calls<'a> {
    fn visit_call_expression(&mut self, it: &mut CallExpression<'a>) {
        if begins_all(it)
            && let Some(f) = back_of(it).filter(|f| !f.r#async && f.return_type.is_none())
            && let Some(x) = f.body.as_expression_mut()
            && matches!(unparen(x), Expression::CallExpression(_))
        {
            let span = x.span();
            x.replace_with(|x| Expression::new_await_expression(span, x, &self.build));
            f.r#async = true;
        }
        if begins_all(it)
            && let [Argument::ArrayExpression(l)] = &mut it.arguments[..]
        {
            for el in &mut l.elements {
                if let Some(x) = el.as_expression_mut()
                    && matches!(unparen(x), Expression::CallExpression(c) if begins_all(c))
                {
                    x.replace_with(|x| self.in_a_call(x));
                }
            }
        }
        walk_mut::walk_call_expression(self, it);
    }
}
