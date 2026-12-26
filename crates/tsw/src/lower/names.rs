use oxc_allocator::{Allocator, ReplaceWith};
use oxc_ast::ast::{
    AssignmentTarget, BindingIdentifier, Expression, IdentifierReference, Program,
    SimpleAssignmentTarget, TSTypeName, TSTypeQueryExprName,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};
use oxc_span::Span;
use oxc_str::Ident;

use crate::files::Spelling;

pub(crate) fn spelled<'a>(program: &mut Program<'a>, spelling: &Spelling, alloc: &'a Allocator) {
    if spelling.at.is_empty() {
        return;
    }
    let mut names = Names {
        spelling,
        alloc,
        build: AstBuilder::new(alloc),
    };
    names.visit_program(program);
}

struct Names<'a, 'n> {
    spelling: &'n Spelling,
    alloc: &'a Allocator,
    build: AstBuilder<'a>,
}

impl<'a> Names<'a, '_> {
    fn at(&self, span: Span) -> Option<Ident<'a>> {
        let (end, name) = self.spelling.at.get(&span.start)?;
        (*end == span.end).then(|| Ident::from_str_in(name, &self.alloc))
    }
}

impl<'a> VisitMut<'a> for Names<'a, '_> {
    fn visit_identifier_reference(&mut self, it: &mut IdentifierReference<'a>) {
        if let Some(name) = self.at(it.span) {
            it.name = name;
        }
    }

    fn visit_binding_identifier(&mut self, it: &mut BindingIdentifier<'a>) {
        if let Some(name) = self.at(it.span) {
            it.name = name;
        }
    }

    fn visit_expression(&mut self, it: &mut Expression<'a>) {
        if let Expression::StaticMemberExpression(m) = &*it
            && let Some(name) = self.at(m.span)
        {
            let span = m.span;
            it.replace_with(|_| Expression::new_identifier(span, name, &self.build));
            return;
        }
        walk_mut::walk_expression(self, it);
    }

    fn visit_assignment_target(&mut self, it: &mut AssignmentTarget<'a>) {
        if let AssignmentTarget::StaticMemberExpression(m) = &*it
            && let Some(name) = self.at(m.span)
        {
            let span = m.span;
            it.replace_with(|_| {
                AssignmentTarget::new_assignment_target_identifier(span, name, &self.build)
            });
            return;
        }
        walk_mut::walk_assignment_target(self, it);
    }

    fn visit_simple_assignment_target(&mut self, it: &mut SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::StaticMemberExpression(m) = &*it
            && let Some(name) = self.at(m.span)
        {
            let span = m.span;
            it.replace_with(|_| {
                SimpleAssignmentTarget::new_assignment_target_identifier(span, name, &self.build)
            });
            return;
        }
        walk_mut::walk_simple_assignment_target(self, it);
    }

    fn visit_ts_type_name(&mut self, it: &mut TSTypeName<'a>) {
        if let TSTypeName::QualifiedName(q) = &*it
            && let Some(name) = self.at(q.span)
        {
            let span = q.span;
            it.replace_with(|_| TSTypeName::new_identifier_reference(span, name, &self.build));
            return;
        }
        walk_mut::walk_ts_type_name(self, it);
    }

    fn visit_ts_type_query_expr_name(&mut self, it: &mut TSTypeQueryExprName<'a>) {
        if let TSTypeQueryExprName::QualifiedName(q) = &*it
            && let Some(name) = self.at(q.span)
        {
            let span = q.span;
            it.replace_with(|_| {
                TSTypeQueryExprName::new_identifier_reference(span, name, &self.build)
            });
            return;
        }
        walk_mut::walk_ts_type_query_expr_name(self, it);
    }
}
