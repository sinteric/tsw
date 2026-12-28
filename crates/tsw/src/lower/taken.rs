use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingIdentifier, CallExpression, ComputedMemberExpression, Expression, Program, Statement,
    StaticMemberExpression,
};
use oxc_ast_visit::{Visit, VisitMut, walk_mut};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};

use crate::syntax::unparen;

const WORDS: [&str; 4] = ["Math.", "Number.is", "URIComponent", "parseF64"];
const SPACES: [&str; 2] = ["Math", "Number"];

pub(crate) fn may_take(src: &str) -> bool {
    WORDS.iter().any(|w| src.contains(w))
}

pub(crate) fn as_functions<'a>(program: &mut Program<'a>, alloc: &'a Allocator) {
    let mut own = Own::default();
    own.visit_program(program);
    Taken { alloc, own: own.0 }.visit_program(program);
}

#[derive(Default)]
struct Own(Vec<String>);

impl<'a> Visit<'a> for Own {
    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        let name = it.name.as_str();
        if SPACES.contains(&name) || by_name(name).is_some() {
            self.0.push(name.to_owned());
        }
    }
}

struct Taken<'a> {
    alloc: &'a Allocator,
    own: Vec<String>,
}

struct At(Span);

impl VisitMut<'_> for At {
    fn visit_span(&mut self, it: &mut Span) {
        *it = self.0;
    }
}

fn by_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "encodeURIComponent" => "(x: string) => encodeURIComponent(x)",
        "decodeURIComponent" => "(x: string) => decodeURIComponent(x)",
        "parseF64" => "(x: string) => parseF64(x)",
        _ => return None,
    })
}

fn of_numbers(space: &str, name: &str) -> Option<String> {
    if let ("Math", "max" | "min" | "hypot") = (space, name) {
        return Some(format!("(...xs) => Math.{name}(...xs)"));
    }
    let params = match (space, name) {
        ("Math", "atan2" | "pow") => "a: number, b: number",
        (
            "Math",
            "abs" | "acos" | "acosh" | "asin" | "asinh" | "atan" | "atanh" | "cbrt" | "ceil"
            | "cos" | "cosh" | "exp" | "expm1" | "floor" | "log" | "log10" | "log1p" | "log2"
            | "round" | "sign" | "sin" | "sinh" | "sqrt" | "tan" | "tanh" | "trunc",
        )
        | ("Number", "isFinite" | "isInteger" | "isNaN" | "isSafeInteger") => "x: number",
        _ => return None,
    };
    let given = params.replace(": number", "");
    Some(format!("({params}) => {space}.{name}({given})"))
}

impl<'a> Taken<'a> {
    fn written(&self, e: &Expression<'a>) -> Option<&'a str> {
        match e {
            Expression::Identifier(id) if !self.is_own(&id.name) => by_name(&id.name),
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(space) = &m.object else {
                    return None;
                };
                let text = of_numbers(&space.name, &m.property.name)?;
                (!self.is_own(&space.name)).then(|| self.alloc.alloc_str(&text))
            }
            _ => None,
        }
    }

    fn is_own(&self, name: &str) -> bool {
        self.own.iter().any(|n| n == name)
    }

    fn function(&self, text: &'a str, span: Span) -> Expression<'a> {
        let made = Parser::new(self.alloc, text, SourceType::ts()).parse();
        let Some(Statement::ExpressionStatement(s)) = made.program.body.into_iter().next() else {
            unreachable!("the text is one arrow function")
        };
        let mut f = s.unbox().expression;
        At(span).visit_expression(&mut f);
        f
    }

    fn used_by_name(&mut self, e: &mut Expression<'a>) {
        if self.written(unparen(e)).is_none() {
            self.visit_expression(e);
        }
    }
}

impl<'a> VisitMut<'a> for Taken<'a> {
    fn visit_expression(&mut self, it: &mut Expression<'a>) {
        match self.written(it) {
            Some(text) => *it = self.function(text, it.span()),
            None => walk_mut::walk_expression(self, it),
        }
    }

    fn visit_call_expression(&mut self, it: &mut CallExpression<'a>) {
        self.used_by_name(&mut it.callee);
        self.visit_arguments(&mut it.arguments);
    }

    fn visit_static_member_expression(&mut self, it: &mut StaticMemberExpression<'a>) {
        self.used_by_name(&mut it.object);
    }

    fn visit_computed_member_expression(&mut self, it: &mut ComputedMemberExpression<'a>) {
        self.used_by_name(&mut it.object);
        self.visit_expression(&mut it.expression);
    }
}
