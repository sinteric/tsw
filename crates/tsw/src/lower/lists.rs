use oxc_allocator::{Allocator, ReplaceWith};
use oxc_ast::ast::{Program, Statement, TSType, TSTypeName};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};

use crate::files::decl_names;

const LIST: &str = "Array";

pub(crate) fn as_lists<'a>(program: &mut Program<'a>, alloc: &'a Allocator) {
    if !program.body.iter().any(names_its_own) {
        let build = AstBuilder::new(alloc);
        Lists { build }.visit_program(program);
    }
}

fn names_its_own(st: &Statement<'_>) -> bool {
    let declared = match st {
        Statement::ExportDeclaration(x) => Some(&x.declaration),
        st => st.as_declaration(),
    };
    declared.is_some_and(|d| decl_names(d).iter().any(|(name, _)| name == LIST))
}

struct Lists<'a> {
    build: AstBuilder<'a>,
}

fn is_list(t: &TSType<'_>) -> bool {
    let TSType::TSTypeReference(r) = t else {
        return false;
    };
    let one = r
        .type_arguments
        .as_ref()
        .is_some_and(|a| a.params.len() == 1);
    one && matches!(&r.type_name, TSTypeName::IdentifierReference(id) if id.name == LIST)
}

impl<'a> VisitMut<'a> for Lists<'a> {
    fn visit_ts_type(&mut self, it: &mut TSType<'a>) {
        if is_list(it) {
            it.replace_with(|t| match t {
                TSType::TSTypeReference(r) => {
                    let r = r.unbox();
                    let args = r.type_arguments.expect("a list has the type it holds");
                    let mut held = args.unbox().params;
                    let held = held.pop().expect("one type");
                    TSType::new_ts_array_type(r.span, held, &self.build)
                }
                other => other,
            });
        }
        walk_mut::walk_ts_type(self, it);
    }
}
