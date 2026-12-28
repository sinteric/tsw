use oxc_ast::ast::{
    ArrowFunctionExpression, Expression, Function, ObjectPropertyKind, ReturnStatement,
    TSSignature, TSType, TSTypeOperatorOperator,
};
use oxc_ast_visit::Visit;
use oxc_semantic::ScopeFlags;
use oxc_span::Span;

use crate::mixes::Sort;
use crate::syntax::unparen;
use crate::types::Ty;

use super::Check;
use super::objlit::key_name;
use super::params::param_named;
use super::rest::Args;
use super::targs::{Takes, bare, mentions};
use super::tuples::value_type;

#[derive(Clone, Copy)]
enum Place<'s> {
    Written(&'s TSType<'s>),
    Found,
}

struct Templates<'n, 's> {
    names: &'n [&'s str],
    place: Place<'s>,
    given: bool,
    at: Vec<(Span, Option<usize>)>,
}

fn field_type<'s>(t: &'s TSType<'s>, name: &str) -> Option<&'s TSType<'s>> {
    let TSType::TSTypeLiteral(l) = t else {
        return None;
    };
    l.members.iter().find_map(|m| match m {
        TSSignature::TSPropertySignature(p) if key_name(&p.key) == Some(name) => {
            p.type_annotation.as_ref().map(|a| &a.type_annotation)
        }
        TSSignature::TSIndexSignature(s) => Some(&s.type_annotation.type_annotation),
        _ => None,
    })
}

fn element_at<'s>(t: &'s TSType<'s>, at: usize) -> Option<&'s TSType<'s>> {
    match t {
        TSType::TSArrayType(a) => Some(&a.element_type),
        TSType::TSTupleType(l) => l.element_types.get(at).and_then(value_type),
        TSType::TSTypeOperatorType(o) if o.operator == TSTypeOperatorOperator::Readonly => {
            element_at(bare(&o.type_annotation), at)
        }
        _ => None,
    }
}

fn given_type<'s>(t: &'s TSType<'s>) -> Option<&'s TSType<'s>> {
    match t {
        TSType::TSFunctionType(f) => Some(&f.return_type.type_annotation),
        _ => None,
    }
}

impl<'s> Templates<'_, 's> {
    fn inside(
        &mut self,
        part: impl Fn(&'s TSType<'s>) -> Option<&'s TSType<'s>>,
        e: &Expression<'_>,
    ) {
        let place = match self.place {
            Place::Found => Place::Found,
            Place::Written(t) => part(t).map_or(Place::Found, Place::Written),
        };
        self.look(place, e);
    }

    fn look(&mut self, place: Place<'s>, e: &Expression<'_>) {
        if let Place::Written(t) = place {
            let t = bare(t);
            if !mentions(t, self.names) {
                return;
            }
            if let TSType::TSUnionType(u) = t {
                for t in &u.types {
                    self.look(Place::Written(t), e);
                }
                return;
            }
            return self.look_at(Place::Written(t), e);
        }
        self.look_at(place, e);
    }

    fn look_at(&mut self, place: Place<'s>, e: &Expression<'_>) {
        let before = std::mem::replace(&mut self.place, place);
        match unparen(e) {
            Expression::TemplateLiteral(t) => {
                let param = match place {
                    Place::Written(t) if !self.given => param_named(t, self.names),
                    _ => None,
                };
                self.at.push((t.span, param));
            }
            Expression::ConditionalExpression(c) => {
                self.look(place, &c.consequent);
                self.look(place, &c.alternate);
            }
            Expression::LogicalExpression(l) => {
                self.look(place, &l.left);
                self.look(place, &l.right);
            }
            Expression::ArrayExpression(l) => {
                for (i, x) in l.elements.iter().enumerate() {
                    if let Some(x) = x.as_expression() {
                        self.inside(|t| element_at(t, i), x);
                    }
                }
            }
            Expression::ObjectExpression(o) => {
                for p in &o.properties {
                    if let ObjectPropertyKind::ObjectProperty(p) = p {
                        let name = key_name(&p.key).unwrap_or("");
                        self.inside(|t| field_type(t, name), &p.value);
                    }
                }
            }
            Expression::ArrowFunctionExpression(f) if f.return_type.is_none() => {
                self.given_by(f);
            }
            _ => {}
        }
        self.place = before;
    }

    fn given_by(&mut self, f: &ArrowFunctionExpression<'_>) {
        let before = std::mem::replace(&mut self.given, true);
        match f.get_expression() {
            Some(e) => self.inside(given_type, e),
            None => self.visit_arrow_function_body(&f.body),
        }
        self.given = before;
    }
}

impl<'a> Visit<'a> for Templates<'_, '_> {
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_return_statement(&mut self, r: &ReturnStatement<'a>) {
        if let Some(e) = &r.argument {
            self.inside(given_type, e);
        }
    }
}

impl<'s> Check<'s> {
    pub(crate) fn mark_templates(&mut self, takes: &Takes<'_, 's>, args: &Args<'s>) {
        let on = takes.around.on.and_then(|_| takes.pats.at(0, false)?.ty);
        let known = |n: &&'s str| on.is_some_and(|t| mentions(t, &[*n]));
        let own = takes.names()[..takes.own.own()].iter().copied();
        let own: Vec<&'s str> = own.filter(|n| !known(n)).collect();
        let mut all = Templates {
            names: &own,
            place: Place::Found,
            given: false,
            at: vec![],
        };
        for (k, (a, spread)) in args.after(0).enumerate() {
            let at = k + usize::from(takes.around.on.is_some());
            if let Some(pat) = takes.pats.at(at, spread).and_then(|p| p.ty) {
                all.look(Place::Written(pat), a);
            }
        }
        for (span, param) in all.at {
            let param = param.and_then(|i| takes.names().iter().position(|n| *n == own[i]));
            let formed = param.is_some_and(|i| self.extends_text(takes, i));
            self.templates.insert(span, formed);
        }
    }

    pub(crate) fn plain_templates(&mut self, args: &Args<'s>) {
        let mut all = Templates {
            names: &[],
            place: Place::Found,
            given: false,
            at: vec![],
        };
        for (a, _) in args.after(0) {
            all.look(Place::Found, a);
        }
        self.templates
            .extend(all.at.into_iter().map(|(span, _)| (span, false)));
    }

    fn extends_text(&mut self, takes: &Takes<'_, 's>, i: usize) -> bool {
        let Some(needs) = takes.own.needs(i).filter(|t| !mentions(t, takes.names())) else {
            return false;
        };
        let need = self.tried(|s| s.resolved_with(takes.own, &[], needs));
        let text = |t: &Ty| matches!(self.t.sort(t), Some(Sort::Text | Sort::Literal));
        need.is_some_and(|t| self.t.parts(t.there()).iter().any(text))
    }
}
