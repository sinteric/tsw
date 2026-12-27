use oxc_allocator::{Allocator, Box as Boxed};
use oxc_ast::ast::{
    Class, ClassElement, Expression, IdentifierName, MethodDefinition, MethodDefinitionKind,
    Program, PropertyKey, TSAccessibility,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};
use oxc_span::GetSpan;

pub(crate) const WALK: &str = "[Symbol.iterator]";

pub(crate) fn named_walks<'a>(program: &mut Program<'a>, alloc: &'a Allocator) {
    let build = AstBuilder::new(alloc);
    Walks { alloc, build }.visit_program(program);
}

pub(crate) fn is_walk(key: &PropertyKey<'_>) -> bool {
    let PropertyKey::StaticMemberExpression(m) = key else {
        return false;
    };
    let of_symbol = matches!(&m.object, Expression::Identifier(id) if id.name == "Symbol");
    of_symbol && m.property.name == "iterator"
}

fn goes_over(m: &MethodDefinition<'_>) -> bool {
    let f = &m.value;
    let alone = f.params.items.is_empty() && f.params.rest.is_none() && f.type_parameters.is_none();
    let open = matches!(m.accessibility, None | Some(TSAccessibility::Public));
    let plain = m.kind == MethodDefinitionKind::Method && !m.r#static;
    is_walk(&m.key) && f.generator && !f.r#async && alone && open && plain
}

struct Walks<'a> {
    alloc: &'a Allocator,
    build: AstBuilder<'a>,
}

impl<'a> VisitMut<'a> for Walks<'a> {
    fn visit_class(&mut self, it: &mut Class<'a>) {
        for el in &mut it.body.body {
            if let ClassElement::MethodDefinition(m) = el
                && goes_over(m)
            {
                let name = IdentifierName::new(m.key.span(), WALK, &self.build);
                m.key = PropertyKey::StaticIdentifier(Boxed::new_in(name, &self.alloc));
            }
        }
        walk_mut::walk_class(self, it);
    }
}
