use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::Span;

use crate::ir::Expr;
use crate::syntax::unparen;
use crate::types::Ty;

use super::frozen::const_inner;
use super::objlit::key_name;
use super::widen::Origin;
use super::{C, Check, fail};

const MAX_DEPTH: usize = 16;

fn value_in<'s>(e: &'s Expression<'s>) -> &'s Expression<'s> {
    match unparen(e) {
        Expression::TSAsExpression(a) => const_inner(a).map_or(e, value_in),
        Expression::TSSatisfiesExpression(s) => value_in(&s.expression),
        e => e,
    }
}

fn literal<'s>(e: &'s Expression<'s>) -> Option<&'s ObjectExpression<'s>> {
    match value_in(e) {
        Expression::ObjectExpression(o) => Some(o),
        _ => None,
    }
}

fn field_value<'s>(o: &'s ObjectExpression<'s>, name: &str) -> Option<&'s Expression<'s>> {
    let mut values = o.properties.iter().rev().map_while(|p| match p {
        ObjectPropertyKind::ObjectProperty(p) if !p.key.is_computed() => Some(p),
        _ => None,
    });
    let own = values.find(|p| key_name(&p.key) == Some(name))?;
    Some(&own.value)
}

impl<'s> Check<'s> {
    pub(crate) fn value_written(&self, e: &'s Expression<'s>) -> &'s Expression<'s> {
        let mut at = value_in(e);
        for _ in 0..MAX_DEPTH {
            let next = match at {
                Expression::StaticMemberExpression(m) => {
                    let on = literal(self.value_written(&m.object));
                    on.and_then(|on| field_value(on, m.property.name.as_str()))
                }
                e => self
                    .named_origin(e)
                    .filter(|from| from.path.is_empty())
                    .map(|from| from.at),
            };
            let Some(next) = next else { break };
            at = value_in(next);
        }
        at
    }

    fn objects_written(&self, e: &'s Expression<'s>, depth: usize) -> Option<Vec<Origin<'s>>> {
        let at = self.value_written(e);
        let (one, other) = match at {
            _ if depth > MAX_DEPTH => return None,
            Expression::NullLiteral(_) => return Some(vec![]),
            Expression::ConditionalExpression(c) => (&c.consequent, &c.alternate),
            Expression::LogicalExpression(l) => (&l.left, &l.right),
            at => return literal(at).map(|_| vec![Origin::of(at)]),
        };
        let mut all = self.objects_written(one, depth + 1)?;
        all.extend(self.objects_written(other, depth + 1)?);
        Some(all)
    }

    pub(crate) fn written_at(&self, e: &'s Expression<'s>) -> Vec<Origin<'s>> {
        self.objects_written(e, 0)
            .unwrap_or_else(|| vec![Origin::of(self.value_written(e))])
    }

    fn written_field(&self, e: &'s Expression<'s>, name: &str) -> Vec<Origin<'s>> {
        let whole = literal(self.value_written(e));
        match whole.and_then(|o| field_value(o, name)) {
            Some(value) => self.written_at(value),
            None => vec![Origin::of(e).field(name)],
        }
    }

    pub(crate) fn widen_all(&mut self, from: &[Origin<'s>], have: &Ty, need: &Ty) -> bool {
        from.iter()
            .fold(false, |any, from| self.widen(from, have, need) | any)
    }

    pub(crate) fn one_type_for(
        &mut self,
        all: Vec<Expr>,
        names: &[&str],
        (e, span): (&'s Expression<'s>, Span),
    ) -> C<(Vec<Expr>, Ty)> {
        let mut ty = Ty::Never;
        for (i, x) in all.iter().enumerate() {
            let own = x.ty.clone().value();
            if i == 0 {
                ty = own;
                continue;
            }
            if let Some(met) = self.met_types(&ty, &own) {
                ty = met;
                continue;
            }
            let mut widened = false;
            for (k, name) in names.iter().enumerate().take(i + 1) {
                let from = self.written_field(e, name);
                let need = if k == i { &ty } else { &own };
                widened |= self.widen_all(&from, &all[k].ty, need);
            }
            if widened {
                let all = all.iter().map(|x| self.assumed(&ty, x.span)).collect();
                return Ok((all, ty));
            }
            let parts = all.iter().map(|x| (x.ty.clone(), span)).collect();
            self.one_type_of(parts, span)?;
            return fail(
                span,
                "key-of-object",
                format!(
                    "this may be {} or {}, which are not told apart: read each field by its name",
                    self.name(&ty),
                    self.name(&x.ty)
                ),
            );
        }
        let all = all.into_iter().map(|x| self.convert(x, &ty)).collect();
        Ok((all, ty))
    }
}
