use oxc_allocator::{Allocator, ReplaceWith};
use oxc_ast::ast::{
    AssignmentTarget, ChainElement, ChainExpression, Expression, IdentifierName, MethodDefinition,
    PrivateFieldExpression, PrivateInExpression, Program, PropertyDefinition, PropertyKey,
    SimpleAssignmentTarget, StaticMemberExpression, TSAccessibility,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};
use oxc_span::Span;
use oxc_str::Ident;

use crate::compiler::{R, err_rule};

pub(crate) fn as_named<'a>(program: &mut Program<'a>, alloc: &'a Allocator) -> R<()> {
    let mut named = Named {
        alloc,
        build: AstBuilder::new(alloc),
        after_optional: None,
        asked: None,
    };
    named.visit_program(program);
    if let Some(span) = named.after_optional {
        return err_rule(
            span,
            "valid-syntax",
            "`?.` does not reach a private name: test the value with `!== null` first",
        );
    }
    match named.asked {
        Some((span, name)) => err_rule(
            span,
            "known-operator",
            format!("`#{name} in x` is not allowed: a value's type says which class it is of"),
        ),
        None => Ok(()),
    }
}

struct Named<'a> {
    alloc: &'a Allocator,
    build: AstBuilder<'a>,
    after_optional: Option<Span>,
    asked: Option<(Span, Ident<'a>)>,
}

fn private_after(e: &Expression<'_>, found: &mut Option<Span>) -> bool {
    let (on, optional, private) = match e {
        Expression::CallExpression(c) => (&c.callee, c.optional, None),
        Expression::StaticMemberExpression(m) => (&m.object, m.optional, None),
        Expression::ComputedMemberExpression(m) => (&m.object, m.optional, None),
        Expression::TSNonNullExpression(x) => (&x.expression, false, None),
        Expression::PrivateFieldExpression(p) => (&p.object, p.optional, Some(p.field.span)),
        _ => return false,
    };
    let after = private_after(on, found) || optional;
    if after && found.is_none() {
        *found = private;
    }
    after
}

impl<'a> Named<'a> {
    fn name(&self, span: Span, name: &str) -> IdentifierName<'a> {
        let name = Ident::from_strs_array_in(["#", name], &self.alloc);
        IdentifierName::new(span, name, &self.build)
    }

    fn member(&self, p: PrivateFieldExpression<'a>) -> StaticMemberExpression<'a> {
        let name = self.name(p.field.span, &p.field.name);
        StaticMemberExpression::new(p.span, p.object, name, p.optional, &self.build)
    }

    fn key(&self, key: &mut PropertyKey<'a>, access: &mut Option<TSAccessibility>) {
        if let PropertyKey::PrivateIdentifier(p) = key {
            let name = self.name(p.span, &p.name);
            *key = PropertyKey::StaticIdentifier(oxc_allocator::Box::new_in(name, &self.alloc));
            *access = Some(TSAccessibility::Private);
        }
    }
}

macro_rules! named {
    ($self:ident, $it:ident, $kind:ident) => {
        if matches!($it, $kind::PrivateFieldExpression(_)) {
            $it.replace_with(|x| match x {
                $kind::PrivateFieldExpression(p) => {
                    let member = $self.member(p.unbox());
                    $kind::StaticMemberExpression(oxc_allocator::Box::new_in(member, &$self.alloc))
                }
                x => x,
            });
        }
    };
}

impl<'a> VisitMut<'a> for Named<'a> {
    fn visit_expression(&mut self, it: &mut Expression<'a>) {
        named!(self, it, Expression);
        walk_mut::walk_expression(self, it);
    }

    fn visit_private_in_expression(&mut self, it: &mut PrivateInExpression<'a>) {
        self.asked.get_or_insert((it.span, it.left.name));
        walk_mut::walk_private_in_expression(self, it);
    }

    fn visit_chain_expression(&mut self, it: &mut ChainExpression<'a>) {
        let (on, optional, private) = match &it.expression {
            ChainElement::CallExpression(c) => (&c.callee, c.optional, None),
            ChainElement::StaticMemberExpression(m) => (&m.object, m.optional, None),
            ChainElement::ComputedMemberExpression(m) => (&m.object, m.optional, None),
            ChainElement::TSNonNullExpression(x) => (&x.expression, false, None),
            ChainElement::PrivateFieldExpression(p) => (&p.object, p.optional, Some(p.field.span)),
        };
        let found = &mut self.after_optional;
        if (private_after(on, found) || optional) && found.is_none() {
            *found = private;
        }
        walk_mut::walk_chain_expression(self, it);
    }

    fn visit_chain_element(&mut self, it: &mut ChainElement<'a>) {
        named!(self, it, ChainElement);
        walk_mut::walk_chain_element(self, it);
    }

    fn visit_simple_assignment_target(&mut self, it: &mut SimpleAssignmentTarget<'a>) {
        named!(self, it, SimpleAssignmentTarget);
        walk_mut::walk_simple_assignment_target(self, it);
    }

    fn visit_assignment_target(&mut self, it: &mut AssignmentTarget<'a>) {
        named!(self, it, AssignmentTarget);
        walk_mut::walk_assignment_target(self, it);
    }

    fn visit_property_definition(&mut self, it: &mut PropertyDefinition<'a>) {
        self.key(&mut it.key, &mut it.accessibility);
        walk_mut::walk_property_definition(self, it);
    }

    fn visit_method_definition(&mut self, it: &mut MethodDefinition<'a>) {
        self.key(&mut it.key, &mut it.accessibility);
        walk_mut::walk_method_definition(self, it);
    }
}
