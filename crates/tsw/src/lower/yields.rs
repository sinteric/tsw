use oxc_allocator::{Allocator, Box as Boxed, ReplaceWith, Vec as List};
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Expression, ForStatementLeft, Program, Statement,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};
use oxc_span::GetSpan;

const EACH: &str = "yield*";

pub(crate) fn one_by_one<'a>(program: &mut Program<'a>, alloc: &'a Allocator) {
    let mut yields = Yields {
        alloc,
        build: AstBuilder::new(alloc),
    };
    yields.visit_program(program);
}

struct Yields<'a> {
    alloc: &'a Allocator,
    build: AstBuilder<'a>,
}

fn gives_all(s: &Statement<'_>) -> bool {
    let Statement::ExpressionStatement(s) = s else {
        return false;
    };
    matches!(&s.expression, Expression::YieldExpression(y) if y.delegate && y.argument.is_some())
}

impl<'a> Yields<'a> {
    fn each(&self, s: Statement<'a>) -> Statement<'a> {
        let Statement::ExpressionStatement(s) = s else {
            return s;
        };
        let (span, whole) = (s.span, s.unbox().expression);
        let Expression::YieldExpression(y) = whole else {
            unreachable!("only a `yield*` becomes a loop")
        };
        let all = y
            .unbox()
            .argument
            .expect("a `yield*` has what it goes over");
        let (at, build) = (all.span(), &self.build);
        let name = BindingIdentifier::new(at, EACH, build);
        let name = BindingPattern::BindingIdentifier(Boxed::new_in(name, &self.alloc));
        let mut names = List::new_in(&self.alloc);
        names.push(VariableDeclarator::new(at, name, None, None, false, build));
        let kind = VariableDeclarationKind::Const;
        let left = VariableDeclaration::new(at, kind, names, false, build);
        let left = ForStatementLeft::VariableDeclaration(Boxed::new_in(left, &self.alloc));
        let one = Expression::new_identifier(at, EACH, build);
        let one = Expression::new_yield_expression(span, false, Some(one), build);
        let body = Statement::new_expression_statement(span, one, build);
        Statement::new_for_of_statement(span, false, left, all, body, build)
    }
}

impl<'a> VisitMut<'a> for Yields<'a> {
    fn visit_statement(&mut self, it: &mut Statement<'a>) {
        if gives_all(it) {
            it.replace_with(|s| self.each(s));
        }
        walk_mut::walk_statement(self, it);
    }
}
