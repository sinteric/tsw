use oxc_allocator::{Allocator, Box as Boxed, ReplaceWith};
use oxc_ast::ast::{
    ArrowFunctionBody, Class, Expression, Function, ObjectMethodKind, ObjectMethodProperty,
    ObjectProperty, ObjectPropertyKind, Program, ThisExpression,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};
use oxc_semantic::ScopeFlags;
use oxc_span::Span;

use crate::compiler::{R, err_rule};

pub(crate) fn as_arrows<'a>(program: &mut Program<'a>, alloc: &'a Allocator) -> R<()> {
    let mut methods = Methods {
        alloc,
        build: AstBuilder::new(alloc),
        inside: false,
        this: None,
    };
    methods.visit_program(program);
    match methods.this {
        Some(span) => err_rule(
            span,
            "object-methods",
            "a method written in an object has no `this`: use the names around it, or write a class",
        ),
        None => Ok(()),
    }
}

struct Methods<'a> {
    alloc: &'a Allocator,
    build: AstBuilder<'a>,
    inside: bool,
    this: Option<Span>,
}

fn becomes_arrow(p: &ObjectMethodProperty<'_>) -> bool {
    p.kind == ObjectMethodKind::Method
        && !p.value.generator
        && p.value.this_param.is_none()
        && p.value.body.is_some()
}

impl<'a> Methods<'a> {
    fn arrow(&self, f: Function<'a>, span: Span) -> Option<Expression<'a>> {
        let body = ArrowFunctionBody::FunctionBody(f.body?);
        Some(Expression::new_arrow_function_expression(
            span,
            f.r#async,
            f.type_parameters,
            f.params,
            f.return_type,
            body,
            &self.build,
        ))
    }

    fn with_this(&mut self, inside: bool, f: impl FnOnce(&mut Self)) {
        let was = std::mem::replace(&mut self.inside, inside);
        f(self);
        self.inside = was;
    }
}

impl<'a> VisitMut<'a> for Methods<'a> {
    fn visit_object_property_kind(&mut self, it: &mut ObjectPropertyKind<'a>) {
        if !matches!(it, ObjectPropertyKind::MethodProperty(p) if becomes_arrow(p)) {
            return walk_mut::walk_object_property_kind(self, it);
        }
        it.replace_with(|p| {
            let ObjectPropertyKind::MethodProperty(p) = p else {
                return p;
            };
            let p = p.unbox();
            let f = self.arrow(p.value.unbox(), p.span);
            let value = f.expect("a method in an object has a body");
            let made = ObjectProperty::new(p.span, p.key, value, false, &self.build);
            ObjectPropertyKind::ObjectProperty(Boxed::new_in(made, &self.alloc))
        });
        self.with_this(true, |s| walk_mut::walk_object_property_kind(s, it));
    }

    fn visit_this_expression(&mut self, it: &mut ThisExpression) {
        if self.inside {
            self.this.get_or_insert(it.span);
        }
    }

    fn visit_class(&mut self, it: &mut Class<'a>) {
        self.with_this(false, |s| walk_mut::walk_class(s, it));
    }

    fn visit_function(&mut self, it: &mut Function<'a>, flags: ScopeFlags) {
        self.with_this(false, |s| walk_mut::walk_function(s, it, flags));
    }
}
