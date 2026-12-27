use oxc_allocator::{Allocator, Box as Boxed, Vec as List};
use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BindingPattern, Class, ClassElement, Expression,
    FormalParameter, IdentifierName, MethodDefinition, MethodDefinitionKind, Program,
    PropertyDefinition, PropertyDefinitionType, PropertyKey, Statement, StaticMemberExpression,
    TSAccessibility,
};
use oxc_ast::builder::AstBuilder;
use oxc_span::Span;
use oxc_str::Ident;

use super::statics::class_in;

pub(crate) fn as_fields<'a>(program: &mut Program<'a>, alloc: &'a Allocator) {
    let made = Made {
        alloc,
        build: AstBuilder::new(alloc),
    };
    for class in program.body.iter_mut().filter_map(class_in) {
        made.class(class);
    }
}

pub(crate) fn makes_field(p: &FormalParameter<'_>) -> bool {
    p.accessibility.is_some() || p.readonly || p.r#override
}

fn own<'a>(p: &FormalParameter<'a>) -> Option<(Ident<'a>, Span)> {
    let BindingPattern::BindingIdentifier(b) = &p.pattern else {
        return None;
    };
    let kept =
        makes_field(p) && !p.r#override && p.accessibility != Some(TSAccessibility::Protected);
    kept.then_some((b.name, b.span))
}

fn calls_super(s: &Statement<'_>) -> bool {
    let Statement::ExpressionStatement(s) = s else {
        return false;
    };
    matches!(&s.expression, Expression::CallExpression(c) if matches!(c.callee, Expression::Super(_)))
}

struct Made<'a> {
    alloc: &'a Allocator,
    build: AstBuilder<'a>,
}

impl<'a> Made<'a> {
    fn class(&self, class: &mut Class<'a>) {
        let mut fields = List::new_in(&self.alloc);
        for el in &mut class.body.body {
            if let ClassElement::MethodDefinition(m) = el
                && m.kind == MethodDefinitionKind::Constructor
            {
                self.constructor(m, &mut fields);
            }
        }
        if !fields.is_empty() {
            fields.append(&mut class.body.body);
            class.body.body = fields;
        }
    }

    fn constructor(&self, m: &mut MethodDefinition<'a>, fields: &mut List<'a, ClassElement<'a>>) {
        let f = &mut *m.value;
        let Some(body) = &mut f.body else {
            return;
        };
        let mut sets = vec![];
        for p in &mut f.params.items {
            let Some((name, at)) = own(p) else { continue };
            fields.push(self.field(p, name, at));
            sets.push(self.set(name, at));
            p.accessibility = None;
            p.readonly = false;
        }
        let first = body.statements.iter().position(calls_super);
        let first = first.map_or(0, |at| at + 1);
        for (i, s) in sets.into_iter().enumerate() {
            body.statements.insert(first + i, s);
        }
    }

    fn key(&self, name: Ident<'a>, at: Span) -> IdentifierName<'a> {
        IdentifierName::new(at, name, &self.build)
    }

    fn field(&self, p: &FormalParameter<'a>, name: Ident<'a>, at: Span) -> ClassElement<'a> {
        let key = Boxed::new_in(self.key(name, at), &self.alloc);
        let field = PropertyDefinition::new(
            p.span,
            PropertyDefinitionType::PropertyDefinition,
            List::new_in(&self.alloc),
            PropertyKey::StaticIdentifier(key),
            None,
            None,
            false,
            false,
            false,
            p.optional,
            false,
            p.readonly,
            p.accessibility,
            &self.build,
        );
        ClassElement::PropertyDefinition(Boxed::new_in(field, &self.alloc))
    }

    fn set(&self, name: Ident<'a>, at: Span) -> Statement<'a> {
        let build = &self.build;
        let this = Expression::new_this_expression(at, build);
        let field = StaticMemberExpression::new(at, this, self.key(name, at), false, build);
        let field = Boxed::new_in(field, &self.alloc);
        let field = AssignmentTarget::StaticMemberExpression(field);
        let given = Expression::new_identifier(at, name, build);
        let set = AssignmentOperator::Assign;
        let set = Expression::new_assignment_expression(at, set, field, given, build);
        Statement::new_expression_statement(at, set, build)
    }
}
