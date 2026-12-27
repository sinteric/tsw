use oxc_allocator::{Allocator, Box as Boxed, ReplaceWith};
use oxc_ast::ast::{
    Declaration, Program, Statement, TSInterfaceDeclaration, TSType, TSTypeAliasDeclaration,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};

use crate::check::sole_index;

pub(crate) fn as_records<'a>(program: &mut Program<'a>, alloc: &'a Allocator) {
    let build = AstBuilder::new(alloc);
    Interfaces { build }.visit_program(program);
}

struct Interfaces<'a> {
    build: AstBuilder<'a>,
}

fn only_keys(i: &TSInterfaceDeclaration<'_>) -> bool {
    i.extends.is_empty() && sole_index(&i.body.body).is_some()
}

impl<'a> Interfaces<'a> {
    fn alias(
        &self,
        i: Boxed<'a, TSInterfaceDeclaration<'a>>,
    ) -> Boxed<'a, TSTypeAliasDeclaration<'a>> {
        let i = i.unbox();
        let body = i.body.unbox();
        let held = TSType::new_ts_type_literal(body.span, body.body, &self.build);
        let (params, declare) = (i.type_parameters, i.declare);
        TSTypeAliasDeclaration::boxed(i.span, i.id, params, held, declare, &self.build)
    }
}

impl<'a> VisitMut<'a> for Interfaces<'a> {
    fn visit_statement(&mut self, it: &mut Statement<'a>) {
        if matches!(it, Statement::TSInterfaceDeclaration(i) if only_keys(i)) {
            it.replace_with(|s| match s {
                Statement::TSInterfaceDeclaration(i) => {
                    Statement::TSTypeAliasDeclaration(self.alias(i))
                }
                other => other,
            });
        }
        walk_mut::walk_statement(self, it);
    }

    fn visit_declaration(&mut self, it: &mut Declaration<'a>) {
        if matches!(it, Declaration::TSInterfaceDeclaration(i) if only_keys(i)) {
            it.replace_with(|d| match d {
                Declaration::TSInterfaceDeclaration(i) => {
                    Declaration::TSTypeAliasDeclaration(self.alias(i))
                }
                other => other,
            });
        }
        walk_mut::walk_declaration(self, it);
    }
}
